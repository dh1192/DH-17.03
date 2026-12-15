//! Dell's fans and temperatures, as Dell Command | Monitor reports them (Windows): its WMI
//! namespace `root\dcim\sysman` holds a numeric sensor for each (CIM_NumericSensor, made
//! DCIM_NumericSensor by Dell), with its name, its reading and the unit of it. Many Dell PCs
//! show their fans to no other program; with Dell Command | Monitor installed they come as
//! `fan.dell.<name>` (RPM) and `temp.dell.<name>` (°C), named as it names them ("Processor
//! Fan" is `fan.dell.processor_fan`), where every fan and temperature of a PC is.
//!
//! It is asked every `update_s` seconds in a thread of its own; a PC without Dell Command |
//! Monitor is said once and asked again only a minute later. Where it turns Libre Panel away
//! (on many PCs it answers administrators only), the sensor service asks it instead: the
//! service is the system, and it makes the same query for Libre Panel (`dell` on its pipe). What it reads is said when it
//! first answers and again when that changes (each reading's name, or why there is none: the
//! sensors it gave and what they are), so that an owner finds the names in the log. A reading
//! that does not come again keeps its last value for three times `update_s`, then it goes.

use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use lp_py::Value;
use lp_render::Reading;

use crate::lhm::Readings;

/// Dell Command | Monitor's namespace
pub const NAMESPACE: &str = r"root\dcim\sysman";
/// what it is asked: its numeric sensors, with what a reading needs of each
pub const QUERY: &str = "SELECT ElementName, DeviceID, SensorType, BaseUnits, UnitModifier, \
                         CurrentReading FROM CIM_NumericSensor";
/// the properties of each sensor the query asks for (in its order)
pub const FIELDS: [&str; 6] = [
    "ElementName",
    "DeviceID",
    "SensorType",
    "BaseUnits",
    "UnitModifier",
    "CurrentReading",
];
/// a namespace that is not there is asked again after this long
const ABSENT_S: f64 = 60.0;
/// a request through the sensor service, its query of Dell's sensors included
#[cfg(windows)]
const SERVICE_SECONDS: f64 = 15.0;
/// what a sensor service of before `dell` says to it
pub const OLD_SERVICE: &str = "a request is hello or read";

/// CIM_NumericSensor's SensorType: a temperature, a fan (its tachometer)
const TEMPERATURE: i64 = 2;
const TACHOMETER: i64 = 5;
/// CIM's BaseUnits: degrees Celsius, revolutions per minute
const DEGREES_C: i64 = 2;
const RPM: i64 = 19;

/// One sensor as WMI gives it: its properties by name, a number or a text (none where WMI
/// gives none, as a sensor gives none that has no reading).
pub type Row = IndexMap<String, Value>;

/// Why Dell Command | Monitor gave nothing: what was said, and whether it turned this process
/// away (as it does where it answers administrators only).
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub why: String,
    pub denied: bool,
}

impl Failure {
    fn of(why: impl Into<String>) -> Failure {
        Failure {
            why: why.into(),
            denied: false,
        }
    }
}

/// service_said: why the sensor service gave no sensors of Dell's, for the log.
pub fn service_said(error: &crate::protocol::Error) -> String {
    match error {
        crate::protocol::Error::Service(why) if why == OLD_SERVICE => {
            "the sensor service is of a version before this app's and cannot ask it: Unlock all \
             sensors (or the setup) brings it up to date"
                .into()
        }
        other => other.to_string(),
    }
}

/// `[sensors.dell]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub update_s: f64,
}

impl Default for Options {
    fn default() -> Options {
        Options { update_s: 2.0 }
    }
}

fn number(row: &Row, key: &str) -> Option<i64> {
    match row.get(key)? {
        Value::Int(n) => i64::try_from(n).ok(),
        Value::Float(f) if f.is_finite() => Some(f.trunc() as i64),
        Value::Str(text) => lp_py::int_of_str(text).and_then(|n| i64::try_from(n).ok()),
        _ => None,
    }
}

fn text(row: &Row, key: &str) -> String {
    match row.get(key) {
        Some(Value::Str(text)) => lp_py::strip(text).to_string(),
        _ => String::new(),
    }
}

