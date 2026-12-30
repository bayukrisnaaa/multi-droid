//! Per-instance claim (`crate::one`) on Windows: a mutex and lock file keyed by this instance's
//! canonical storage directory (`crate::instance`). Separate storage folders get distinct mutexes,
//! lock files, events, and window classes, so 10+ MultiDroid instances run concurrently while a
//! duplicate launch on the exact same storage brings that instance's window to front safely.
use super::api::*;
use super::window::{ask, aware, say};
use crate::one::{Claim, TAKEN};
use std::sync::atomic::*;
use std::time::{Duration, Instant};
use tinydroid_core::tr;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexExW(a: *const Rights, n: *const u16, flags: u32, access: u32) -> H;
    fn ReleaseMutex(h: H) -> i32;
    fn CreateEventExW(a: *const Rights, n: *const u16, flags: u32, access: u32) -> H;
    fn OpenEventW(access: u32, inherit: i32, n: *const u16) -> H;
    fn QueryFullProcessImageNameW(p: H, how: u32, b: *mut u16, n: *mut u32) -> i32;
    fn LockFileEx(h: H, how: u32, zero: u32, lo: u32, hi: u32, o: *mut Overlapped) -> i32;
}
#[link(name = "user32")]
extern "system" { fn IsWindowVisible(w: H) -> i32; }
#[repr(C)] struct Rights { size: u32, list: *const u32, inherit: i32 }
/// Waiting for it and letting go of it: all that anybody may do
const USE: u32 = 0x10_0001;
/// Everyone (`S-1-1-0`) gets `USE` so another elevation level sees the same instance lock.
static LIST: [u32; 12] = [0x8004_0001, 0, 0, 0, 20, 0x1c_0002, 1, 0x14_0000, USE, 0x0101, 0x0100_0000, 0];
const ALL: Rights = Rights { size: std::mem::size_of::<Rights>() as u32, list: &LIST as *const _ as *const u32, inherit: 0 };
const PREFIX: &[u8] = b"Global\\MultiDroid_";
/// Initialized once before threads or crash handlers run, so `name()` and `lock()` need no heap.
static KEY_BYTES: [AtomicU8; 16] = [const { AtomicU8::new(b'0') }; 16];
static mut LOCK_WIDE: [u16; 1024] = [0; 1024];

