//! Per-instance identity, paths, lock names, window class, and ADB port selection for MultiDroid.
//! Each instance is keyed by its canonical storage directory so 2, 10, or more isolated instances
//! can run simultaneously on one computer — whether via `--instance <id>`, `--new`, `--data <dir>`,
//! or copied folders — while two processes are still prevented from corrupting the same storage.
use std::sync::atomic::{AtomicU16, AtomicU32, Ordering};
use std::sync::OnceLock;

/// Upper bound probed by `--new` when picking the first free numbered slot.
pub const MAX_SLOTS: u32 = 64;

static KEY: OnceLock<String> = OnceLock::new();
static ID: OnceLock<String> = OnceLock::new();
static DATA: OnceLock<String> = OnceLock::new();
static LOCK_PATH: OnceLock<String> = OnceLock::new();
static CLASS: OnceLock<String> = OnceLock::new();
static SLOT: AtomicU32 = AtomicU32::new(0);
static ADB_PORT: AtomicU16 = AtomicU16::new(0);

/// Validate an instance ID: 1..=32 ASCII letters, digits, `-`, or `_`.
pub fn sanitize_id(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 32 {
        return Err(format!("instance id must be 1-32 characters, got {raw:?}"));
    }
    if !s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
        return Err(format!("instance id {raw:?} may only contain ASCII letters, digits, '-' and '_'"));
    }
    Ok(s.to_string())
}

/// Positive slot number if `id` is purely numeric (`1..=999`).
pub fn slot_number(id: &str) -> Option<u32> {
    id.parse::<u32>().ok().filter(|&n| (1..=999).contains(&n))
}

/// Normalize a storage path before hashing so `C:\A\B\`, `\\?\C:\A\B`, and `c:/a/b` map identically on Windows.
pub fn normalize_for_key(data_dir: &str, case_insensitive: bool) -> String {
    let mut s = data_dir.replace('\\', "/");
    if let Some(rest) = s.strip_prefix("//?/UNC/") {
        s = format!("//{rest}");
    } else if let Some(rest) = s.strip_prefix("//?/") {
        s = rest.to_string();
    }
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    if case_insensitive {
        s.make_ascii_lowercase();
    }
    s
}