/// readings_from_rows: each fan as `fan.dell.<name>` (RPM) and each temperature as
/// `temp.dell.<name>` (°C), its reading times ten to the power of its UnitModifier; a sensor
/// of another kind, or of no reading, is none. A name met again is numbered from its second
/// on (`processor_fan_2`); a sensor of no name is named by its DeviceID's last part.
pub fn readings_from_rows(rows: &[Row]) -> Readings {
    let mut out = Readings::new();
    for row in rows {
        let kind = number(row, "SensorType");
        let units = number(row, "BaseUnits");
        let (prefix, unit) = match (kind, units) {
            (Some(TACHOMETER), _) | (_, Some(RPM)) => ("fan", "RPM"),
            (Some(TEMPERATURE), _) | (_, Some(DEGREES_C)) => ("temp", "°C"),
            _ => continue,
        };
        let Some(reading) = number(row, "CurrentReading") else {
            continue;
        };
        let power = number(row, "UnitModifier").unwrap_or(0).clamp(-12, 12) as i32;
        let value = if power >= 0 {
            reading as f64 * 10f64.powi(power)
        } else {
            reading as f64 / 10f64.powi(-power)
        };
        let mut label = text(row, "ElementName");
        if label.is_empty() {
            let device = text(row, "DeviceID");
            label = device.rsplit(['/', '\\']).next().unwrap_or("").to_string();
        }
        let name = match crate::lhm::slug(&label) {
            name if name.is_empty() => prefix.to_string(),
            name => name,
        };
        let mut key = format!("{prefix}.dell.{name}");
        let mut nth = 1;
        while out.contains_key(&key) {
            nth += 1;
            key = format!("{prefix}.dell.{name}_{nth}");
        }
        let reading = Reading {
            unit: unit.to_string(),
            label: if label.is_empty() { name } else { label },
            device: "Dell".to_string(),
            ..Reading::of(Value::Float(value))
        };
        out.insert(key, reading);
    }
    out
}

/// gives: what a round read, for the log: each reading's name and label, or why there is none
/// (no sensor at all, or those there are, with their type, units and reading: the first eight).
pub fn gives(rows: &[Row], readings: &Readings) -> String {
    if !readings.is_empty() {
        let named: Vec<String> = (readings.iter())
            .map(|(key, reading)| format!("{key} ({})", reading.label))
            .collect();
        return format!("dell: Dell Command | Monitor gives {}", named.join(", "));
    }
    if rows.is_empty() {
        return "dell: Dell Command | Monitor answers, but with no sensor".into();
    }
    let n = |row: &Row, key: &str| number(row, key).map_or("none".to_string(), |v| v.to_string());
    let seen: Vec<String> = (rows.iter().take(8))
        .map(|row| {
            let name = match text(row, "ElementName") {
                name if name.is_empty() => text(row, "DeviceID"),
                name => name,
            };
            format!(
                "{name}: type {}, units {}, reading {}",
                n(row, "SensorType"),
                n(row, "BaseUnits"),
                n(row, "CurrentReading")
            )
        })
        .collect();
    format!(
        "dell: Dell Command | Monitor answers, but none of its {} sensors is a fan or a \
         temperature with a reading ({})",
        rows.len(),
        seen.join("; ")
    )
}

/// WMI on Windows: a query's rows in a namespace, each with the properties asked for.
#[cfg(windows)]
pub mod wmi {
    use super::{Failure, Row};
    use lp_py::Value;
    use windows::core::{BSTR, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoTaskMemFree, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
    };
    use windows::Win32::System::Variant::{
        VariantClear, VariantToInt32, VariantToStringAlloc, VARENUM, VARIANT, VT_BSTR, VT_EMPTY,
        VT_NULL,
    };
    use windows::Win32::System::Wmi::{
        IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
        WBEM_FLAG_RETURN_IMMEDIATELY,
    };

    /// RPC_C_AUTHN_WINNT and RPC_C_AUTHZ_NONE (rpcdce.h)
    const AUTHN_WINNT: u32 = 10;
    const AUTHZ_NONE: u32 = 0;
    /// how long the next row is waited for, in milliseconds
    const ROW_WAIT_MS: i32 = 5000;
    /// WBEM_E_ACCESS_DENIED and E_ACCESSDENIED: this process may not ask
    const DENIED: [u32; 2] = [0x8004_1003, 0x8007_0005];

    /// The failure as Windows words it, with its code (the code alone where Windows has no
    /// words for it: WMI's own codes often have none, issue #54).
    fn said(why: windows::core::Error) -> Failure {
        let code = why.code().0 as u32;
        let message = why.message();
        let message = message.trim();
        Failure {
            why: if message.is_empty() {
                format!("0x{code:08X}")
            } else {
                format!("{message} (0x{code:08X})")
            },
            denied: DENIED.contains(&code),
        }
    }

