//! DH 17.03: read quota-only snapshots from the opt-in isolated Windows-user relay.
//! Never starts other users' processes or reads Google credentials. All slots expire independently.
use std::collections::HashSet;
use std::io::Read;
use lp_py::{Dict, Value};
use crate::agents_agy_slots::MAX_SLOT_NUMBER;
use crate::agents_usage::AGY_WINDOWS;

const MAX_BYTES: u64 = 65536;
const TTL: f64 = 300.0;
const HEARTBEAT: f64 = 20.0;

fn number(value: Option<&Value>) -> Option<f64> {
    value.filter(|v| v.is_number()).and_then(Value::to_f64).filter(|v| v.is_finite())
}
fn blank_row(slot: usize, enabled: bool) -> Dict {
    let mut d = Dict::default();
    d.insert("slot".into(), Value::int(slot as i64));
    d.insert("id".into(), Value::None);
    d.insert("status".into(), Value::Str(if enabled { "empty" } else { "off" }.into()));
    for (_, key, _) in AGY_WINDOWS {
        for suffix in ["", "_reset", "_age"] {
            d.insert(format!("{key}{suffix}"), Value::None);
        }
    }
    d
}
fn blank_count(enabled: bool, count: usize) -> Vec<Dict> {
    (1..=count).map(|slot| blank_row(slot, enabled)).collect()
}
fn blank(enabled: bool) -> Vec<Dict> {
    blank_count(enabled, 5)
}
fn parse(text: &str, now: f64) -> Option<Vec<Dict>> {
    let root = lp_py::json::loads(text).ok()?;
    let root = root.as_dict()?;
    if number(root.get("version"))? != 1.0 { return None; }
    let generated = number(root.get("generated"))?;
    let running = (-5.0..=HEARTBEAT).contains(&(now-generated));
    let input = root.get("rows")?.as_list()?;
    if input.len() > usize::from(MAX_SLOT_NUMBER) { return None; }
    let mut slots = HashSet::new();
    let mut names = HashSet::new();
    let mut parsed_rows: Vec<(usize, Dict)> = Vec::new();
    let mut max_slot = 5usize;
    for entry in input {
        let entry = entry.as_dict()?;
        let slot = number(entry.get("slot"))?;
        if !(1.0..=f64::from(MAX_SLOT_NUMBER)).contains(&slot) || slot.fract() != 0.0 { return None; }
        let slot = slot as usize;
        max_slot = max_slot.max(slot);
        let id = entry.get("id")?.as_str()?;
        if id.is_empty() || id.len()>32 || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c==b'-' || c==b'_') || !slots.insert(slot) || !names.insert(id.to_ascii_lowercase()) { return None; }
        let status = entry.get("status")?.as_str()?;
        if !["waiting","current","stale","signed_out","missing","old","auth_mode","transport","schema","no_limits"].contains(&status) { return None; }
        let seen = number(entry.get("seen"));
        let age = seen.map(|s| now-s);
        let fresh = running && age.is_some_and(|a| (-90.0..=TTL).contains(&a));
        let mut status = if !running || (status!="waiting" && !fresh) { "stale" } else { status };
        let q = entry.get("quotas")?.as_dict()?;
        if q.len()>6 { return None; }
        let mut row = blank_row(slot, true);
        row.insert("id".into(),Value::Str(id.into()));
        let mut valid = 0;
        if status=="current" && fresh {
            for (_, key, _) in AGY_WINDOWS {
                let Some(value)=q.get(key).and_then(Value::as_dict) else { continue; };
                let Some(used)=number(value.get("used")).filter(|n| (0.0..=100.0).contains(n)) else { continue; };
                let reset = match value.get("reset") {
                    Some(Value::None) => None,
                    Some(v) => match number(Some(v)).filter(|r| *r>now && *r<=now+366.0*86400.0) { Some(r)=>Some(r-now), None=>continue },
                    None => continue,
                };
                row.insert(key.into(),Value::Float(used));
                row.insert(format!("{key}_reset"),reset.map_or(Value::None,Value::Float));
                row.insert(format!("{key}_age"),Value::Float(age.unwrap_or(0.0).max(0.0)));
                valid+=1;
            }
            if valid==0 { status="stale"; }
        }
        row.insert("status".into(),Value::Str(status.into()));
        parsed_rows.push((slot, row));
    }
    let mut out = blank_count(true, max_slot);
    for (slot, row) in parsed_rows {
        out[slot - 1] = row;
    }
    Some(out)
}
pub fn rows(enabled: bool) -> Vec<Dict> {
    if !enabled || !cfg!(windows) || lp_devices::rights::elevated() { return blank(false); }
    let Some(local)=std::env::var_os("LOCALAPPDATA") else { return blank(true); };
    let path=std::path::PathBuf::from(local).join("DH1703").join("AGYMulti").join("public.json");
    let Ok(file)=std::fs::File::open(path) else { return blank(true); };
    let mut bytes=Vec::new();
    if file.take(MAX_BYTES+1).read_to_end(&mut bytes).is_err() || bytes.len() as u64>MAX_BYTES { return blank(true); }
    let Ok(text)=std::str::from_utf8(&bytes) else { return blank(true); };
    let Ok(now)=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else { return blank(true); };
    parse(text,now.as_secs_f64()).unwrap_or_else(|| blank(true))
}