/// Store this instance's 16-hex key and `<data>\.multidroid.lock` path without later heap allocations.
pub fn init(key: &str, lock_path: &str) {
    for (slot, b) in KEY_BYTES.iter().zip(key.bytes()) { slot.store(b, Ordering::Relaxed); }
    let w = super::fs::long(lock_path);
    unsafe {
        let n = w.len().min(LOCK_WIDE.len() - 1);
        LOCK_WIDE[..n].copy_from_slice(&w[..n]);
        LOCK_WIDE[n] = 0;
    }
}
/// `Global\MultiDroid_<key16>` or `Global\MultiDroid_<key16>_<pid8>` (no heap allocation).
fn name(of: Option<u32>) -> [u16; 64] {
    let mut b = [0u16; 64];
    let mut i = 0;
    for &c in PREFIX { b[i] = c as u16; i += 1; }
    for slot in &KEY_BYTES { b[i] = slot.load(Ordering::Relaxed) as u16; i += 1; }
    if let Some(p) = of {
        b[i] = b'_' as u16; i += 1;
        for k in 0..8 { b[i + k] = b"0123456789abcdef"[(p >> (28 - 4 * k) & 15) as usize] as u16; }
    }
    b
}
/// The handle to the mutex that stays open in this process
static HELD: AtomicIsize = AtomicIsize::new(0);
/// The mutex, and whether it was not there before; then it belongs to this thread
unsafe fn open() -> (H, bool) { let h = CreateMutexExW(&ALL, name(None).as_ptr(), 1, USE); (h, h != 0 && GetLastError() != 183) }
/// Wait for it. 0x80: whoever had it has died with it
unsafe fn get(h: H, ms: u32) -> bool { matches!(WaitForSingleObject(h, ms), 0 | 0x80) }
/// Per-instance lock file handle and its file ID. Released automatically by Windows if the process dies.
static FILE: AtomicIsize = AtomicIsize::new(0);
static WHICH: AtomicU64 = AtomicU64::new(0);
unsafe fn number(h: H) -> u64 { super::fs::info(h).map_or(0, |i| (i.ihi as u64) << 32 | i.ilo as u64) }
unsafe fn open_lock(path: *const u16) -> H { CreateFileW(path, 0xc000_0000, 7, 0, 4, 0x80, 0) }
/// Lock this instance's `.multidroid.lock`, waiting up to `ms` during app-switch handoff.
#[allow(static_mut_refs)]
unsafe fn lock(ms: u128) -> bool {
    if LOCK_WIDE[0] == 0 { return true; }
    let f = open_lock(LOCK_WIDE.as_ptr());
    if f == BAD { return true; }
    let t = Instant::now();
    loop {
        if LockFileEx(f, 3, 0, 1, 0, &mut Overlapped::default()) != 0 { WHICH.store(number(f), Ordering::Relaxed); FILE.store(f, Ordering::Relaxed); return true; }
        let taken = GetLastError() == 33;
        if !taken || t.elapsed().as_millis() >= ms { CloseHandle(f); return !taken; }
        Sleep(10);
    }
}
/// Non-blocking check for `--new` / `--list`: is another process holding `data_dir`'s lock file?
pub fn probe_locked(data_dir: &str) -> bool {
    let p = crate::instance::lock_file(data_dir);
    if !std::path::Path::new(&p).exists() { return false; }
    let w = super::fs::long(&p);
    unsafe {
        let f = open_lock(w.as_ptr());
        if f == BAD { return false; }
        let ok = LockFileEx(f, 3, 0, 1, 0, &mut Overlapped::default()) != 0;
        let busy = !ok && GetLastError() == 33;
        CloseHandle(f);
        busy
    }
}
/// Is it there yet? By file ID, because a handle closed externally may refer to something else.
unsafe fn locked() -> bool { let f = FILE.load(Ordering::Relaxed); f == 0 || number(f) == WHICH.load(Ordering::Relaxed) }
/// Has this process been named as a handoff heir for this instance?
unsafe fn named(pid: u32) -> bool { let h = OpenEventW(0x10_0000, 0, name(Some(pid)).as_ptr()); if h != 0 { CloseHandle(h); } h != 0 }
/// Name the successor process (app switch, crash recovery, or self) for this instance. Zero-heap.
pub fn give(p: H) {
    unsafe {
        let e = CreateEventExW(&ALL, name(Some(GetProcessId(p))).as_ptr(), 0, USE);
        for h in [HELD.load(Ordering::Relaxed), e] { let mut to = 0; DuplicateHandle(GetCurrentProcess(), h, p, &mut to, 0, 0, 2); }
        CloseHandle(e);
    }
}
/// Release the instance lock so the successor can begin.
pub fn let_go() { unsafe { let (there, f) = (locked(), FILE.swap(0, Ordering::Relaxed)); if there && f != 0 { CloseHandle(f); } while ReleaseMutex(HELD.load(Ordering::Relaxed)) != 0 {} } }
pub fn claim() -> Claim {
    unsafe {
        let (h, new) = open();
        if h == 0 { let e = GetLastError(); return if e == 5 { Claim::Taken } else { Claim::Unknown(std::io::Error::from_raw_os_error(e as i32).to_string()) }; }
        if !new && !(named(GetCurrentProcessId()) && get(h, 60_000)) { CloseHandle(h); return Claim::Taken; }
        if !lock(if new { 0 } else { 5000 }) { ReleaseMutex(h); CloseHandle(h); return Claim::Taken; }
        HELD.store(h, Ordering::Relaxed);
        if !new { return Claim::Heir; }
        give(GetCurrentProcess());
        Claim::New
    }
}
/// Is the instance claim still intact? Allowed to reacquire once on transient loss, never twice.
pub fn look() -> bool {
    static LOST: AtomicBool = AtomicBool::new(false);
    unsafe {
        let (h, new) = open();
        let mine = h != 0 && (new || get(h, 0));
        if new { HELD.store(h, Ordering::Relaxed); give(GetCurrentProcess()); } else if h != 0 { CloseHandle(h); }
        mine && (!new && locked() || !LOST.swap(true, Ordering::Relaxed) && (locked() || lock(0)))
    }
}
/// Has this instance (or one of its `--program` children) started this process?
pub fn child() -> bool {
    unsafe {
        let me = GetCurrentProcessId();
        let l = CreateToolhelp32Snapshot(2, 0);
        if l == BAD { return false; }
        let (mut e, mut all): (Program, Vec<(u32, u32)>) = (std::mem::zeroed(), vec![]);
        e.size = std::mem::size_of::<Program>() as u32;
        let mut more = Process32FirstW(l, &mut e);
        while more != 0 { all.push((e.pid, e.parent)); more = Process32NextW(l, &mut e); }
        CloseHandle(l);
        let file = |p: u32| { let h = OpenProcess(0x1000, 0, p); let (mut b, mut n) = (vec![0u16; 32768], 32768); let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0; if h != 0 { CloseHandle(h); } ok.then(|| b[..n as usize].to_vec()) };
        let Some(f) = file(me) else { return false };
        let mut p = me;
        for _ in 0..all.len() {
            p = all.iter().find(|x| x.0 == p).map_or(0, |x| x.1);
            if p == 0 || file(p).as_ref() != Some(&f) { return false; }
            if named(p) { return true; }
        }
        false
    }
}