    /// A connection to a namespace of this PC's WMI, on a thread of the multithreaded
    /// apartment (the thread's COM is set up here, once; it stays for the thread).
    pub struct Wmi {
        services: IWbemServices,
    }

    impl Wmi {
        pub fn connect(namespace: &str) -> Result<Wmi, Failure> {
            // SAFETY: COM calls with their documented arguments; what they give is checked.
            unsafe {
                // (S_FALSE where the thread has it already; the thread is the source's own)
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let locator: IWbemLocator =
                    CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).map_err(said)?;
                let empty = BSTR::new();
                let services = locator
                    .ConnectServer(
                        &BSTR::from(namespace),
                        &empty,
                        &empty,
                        &empty,
                        0,
                        &empty,
                        None,
                    )
                    .map_err(said)?;
                CoSetProxyBlanket(
                    &services,
                    AUTHN_WINNT,
                    AUTHZ_NONE,
                    PCWSTR::null(),
                    RPC_C_AUTHN_LEVEL_CALL,
                    RPC_C_IMP_LEVEL_IMPERSONATE,
                    None,
                    EOAC_NONE,
                )
                .map_err(said)?;
                Ok(Wmi { services })
            }
        }

        /// The rows of a WQL query, each with `fields` (a number where WMI gives one, a text
        /// where it gives a text, none where it gives none).
        pub fn rows(&self, query: &str, fields: &[&str]) -> Result<Vec<Row>, Failure> {
            let mut out = Vec::new();
            // SAFETY: COM calls with their documented arguments; each VARIANT is cleared.
            unsafe {
                let found = self
                    .services
                    .ExecQuery(
                        &BSTR::from("WQL"),
                        &BSTR::from(query),
                        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                        None,
                    )
                    .map_err(said)?;
                // (the rows come through a proxy of their own: as the connection's, its calls
                // made on this process's behalf, as a provider that acts for the caller needs
                // them; where it is no proxy, there is nothing to set)
                let _ = CoSetProxyBlanket(
                    &found,
                    AUTHN_WINNT,
                    AUTHZ_NONE,
                    PCWSTR::null(),
                    RPC_C_AUTHN_LEVEL_CALL,
                    RPC_C_IMP_LEVEL_IMPERSONATE,
                    None,
                    EOAC_NONE,
                );
                loop {
                    let mut one: [Option<IWbemClassObject>; 1] = [None];
                    let mut returned = 0u32;
                    let done = found.Next(ROW_WAIT_MS, &mut one, &mut returned);
                    if done.is_err() {
                        return Err(said(windows::core::Error::from(done)));
                    }
                    let Some(object) = one[0].take().filter(|_| returned == 1) else {
                        break;
                    };
                    let mut row = Row::new();
                    for &field in fields {
                        let name: Vec<u16> = field.encode_utf16().chain([0]).collect();
                        let mut value = VARIANT::default();
                        if object
                            .Get(PCWSTR(name.as_ptr()), 0, &mut value, None, None)
                            .is_ok()
                        {
                            row.insert(field.to_string(), of_variant(&value));
                        }
                        let _ = VariantClear(&mut value);
                    }
                    out.push(row);
                }
            }
            Ok(out)
        }
    }

    /// A VARIANT as a value: a text for a text, a number for what reads as one, none for
    /// none.
    unsafe fn of_variant(value: &VARIANT) -> Value {
        let kind: VARENUM = value.Anonymous.Anonymous.vt;
        if kind == VT_EMPTY || kind == VT_NULL {
            return Value::None;
        }
        if kind == VT_BSTR {
            return match VariantToStringAlloc(value) {
                Ok(text) => {
                    let out = text.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(text.0 as *const _));
                    Value::Str(out)
                }
                Err(_) => Value::None,
            };
        }
        match VariantToInt32(value) {
            Ok(n) => Value::int(i64::from(n)),
            Err(_) => Value::None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::said;
        use windows::core::{Error, HRESULT};

        /// A failure Windows has no words for is said by its code alone (issue #54: the log
        /// said "( (0x80041003))"); one with words, by them and its code after them.
        #[test]
        fn a_failure_is_said_by_its_words_and_its_code() {
            for code in [0x8004_1003_u32, 0x8004_100E, 0x8007_0005] {
                let why = said(Error::from_hresult(HRESULT(code as i32))).why;
                let tail = format!("0x{code:08X}");
                assert!(
                    why == tail || why.ends_with(&format!(" ({tail})")),
                    "{why:?}"
                );
                assert!(!why.starts_with([' ', '(']), "{why:?}");
            }
            assert!(said(Error::from_hresult(HRESULT(0x8004_1003_u32 as i32))).denied);
        }
    }
}