/// Merge in-app Chrome-connected Antigravity slots (priority) with legacy `public.json` relay slots.
pub fn merge_slot_rows(mut primary: Vec<Dict>, relay: Vec<Dict>, include_settings_meta: bool) -> Vec<Dict> {
    for relay_row in relay {
        let Some(slot_num) = number(relay_row.get("slot")).filter(|s| *s >= 1.0 && s.fract() == 0.0) else {
            continue;
        };
        let slot = slot_num as usize;
        let relay_has_id = relay_row
            .get("id")
            .is_some_and(|v| matches!(v, Value::Str(s) if !s.is_empty()));
        if !relay_has_id {
            continue;
        }
        let existing_pos = primary
            .iter()
            .position(|d| number(d.get("slot")) == Some(slot_num));
        let primary_empty = existing_pos.is_none_or(|idx| {
            primary[idx]
                .get("id")
                .is_none_or(|v| matches!(v, Value::None))
        });
        if primary_empty {
            let mut chosen = relay_row;
            if include_settings_meta {
                chosen.insert("backend".into(), Value::Str("relay".into()));
                chosen.insert("source".into(), Value::Str("relay".into()));
                chosen.insert("email_masked".into(), Value::None);
                chosen.insert("provisioned".into(), Value::Bool(false));
            }
            if let Some(idx) = existing_pos {
                primary[idx] = chosen;
            } else {
                while primary.len() + 1 < slot {
                    let mut blank_entry = blank_row(primary.len() + 1, true);
                    if include_settings_meta {
                        blank_entry.insert("backend".into(), Value::Str("isolated".into()));
                        blank_entry.insert("source".into(), Value::Str("none".into()));
                        blank_entry.insert("email_masked".into(), Value::None);
                        blank_entry.insert("provisioned".into(), Value::Bool(false));
                    }
                    primary.push(blank_entry);
                }
                primary.push(chosen);
            }
        }
    }
    primary
}

pub fn merged_rows(enabled: bool, include_settings_meta: bool) -> Vec<Dict> {
    let primary = crate::agents_agy_slots::rows(enabled, include_settings_meta);
    let relay = rows(enabled);
    merge_slot_rows(primary, relay, include_settings_meta)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(gen: f64, seen: f64, reset: &str) -> String {
        format!(r#"{{"version":1,"generated":{gen},"rows":[{{"slot":1,"id":"Google1","status":"current","seen":{seen},"quotas":{{"gemini.five_hour":{{"used":20,"reset":{reset}}}}}}}]}}"#)
    }
    #[test] fn keeps_slots_independent() {
        let rows=parse(&sample(999.0,995.0,"1200"),1000.0).unwrap();
        assert_eq!(rows.len(),5);
        assert_eq!(number(rows[0].get("gemini.five_hour")),Some(20.0));
        assert_eq!(number(rows[0].get("gemini.five_hour_reset")),Some(200.0));
        assert!(matches!(rows[1].get("gemini.five_hour"),Some(Value::None)));
    }
    #[test] fn drops_stale_stopped_and_reset() {
        for text in [sample(950.0,995.0,"1200"),sample(999.0,600.0,"1200"),sample(999.0,995.0,"1000")] {
            let rows=parse(&text,1000.0).unwrap();
            assert_eq!(rows[0].get("status").and_then(Value::as_str),Some("stale"));
            assert!(matches!(rows[0].get("gemini.five_hour"),Some(Value::None)));
        }
    }
    #[test] fn rejects_invalid_slot_and_id() {
        assert!(parse(&sample(999.0,995.0,"null").replace("\"slot\":1","\"slot\":0"),1000.0).is_none());
        assert!(parse(&sample(999.0,995.0,"null").replace("\"slot\":1","\"slot\":256"),1000.0).is_none());
        assert!(parse(&sample(999.0,995.0,"null").replace("Google1","bad name"),1000.0).is_none());
    }
    #[test] fn merge_prefers_in_app_slots_and_falls_back_to_relay() {
        let relay = parse(&sample(999.0, 995.0, "1200"), 1000.0).unwrap();
        let mut in_app = blank(true);
        in_app[1].insert("id".into(), Value::Str("Chrome2".into()));
        in_app[1].insert("status".into(), Value::Str("current".into()));
        let merged = merge_slot_rows(in_app, relay, true);
        assert_eq!(merged[0].get("id").and_then(Value::as_str), Some("Google1"));
        assert_eq!(merged[0].get("source").and_then(Value::as_str), Some("relay"));
        assert_eq!(merged[1].get("id").and_then(Value::as_str), Some("Chrome2"));
    }
    #[test] fn test_regression_merge_preserves_slots_beyond_five() {
        let relay = parse(&sample(999.0, 995.0, "1200"), 1000.0).unwrap();
        let mut in_app = blank_count(true, 7);
        in_app[6].insert("id".into(), Value::Str("Acc7".into()));
        in_app[6].insert("status".into(), Value::Str("current".into()));
        let merged = merge_slot_rows(in_app, relay, true);
        assert_eq!(merged.len(), 7);
        assert_eq!(merged[0].get("id").and_then(Value::as_str), Some("Google1"));
        assert_eq!(merged[6].get("id").and_then(Value::as_str), Some("Acc7"));
    }
}