/// 16-hex FNV-1a key uniquely identifying a storage directory.
pub fn key_for_with(data_dir: &str, case_insensitive: bool) -> String {
    let norm = normalize_for_key(data_dir, case_insensitive);
    let h = norm.bytes().fold(0xcbf2_9ce4_8422_2325u64, |acc, b| (acc ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}

pub fn key_for(data_dir: &str) -> String {
    key_for_with(data_dir, cfg!(windows))
}

/// Lock file path sitting beside `data/` and `storage/` (never exposed to apps inside `/data` or `/sdcard`).
pub fn lock_file(data_dir: &str) -> String {
    let sep = if cfg!(windows) { '\\' } else { '/' };
    format!("{}{sep}.multidroid.lock", data_dir.trim_end_matches(['/', '\\']))
}

/// Storage directory for an instance ID under `base_dir`: slot `"1"` keeps `storage` for single-install compatibility.
pub fn data_dir_for(base_dir: &str, id: &str) -> String {
    let sep = if cfg!(windows) { '\\' } else { '/' };
    let base = base_dir.trim_end_matches(['/', '\\']);
    if id == "1" {
        format!("{base}{sep}storage")
    } else {
        format!("{base}{sep}instances{sep}{id}")
    }
}

/// Writable fallback inside `%LOCALAPPDATA%\MultiDroid` when the program directory is read-only.
pub fn else_dir(local_appdata: &str, id: Option<&str>, origin_data_dir: &str) -> String {
    let base = local_appdata.trim_end_matches(['/', '\\']);
    match id {
        Some(i) if i != "1" => format!("{base}\\MultiDroid\\instances\\{i}"),
        _ => {
            let k = key_for_with(origin_data_dir, true);
            format!("{base}\\MultiDroid\\by-{}", &k[..8])
        }
    }
}

/// Odd ADB ports to try automatically: slot's preferred emulator port first, then 5555..=5585 (auto-detected by adb), then 5587..=5655.
pub fn adb_port_candidates(slot: Option<u32>) -> Vec<u16> {
    let mut out = Vec::with_capacity(52);
    if let Some(s) = slot {
        let p = 5555u32.saturating_add(s.saturating_sub(1).saturating_mul(2));
        if p <= 5655 && p % 2 == 1 {
            out.push(p as u16);
        }
    }
    for p in (5555u16..=5585).step_by(2).chain((5587u16..=5655).step_by(2)) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

pub fn label(id: Option<&str>) -> String {
    match id {
        Some(i) if !i.is_empty() => format!("MultiDroid #{i}"),
        _ => "MultiDroid".into(),
    }
}

pub fn serial(id: Option<&str>, key: &str) -> String {
    match id {
        Some(i) if !i.is_empty() => format!("MD-{i}"),
        _ => format!("MD-{}", &key[..8.min(key.len())]),
    }
}

/// Initialize global instance identity before claiming locks, creating windows, or spawning helpers.
pub fn init(data_dir: &str, id: Option<&str>) {
    let k = key_for(data_dir);
    let lp = lock_file(data_dir);
    let cls = format!("MultiDroid_{k}");
    let _ = DATA.set(data_dir.to_string());
    let _ = LOCK_PATH.set(lp.clone());
    let _ = CLASS.set(cls);
    if let Some(i) = id.filter(|s| !s.is_empty()) {
        let _ = ID.set(i.to_string());
        if let Some(n) = slot_number(i) {
            SLOT.store(n, Ordering::Relaxed);
        }
    }
    let _ = KEY.set(k.clone());
    #[cfg(windows)]
    crate::os::one::init(&k, &lp);
}

pub fn key() -> &'static str {
    KEY.get().map_or("0000000000000000", String::as_str)
}

pub fn id() -> Option<&'static str> {
    ID.get().map(String::as_str)
}

pub fn slot() -> Option<u32> {
    let n = SLOT.load(Ordering::Relaxed);
    (n > 0).then_some(n)
}

pub fn data_dir() -> &'static str {
    DATA.get().map_or("", String::as_str)
}

pub fn lock_path() -> String {
    LOCK_PATH.get().cloned().unwrap_or_else(|| lock_file(data_dir()))
}

pub fn window_class() -> &'static str {
    CLASS.get().map_or("MultiDroid", String::as_str)
}

pub fn display_name() -> String {
    label(id())
}

pub fn serial_no() -> String {
    serial(id(), key())
}

pub fn set_adb_port(port: u16) {
    ADB_PORT.store(port, Ordering::Relaxed);
}

pub fn adb_port() -> u16 {
    ADB_PORT.load(Ordering::Relaxed)
}

/// Window title including instance name, optional ADB port, game mode, RAM, and WebView memory.
pub fn title(game_mode: bool, game_label: &str, ram_mb: u64, web_mb: u64) -> String {
    let port = adb_port();
    let adb = if port != 0 { format!(" (ADB {port})") } else { String::new() };
    let game = if game_mode { format!(", {game_label}") } else { String::new() };
    let web = if web_mb != 0 { format!(" + web {web_mb} MB") } else { String::new() };
    format!("{}{adb}{game}, {ram_mb} MB RAM{web}", display_name())
}

pub fn is_locked(data_dir: &str) -> bool {
    crate::os::one::probe_locked(data_dir)
}

/// Return the first free numbered slot in `1..=max` and its storage path under `base_dir`.
pub fn pick_free_slot(base_dir: &str, max: u32) -> Option<(u32, String)> {
    (1..=max).find_map(|n| {
        let d = data_dir_for(base_dir, &n.to_string());
        (!is_locked(&d)).then_some((n, d))
    })
}