/// How Dell Command | Monitor is asked: by this process, until it turns this process away;
/// then through the sensor service, for as long as the source runs.
#[derive(Default)]
struct Asking {
    #[cfg(windows)]
    direct: Option<wmi::Wmi>,
    #[cfg(windows)]
    link: Option<Box<dyn crate::service::Link>>,
    through_service: bool,
}

/// The rows of Dell Command | Monitor's numeric sensors; why there are none.
#[cfg(windows)]
fn fetch(asking: &mut Asking) -> Result<Vec<Row>, Failure> {
    if asking.through_service {
        return through_service(&mut asking.link);
    }
    if asking.direct.is_none() {
        asking.direct = Some(wmi::Wmi::connect(NAMESPACE)?);
    }
    let rows = asking.direct.as_ref().map(|wmi| wmi.rows(QUERY, &FIELDS));
    match rows {
        Some(Ok(rows)) => Ok(rows),
        Some(Err(why)) => {
            asking.direct = None; // (connected anew the next time)
            Err(why)
        }
        None => Ok(Vec::new()),
    }
}

/// The rows as the sensor service asked them (its pipe, as LibreHardwareMonitor's readings
/// come); the connection stays for the next round, and is made anew after a failure.
#[cfg(windows)]
fn through_service(link: &mut Option<Box<dyn crate::service::Link>>) -> Result<Vec<Row>, Failure> {
    if link.is_none() {
        *link = Some(crate::winlink::open_link().map_err(|why| Failure::of(why.0))?);
    }
    let Some(open) = link.as_mut() else {
        return Ok(Vec::new());
    };
    let asked = match open.request(&crate::protocol::dell_request(), SERVICE_SECONDS) {
        Ok(answer) => {
            crate::protocol::parse_dell(&answer, &FIELDS).map_err(|why| service_said(&why))
        }
        Err(why) => Err(why.0),
    };
    if asked.is_err() {
        *link = None;
    }
    asked.map_err(Failure::of)
}

#[cfg(not(windows))]
fn fetch(_asking: &mut Asking) -> Result<Vec<Row>, Failure> {
    Err(Failure::of("Dell Command | Monitor is a Windows program"))
}

/// moved_note: Dell Command | Monitor turned this process away, and the sensor service asks it.
fn moved_note(why: &str) -> String {
    format!(
        "dell: Dell Command | Monitor answers administrators only ({why}): the sensor service \
         asks it for Libre Panel"
    )
}

/// failed_note: why Dell Command | Monitor gives nothing, by this process or through the
/// sensor service.
fn failed_note(why: &str, through_service: bool) -> String {
    if through_service {
        format!("dell: the sensor service cannot ask Dell Command | Monitor ({why})")
    } else {
        format!("dell: no Dell Command | Monitor to ask ({why})")
    }
}

#[derive(Default)]
struct State {
    stop: bool,
    rounds: u64,
    got: Option<(Instant, Readings)>,
    notes: Vec<String>,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

fn run(shared: &Shared, every: Duration) {
    let mut asking = Asking::default();
    // said once, until it answers again
    let mut failed = false;
    // the readings' names said last (what it reads is said again when they change)
    let mut said: Option<Vec<String>> = None;
    loop {
        let mut found = fetch(&mut asking);
        let mut moved = None;
        if let (Err(failure), false) = (&found, asking.through_service) {
            if failure.denied {
                // (it answers administrators only: the sensor service asks it from now on)
                moved = Some(moved_note(&failure.why));
                asking.through_service = true;
                found = fetch(&mut asking);
            }
        }
        let Ok(mut state) = shared.state.lock() else {
            return;
        };
        state.notes.extend(moved);
        let mut wait = every;
        match found {
            Ok(rows) => {
                if std::mem::take(&mut failed) {
                    state
                        .notes
                        .push("dell: Dell Command | Monitor answers again".into());
                }
                let readings = readings_from_rows(&rows);
                let names: Vec<String> = readings.keys().cloned().collect();
                if said.as_ref() != Some(&names) {
                    state.notes.push(gives(&rows, &readings));
                    said = Some(names);
                }
                state.got = Some((Instant::now(), readings));
            }
            Err(failure) => {
                if !failed {
                    failed = true;
                    state
                        .notes
                        .push(failed_note(&failure.why, asking.through_service));
                }
                wait = wait.max(Duration::from_secs_f64(ABSENT_S));
            }
        }
        state.rounds += 1;
        shared.changed.notify_all();
        let until = Instant::now() + wait;
        while !state.stop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = match shared.changed.wait_timeout(state, left) {
                Ok((state, _)) => state,
                Err(_) => return,
            };
        }
        if state.stop {
            return;
        }
    }
}

