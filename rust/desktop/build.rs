//! The Windows programs' resources (../winres.rs): their version, icon and manifest.

include!("../winres.rs");

fn main() {
    windows_resources(&[
        ("libre-panel-window", "DH 17.03 window"),
        ("libre-panel-tray", "DH 17.03 tray icon"),
    ]);
}