/// List known instances under `base_dir`: `(id, path, running)`.
pub fn list_instances(base_dir: &str) -> Vec<(String, String, bool)> {
    let mut out = vec![];
    let d1 = data_dir_for(base_dir, "1");
    if std::path::Path::new(&d1).exists() {
        out.push(("1".into(), d1.clone(), is_locked(&d1)));
    }
    let inst_root = std::path::Path::new(base_dir).join("instances");
    if let Ok(rd) = std::fs::read_dir(inst_root) {
        let mut rest: Vec<(String, String)> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if !p.is_dir() {
                    return None;
                }
                let n = e.file_name().to_str()?.to_string();
                if n == "1" {
                    return None;
                }
                Some((n, p.to_string_lossy().into_owned()))
            })
            .collect();
        rest.sort_by(|a, b| match (slot_number(&a.0), slot_number(&b.0)) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.0.cmp(&b.0),
        });
        for (n, p) in rest {
            let locked = is_locked(&p);
            out.push((n, p, locked));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_and_slot() {
        assert_eq!(sanitize_id("1").unwrap(), "1");
        assert_eq!(sanitize_id(" 10 ").unwrap(), "10");
        assert_eq!(sanitize_id("work_app-2").unwrap(), "work_app-2");
        for bad in ["", ".", "..", "a/b", "a\\b", "has space", &"a".repeat(33)] {
            assert!(sanitize_id(bad).is_err(), "{bad:?}");
        }
        assert_eq!((slot_number("1"), slot_number("10"), slot_number("0"), slot_number("work")), (Some(1), Some(10), None, None));
    }

    #[test]
    fn keys_normalize_and_isolate() {
        let a = key_for_with(r"\\?\C:\MultiDroid\instances\1\", true);
        let b = key_for_with("c:/multidroid/instances/1", true);
        let c = key_for_with("c:/multidroid/instances/2", true);
        assert_eq!(a.len(), 16);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(key_for_with("/tmp/A", false), key_for_with("/tmp/a", false));
    }

    #[test]
    fn ten_plus_unique_keys_serials_and_ports() {
        let mut keys = std::collections::HashSet::new();
        let mut ports = std::collections::HashSet::new();
        let mut serials = std::collections::HashSet::new();
        for n in 1..=12u32 {
            let id = n.to_string();
            let d = data_dir_for("/opt/multi-droid", &id);
            let k = key_for_with(&d, false);
            assert!(keys.insert(k.clone()));
            assert!(serials.insert(serial(Some(&id), &k)));
            let p = adb_port_candidates(Some(n))[0];
            assert_eq!(p, 5555 + (n as u16 - 1) * 2);
            assert!(ports.insert(p));
        }
        assert_eq!(adb_port_candidates(Some(10))[0], 5573);
        assert_eq!(adb_port_candidates(None)[0], 5555);
        assert!(adb_port_candidates(None).len() >= 50);
    }

    #[test]
    fn read_only_fallback_isolates_copies_and_instances() {
        let a = else_dir(r"C:\Users\u\AppData\Local", None, r"C:\Program Files\MD-1\storage");
        let b = else_dir(r"C:\Users\u\AppData\Local", None, r"C:\Program Files\MD-2\storage");
        let c = else_dir(r"C:\Users\u\AppData\Local", Some("10"), r"C:\Program Files\MD-1\storage");
        assert_ne!(a, b);
        assert!(c.ends_with(r"\MultiDroid\instances\10"));
    }

    #[test]
    fn labels_and_titles() {
        assert_eq!(label(None), "MultiDroid");
        assert_eq!(label(Some("3")), "MultiDroid #3");
        let t = title(true, "game mode", 24, 0);
        assert!(t.contains("MultiDroid") && t.contains("game mode") && t.contains("24 MB RAM"));
    }
}