/// `fan.dell.*` and `temp.dell.*` from Dell Command | Monitor.
pub struct DellSource {
    shared: Arc<Shared>,
    every: f64,
    thread: Option<JoinHandle<()>>,
}

impl DellSource {
    pub fn new(options: Options) -> DellSource {
        let every = options.update_s.max(1.0);
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
        });
        let theirs = Arc::clone(&shared);
        let wait = Duration::from_secs_f64(every);
        let thread = std::thread::Builder::new()
            .name("sensors-dell".into())
            .spawn(move || run(&theirs, wait))
            .ok();
        DellSource {
            shared,
            every,
            thread,
        }
    }

    pub fn read(&mut self) -> Readings {
        let Ok(state) = self.shared.state.lock() else {
            return Readings::new();
        };
        match &state.got {
            Some((when, readings)) if when.elapsed().as_secs_f64() <= 3.0 * self.every => {
                readings.clone()
            }
            _ => Readings::new(),
        }
    }

    /// What it said since it was last asked.
    pub fn notes(&self) -> Vec<String> {
        self.shared
            .state
            .lock()
            .map(|mut state| std::mem::take(&mut state.notes))
            .unwrap_or_default()
    }

    /// Waits for the first answer (or the first failure), `seconds` at most.
    pub fn wait_ready(&self, seconds: f64) {
        let until = Instant::now() + Duration::from_secs_f64(seconds.max(0.0));
        let Ok(mut state) = self.shared.state.lock() else {
            return;
        };
        while state.rounds == 0 {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            state = match self.shared.changed.wait_timeout(state, left) {
                Ok((state, _)) => state,
                Err(_) => return,
            };
        }
    }

    pub fn close(&mut self) {
        if let Ok(mut state) = self.shared.state.lock() {
            state.stop = true;
        }
        self.shared.changed.notify_all();
        drop(self.thread.take());
    }
}

impl Drop for DellSource {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(fields: &[(&str, Value)]) -> Row {
        fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    fn int(n: i64) -> Value {
        Value::int(n)
    }

    fn text(t: &str) -> Value {
        Value::Str(t.into())
    }

    #[test]
    fn fans_and_temperatures_as_dell_command_monitor_reports_them() {
        let rows = [
            // (a fan as the issue's PC reports it, and one of no SensorType but RPM)
            row(&[
                ("ElementName", text("Processor Fan")),
                ("DeviceID", text("Root/MainSystemChassis/FanObj")),
                ("SensorType", int(5)),
                ("BaseUnits", int(19)),
                ("UnitModifier", int(0)),
                ("CurrentReading", int(2345)),
            ]),
            row(&[
                ("ElementName", text("System Fan")),
                ("SensorType", int(1)),
                ("BaseUnits", int(19)),
                ("CurrentReading", int(812)),
            ]),
            // (a temperature in tenths of a degree)
            row(&[
                ("ElementName", text("CPU Temperature")),
                ("SensorType", int(2)),
                ("BaseUnits", int(2)),
                ("UnitModifier", int(-1)),
                ("CurrentReading", int(523)),
            ]),
            // (a voltage, and a fan with no reading: none of them)
            row(&[
                ("ElementName", text("CPU Voltage")),
                ("SensorType", int(3)),
                ("BaseUnits", int(5)),
                ("CurrentReading", int(1100)),
            ]),
            row(&[
                ("ElementName", text("Rear Fan")),
                ("SensorType", int(5)),
                ("CurrentReading", Value::None),
            ]),
            // (the same name again, and none at all)
            row(&[
                ("ElementName", text("Processor Fan")),
                ("SensorType", int(5)),
                ("CurrentReading", text("1200")),
            ]),
            row(&[
                ("DeviceID", text("Root/MainSystemChassis/Fan2Obj")),
                ("SensorType", int(5)),
                ("CurrentReading", int(900)),
            ]),
        ];
        let got = readings_from_rows(&rows);
        let seen: Vec<(&str, f64, &str, &str)> = got
            .iter()
            .map(|(k, r)| {
                let Value::Float(v) = r.value else {
                    panic!("{k}")
                };
                (k.as_str(), v, r.unit.as_str(), r.label.as_str())
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("fan.dell.processor_fan", 2345.0, "RPM", "Processor Fan"),
                ("fan.dell.system_fan", 812.0, "RPM", "System Fan"),
                ("temp.dell.cpu_temperature", 52.3, "°C", "CPU Temperature"),
                ("fan.dell.processor_fan_2", 1200.0, "RPM", "Processor Fan"),
                ("fan.dell.fan2obj", 900.0, "RPM", "Fan2Obj"),
            ]
        );
        assert!(got.values().all(|r| r.device == "Dell"));
    }

