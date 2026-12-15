//! Libre Panel's sensor sources (src/libre_panel/sensors): LibreHardwareMonitor's sensors as
//! readings, read through Libre Panel's sensor service on Windows, and the names of the
//! hardware tidied for a panel.

pub mod appicon;
pub mod audio;
pub mod calendar;
pub mod dell;
pub mod frames;
pub mod gpus;
pub mod hardware;
pub mod hints;
pub mod homeassistant;
pub mod hwinfo;
pub mod hwmon;
pub mod hwnames;
pub mod jsonsource;
pub mod lhm;
pub mod linux;
pub mod load;
pub mod mangohud;
pub mod media;
#[cfg(windows)]
pub mod media_windows;
pub mod mqtt;
pub mod netlink;
pub mod nut;
pub mod nvml;
pub mod openweathermap;
pub mod presentmon;
pub mod protocol;
pub mod provider;
pub mod rapl;
pub mod rtss;
pub mod service;
pub mod session;
pub mod shm;
pub mod sky;
pub mod smbios;
pub mod sysfs;
pub mod topology;
pub mod weather;
#[cfg(windows)]
pub mod winlink;

/// What a value in a service's answer is, in plain words (for what was expected and what came
/// instead).
pub fn what(value: &lp_py::Value) -> &'static str {
    use lp_py::Value;
    match value {
        Value::None => "nothing",
        Value::Bool(_) => "true/false",
        Value::Int(_) | Value::Float(_) => "a number",
        Value::Str(_) => "a text",
        Value::List(_) => "a list",
        Value::Dict(_) => "a table",
    }
}

/// battery.state: on battery, charging or charged, shown in the person's language
/// (lp_render::metric translates it)
pub const BATTERY_STATES: [&str; 3] = ["On battery", "Charging", "Charged"];
