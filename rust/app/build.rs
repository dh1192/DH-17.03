//! The Windows program's resources (../winres.rs): its version, icon and manifest.

include!("../winres.rs");

fn main() {
    windows_resources(&[
        ("libre-panel", "DH 17.03 (command line)"),
        ("DuyHaiAIMonitor", "DH 17.03"),
    ]);
}