    #[test]
    fn what_it_reads_is_said_by_name_or_why_it_reads_nothing() {
        let fan = row(&[
            ("ElementName", text("Processor Fan")),
            ("DeviceID", text("Root/MainSystemChassis/FanObj")),
            ("SensorType", int(5)),
            ("BaseUnits", int(19)),
            ("CurrentReading", int(2345)),
        ]);
        let rows = [fan];
        assert_eq!(
            gives(&rows, &readings_from_rows(&rows)),
            "dell: Dell Command | Monitor gives fan.dell.processor_fan (Processor Fan)"
        );
        assert_eq!(
            gives(&[], &Readings::new()),
            "dell: Dell Command | Monitor answers, but with no sensor"
        );
        // (sensors, but no fan or temperature with a reading among them: what they are)
        let rows = [
            row(&[
                ("DeviceID", text("Root/MainSystemChassis/FanObj")),
                ("SensorType", int(5)),
                ("CurrentReading", Value::None),
            ]),
            row(&[
                ("ElementName", text("CPU Voltage")),
                ("SensorType", int(3)),
                ("BaseUnits", int(5)),
                ("CurrentReading", int(1100)),
            ]),
        ];
        assert_eq!(
            gives(&rows, &readings_from_rows(&rows)),
            "dell: Dell Command | Monitor answers, but none of its 2 sensors is a fan or a \
             temperature with a reading (Root/MainSystemChassis/FanObj: type 5, units none, \
             reading none; CPU Voltage: type 3, units 5, reading 1100)"
        );
    }

    fn answer(json: &str) -> lp_py::Dict {
        match lp_py::json::loads(json) {
            Ok(Value::Dict(answer)) => answer,
            other => panic!("{other:?}"),
        }
    }

