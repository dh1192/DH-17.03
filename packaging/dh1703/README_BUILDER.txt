DH 17.03 - Single installer builder

1. Install Inno Setup 6/7 from https://jrsoftware.org/inno-setup/downloads if ISCC.exe is missing.
2. Run BUILD_SETUP.ps1 from normal PowerShell or CMD.
   powershell -NoProfile -ExecutionPolicy Bypass -File BUILD_SETUP.ps1
3. Output: %USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe

Optional: append -IncludePersonalTheme for private HUY BAO theme; check your theme's rights before sharing.
This builds from the already installed runtime. It does not alter the installation, registry, or driver.
Source for future builds is in DH_17.03_Source_GitHub.zip.
Runtime MP4 static composition is checked; Windows installer and physical playback have not yet been tested for this package.