// ---- duplicate start on the same storage folder, and this instance's window ----
/// Who is there? Answers with its version.
pub const WELL: u32 = 0x8002;
/// As a number: 1.2.3 is 1_001_002_003
pub fn version() -> usize { env!("CARGO_PKG_VERSION").split('.').fold(1, |a, x| a * 1000 + x.parse::<usize>().unwrap_or(0) % 1000) }
/// What WM_COPYDATA brings: the folder of the instance and an address for one of its apps, or files to open, a line for each
#[repr(C)] pub struct Copied { pub kind: usize, pub n: u32, pub p: *const u8 }
pub const LINK: usize = 0x4d4c_4e4b;
pub const FILES: usize = 0x4d4c_4e4c;
unsafe fn front(w: H) { if IsIconic(w) != 0 { ShowWindow(w, 9); } SetForegroundWindow(w); }
/// Send data to the running window of this exact instance and bring it to the front.
pub fn tell(kind: usize, s: &str) -> bool {
    let cls = wide(crate::instance::window_class());
    let (c, mut w) = (Copied { kind, n: s.len() as u32, p: s.as_ptr() }, 0);
    loop {
        w = unsafe { FindWindowExW(0, w, cls.as_ptr(), std::ptr::null()) };
        if w == 0 { return false; }
        let mut r = 0;
        unsafe { if SendMessageTimeoutW(w, 0x4a, 0, &c as *const Copied as isize, 2, 3000, &mut r) != 0 && r == 1 { front(w); return true; } }
    }
}
/// The window of another process owning this same instance folder, its PID, and whether visible.
unsafe fn find() -> Option<(H, u32, bool)> {
    let cls = wide(crate::instance::window_class());
    let (mut w, mut hidden) = (0, None);
    loop {
        w = FindWindowExW(0, w, cls.as_ptr(), std::ptr::null());
        if w == 0 { return hidden; }
        let mut p = 0;
        GetWindowThreadProcessId(w, &mut p);
        if IsWindowVisible(w) != 0 { return Some((w, p, true)); }
        hidden = Some((w, p, false));
    }
}
/// Another process already owns this same storage folder: bring it forward and hand it files, or replace if stuck/different version.
pub fn meet(mut have: bool, files: &[String]) -> Option<i32> {
    aware();
    let t = Instant::now();
    let (mut until, mut stays) = (None, false);
    loop {
        have = have || matches!(claim(), Claim::New | Claim::Heir);
        let (there, late) = (unsafe { find() }, t.elapsed().as_secs());
        match there {
            None if have => return None,
            _ if until.is_some_and(|u| Instant::now() > u) => { say(&[tr!("The other MultiDroid instance doesn't close. End it in the Task Manager, then try again.")]); return Some(TAKEN); }
            _ if until.is_some() => {}
            Some((w, p, true)) => unsafe {
                let mut v = 0;
                if SendMessageTimeoutW(w, WELL, 0, 0, 2, 3000, &mut v) == 0 {
                    match GetLastError() {
                        5 => { say(&[tr!("This MultiDroid instance is already running as administrator. Use --instance <name> or --new to open another one.")]); return Some(TAKEN); }
                        0 | 1460 => {
                            if ask(&[tr!("The MultiDroid instance that was opened before is stuck."), tr!("End it and start again?")], 0x34) != 6 { return Some(TAKEN); }
                            let h = OpenProcess(1, 0, p);
                            TerminateProcess(h, 1);
                            if h != 0 { CloseHandle(h); }
                            until = Some(Instant::now() + Duration::from_secs(5));
                        }
                        _ => {}
                    }
                    continue;
                }
                if v != version() && !stays {
                    let old = if v >= 1_000_000_000 { tr!("MultiDroid {0} is still open.", format!("{}.{}.{}", v / 1_000_000 % 1000, v / 1000 % 1000, v % 1000)) } else { tr!("Another version of MultiDroid is still open.").into() };
                    stays = ask(&[&old, &tr!("Close it and open MultiDroid {0}?", env!("CARGO_PKG_VERSION"))], 0x24) != 6;
                    if !stays { PostMessageW(w, 0x10, 0, 0); until = Some(Instant::now() + Duration::from_secs(20)); continue; }
                }
                if files.is_empty() { front(w); return Some(0); }
                if tell(FILES, &files.join("\n")) { return Some(0); }
                if late >= 10 { front(w); say(&[tr!("The MultiDroid instance that is open can't take files right now. Try again later.")]); return Some(TAKEN); }
            },
            Some(_) if late < 90 => {}
            None if late < 5 => {}
            _ => { say(&[tr!("This MultiDroid instance is already running without a window. Use --instance <name> or --new to open another one.")]); return Some(TAKEN); }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