    /// Where Dell Command | Monitor answers administrators only, the sensor service asks it:
    /// its rows are the rows WMI gives this process elsewhere, and make the same readings.
    #[test]
    fn the_sensor_services_rows_are_read_as_wmis() {
        let given = answer(
            r#"{"v": 1, "ok": true, "rows": [
                ["Processor Fan", "Root/MainSystemChassis/FanObj", 5, 19, 0, 2345],
                ["CPU Temperature", null, 2, 2, -1, 523],
                ["CPU Voltage", "Root/MainSystemChassis/VoltObj", 3, 5, 0, 1100.0]]}"#,
        );
        let rows = crate::protocol::parse_dell(&given, &FIELDS).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0].keys().collect::<Vec<_>>(),
            FIELDS.iter().collect::<Vec<_>>()
        );
        assert_eq!(rows[1]["DeviceID"], Value::None);
        let read = readings_from_rows(&rows);
        let seen: Vec<(&str, &Value)> = read.iter().map(|(k, r)| (k.as_str(), &r.value)).collect();
        assert_eq!(
            seen,
            [
                ("fan.dell.processor_fan", &Value::Float(2345.0)),
                ("temp.dell.cpu_temperature", &Value::Float(52.3)),
            ]
        );
        // (no sensor at all is no error)
        let none = answer(r#"{"v": 1, "ok": true, "rows": []}"#);
        assert_eq!(crate::protocol::parse_dell(&none, &FIELDS), Ok(Vec::new()));
    }

    #[test]
    fn an_answer_not_as_the_protocol_has_it_is_none() {
        use crate::protocol::{parse_dell, Error};
        let refused = answer(
            r#"{"v": 1, "ok": false, "error": "Dell Command | Monitor: Invalid namespace"}"#,
        );
        assert_eq!(
            parse_dell(&refused, &FIELDS),
            Err(Error::Service(
                "Dell Command | Monitor: Invalid namespace".into()
            ))
        );
        for wrong in [
            r#"{"v": 1, "ok": true}"#,
            r#"{"v": 1, "ok": true, "rows": {}}"#,
            r#"{"v": 1, "ok": true, "rows": [["Processor Fan", null, 5, 19, 0]]}"#,
            r#"{"v": 1, "ok": true, "rows": [["Processor Fan", null, 5, 19, 0, [2345]]]}"#,
            r#"{"v": 1, "ok": true, "rows": [["Processor Fan", null, 5, 19, true, 2345]]}"#,
            r#"{"v": 2, "ok": true, "rows": []}"#,
        ] {
            assert!(
                matches!(parse_dell(&answer(wrong), &FIELDS), Err(Error::Protocol(_))),
                "{wrong}"
            );
        }
        let long = "x".repeat(crate::protocol::MAX_TEXT + 1);
        let too_long =
            format!(r#"{{"v": 1, "ok": true, "rows": [["{long}", null, 5, 19, 0, 1]]}}"#);
        assert!(matches!(
            parse_dell(&answer(&too_long), &FIELDS),
            Err(Error::Protocol(_))
        ));
        let row = r#"["Fan", null, 5, 19, 0, 1]"#;
        let rows = vec![row; crate::protocol::MAX_DELL_ROWS + 1].join(",");
        let too_many = format!(r#"{{"v": 1, "ok": true, "rows": [{rows}]}}"#);
        assert!(matches!(
            parse_dell(&answer(&too_many), &FIELDS),
            Err(Error::Protocol(_))
        ));
    }

    #[test]
    fn the_log_says_who_asks_and_why_nothing_comes() {
        use crate::protocol::Error;
        assert_eq!(
            moved_note("Access denied (0x80041003)"),
            "dell: Dell Command | Monitor answers administrators only (Access denied \
             (0x80041003)): the sensor service asks it for Libre Panel"
        );
        assert_eq!(
            failed_note("the sensor service is not installed", true),
            "dell: the sensor service cannot ask Dell Command | Monitor (the sensor service is \
             not installed)"
        );
        assert_eq!(
            failed_note("Invalid namespace (0x8004100E)", false),
            "dell: no Dell Command | Monitor to ask (Invalid namespace (0x8004100E))"
        );
        // (a sensor service of before: it is brought up to date)
        assert!(service_said(&Error::Service(OLD_SERVICE.into()))
            .starts_with("the sensor service is of a version before this app's"));
        assert_eq!(
            service_said(&Error::Service(
                "Dell Command | Monitor: Invalid namespace".into()
            )),
            "Dell Command | Monitor: Invalid namespace"
        );
    }

    #[test]
    fn without_dell_command_monitor_it_says_so_once_and_reads_nothing() {
        let mut source = DellSource::new(Options::default());
        source.wait_ready(30.0);
        // (no Dell Command | Monitor on this PC, as on CI's: none, and said once)
        if source.read().is_empty() {
            let notes = source.notes();
            assert_eq!(notes.len(), 1, "{notes:?}");
            assert!(
                notes[0].starts_with("dell: no Dell Command | Monitor"),
                "{notes:?}"
            );
        }
        assert!(source.notes().is_empty());
        source.close();
    }

    #[cfg(windows)]
    #[test]
    fn wmi_gives_rows_of_texts_and_numbers() {
        // (Windows' own classes: what the source asks of Dell's, asked of these)
        let wmi = wmi::Wmi::connect(r"root\cimv2").expect("root\\cimv2");
        let rows = wmi
            .rows(
                "SELECT Caption, NumberOfProcesses FROM Win32_OperatingSystem",
                &["Caption", "NumberOfProcesses", "NoSuchProperty"],
            )
            .expect("Win32_OperatingSystem");
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(matches!(&rows[0]["Caption"], Value::Str(t) if t.contains("Windows")));
        assert!(matches!(&rows[0]["NumberOfProcesses"], Value::Int(_)));
        assert!(!rows[0].contains_key("NoSuchProperty"));
    }
}
