import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PACKAGING = ROOT / "packaging" / "dh1703"
ISS_PATH = PACKAGING / "installer" / "DH1703.iss"
BUILD_SETUP_PATH = PACKAGING / "scripts" / "BUILD_SETUP.ps1"
FETCH_PREREQS_PATH = PACKAGING / "scripts" / "FETCH_PREREQS.ps1"
INSTALL_PREREQS_PATH = PACKAGING / "scripts" / "INSTALL_PREREQS.ps1"


class InstallerPackagingTests(unittest.TestCase):
    def test_regression_installer_bundles_prereqs_and_runs_before_autostart(self):
        iss = ISS_PATH.read_text(encoding="utf-8")
        self.assertIn("#ifndef PrereqDir", iss)
        self.assertIn('Source: "{#PrereqDir}\\*"; DestDir: "{tmp}\\prereqs"; Flags: ignoreversion deleteafterinstall', iss)

        run_section = iss.split("[Run]", 1)[1].split("[UninstallRun]", 1)[0]
        prereq_pos = run_section.find("INSTALL_PREREQS.ps1")
        autostart_pos = run_section.find('Parameters: "autostart enable"')
        self.assertGreaterEqual(prereq_pos, 0, "INSTALL_PREREQS.ps1 missing from [Run]")
        self.assertGreater(autostart_pos, prereq_pos, "autostart enable must run AFTER INSTALL_PREREQS.ps1")
        self.assertNotIn("autostart disable", run_section)
        self.assertIn("AfterInstall: EnsureAutostartEnabled", run_section)

        self.assertIn("procedure EnsureAutostartEnabled;", iss)
        self.assertIn(r"Software\Microsoft\Windows\CurrentVersion\Run", iss)
        self.assertIn(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", iss)
        self.assertIn("procedure CurUninstallStepChanged", iss)

        uninstall_section = iss.split("[UninstallRun]", 1)[1].split("[Code]", 1)[0]
        self.assertIn('Parameters: "autostart disable"', uninstall_section)

    def test_regression_build_setup_stages_prereqs_and_agy_slot_scripts(self):
        build_setup = BUILD_SETUP_PATH.read_text(encoding="utf-8")
        self.assertIn("FETCH_PREREQS.ps1", build_setup)
        self.assertIn("/DPrereqDir=", build_setup)
        for script_name in ("INSTALL_PREREQS.ps1", "ENABLE_SENSORS.ps1", "CHECK_USB.ps1"):
            self.assertIn(script_name, build_setup)
        for slot_script in ("SETUP_AGY_SLOTS.ps1", "REMOVE_AGY_SLOTS.ps1"):
            self.assertIn(slot_script, build_setup)
        for req in ("vc_redist.x64.exe", "MicrosoftEdgeWebview2Setup.exe", "ndp48-web.exe"):
            self.assertIn(req, build_setup)

    def test_regression_install_prereqs_checks_all_required_runtimes(self):
        fetch_ps = FETCH_PREREQS_PATH.read_text(encoding="utf-8")
        for req in ("vc_redist.x64.exe", "MicrosoftEdgeWebview2Setup.exe", "ndp48-web.exe"):
            self.assertIn(req, fetch_ps)
        self.assertIn("Get-AuthenticodeSignature", fetch_ps)

        install_ps = INSTALL_PREREQS_PATH.read_text(encoding="utf-8")
        self.assertIn("vcruntime140.dll", install_ps)
        self.assertIn("vcruntime140_1.dll", install_ps)
        self.assertIn(r"VC\Runtimes\x64", install_ps)
        self.assertIn("{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}", install_ps)
        self.assertIn("461808", install_ps)
        self.assertIn("PawnIO", install_ps)
        self.assertIn("LibrePanelSensors", install_ps)
        self.assertIn("Get-AuthenticodeSignature", install_ps)
        self.assertIsNotNone(re.search(r"system-setup.*--service", install_ps))


if __name__ == "__main__":
    unittest.main()
