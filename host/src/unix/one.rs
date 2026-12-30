//! Per-instance claim (`crate::one`) on Linux: `flock` + `fcntl(F_SETLK)` on `<data>/.multidroid.lock`.
//! Distinct storage directories run concurrently (10+ instances side by side), while two processes
//! cannot corrupt the same storage folder. The fd survives `exec` via `keep()` and `F_SETOWN`.
use super::sock;
use crate::one::Claim;
use std::ffi::CString;
use std::os::unix::fs::MetadataExt;
use std::sync::atomic::*;
use std::sync::Mutex;

/// Active lock fds held by this process for the current instance.
static HELD: Mutex<Vec<i32>> = Mutex::new(Vec::new());
fn last() -> i32 { std::io::Error::last_os_error().raw_os_error().unwrap_or(5) }
fn at(s: i32) -> String { format!("/proc/self/fd/{s}") }
fn lock_path() -> String { crate::instance::lock_path() }
fn id_of(p: &str) -> Option<(u64, u64)> { let m = std::fs::metadata(p).ok()?; m.is_file().then(|| (m.dev(), m.ino())) }
fn open_file(path: &str, create: bool) -> i32 {
    let Ok(c) = CString::new(path) else { return -1 };
    let flags = libc::O_RDWR | libc::O_CLOEXEC | if create { libc::O_CREAT } else { 0 };
    unsafe { libc::open(c.as_ptr(), flags, 0o600) }
}
fn whole() -> libc::flock { libc::flock { l_type: libc::F_WRLCK as _, l_whence: libc::SEEK_SET as _, l_start: 0, l_len: 0, l_pid: 0 } }
fn lock(s: i32) -> i32 { if unsafe { libc::flock(s, libc::LOCK_EX | libc::LOCK_NB) == 0 && libc::fcntl(s, libc::F_SETLK, &whole()) == 0 } { 0 } else { last() } }

/// Non-blocking check for `--new` / `--list`: avoid opening our own active lock file (closing an fd drops POSIX `fcntl` locks).
pub fn probe_locked(data_dir: &str) -> bool {
    let p = crate::instance::lock_file(data_dir);
    if !HELD.lock().unwrap().is_empty() && p == lock_path() { return true; }
    if !std::path::Path::new(&p).exists() { return false; }
    let s = open_file(&p, false);
    if s < 0 { return false; }
    let mut l = whole();
    let r = unsafe { libc::fcntl(s, libc::F_GETLK, &mut l) };
    sock::close(s);
    r == 0 && l.l_type != libc::F_UNLCK as i16 && l.l_pid > 0
}

pub fn claim() -> Claim {
    let path = lock_path();
    if let Some((d, _)) = path.rsplit_once('/') { let _ = std::fs::create_dir_all(d); }
    let me = std::process::id() as i32;
    let mut held = HELD.lock().unwrap();
    let here = id_of(&path);
    *held = std::fs::read_dir("/proc/self/fd").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).filter(|s| here.is_some() && id_of(&at(*s)) == here && unsafe { libc::fcntl(*s, libc::F_GETOWN) } == me).collect();
    let heir = !held.is_empty();
    for s in held.iter() { sock::alone(*s); if lock(*s) == libc::EAGAIN { return Claim::Taken; } }
    if !heir {
        let s = open_file(&path, true);
        let e = if s < 0 { last() } else { lock(s) };
        if e != 0 {
            if s >= 0 { sock::close(s); }
            return if e == libc::EAGAIN { Claim::Taken } else { Claim::Unknown(format!("{path}: {}", std::io::Error::from_raw_os_error(e))) };
        }
        unsafe { libc::fcntl(s, libc::F_SETOWN, me); }
        held.push(s);
    }
    if heir { Claim::Heir } else { Claim::New }
}

/// Keep the lock fd open across `exec` when switching apps.
pub fn keep() { let here = id_of(&lock_path()); for s in HELD.lock().unwrap().iter() { if here.is_some() && id_of(&at(*s)) == here { super::inherit(*s); } } }

/// Verify the instance lock is still held; allow one recovery attempt.
pub fn look() -> bool {
    static LOST: AtomicBool = AtomicBool::new(false);
    let here = id_of(&lock_path());
    let mine: Vec<i32> = HELD.lock().unwrap().iter().copied().filter(|s| id_of(&at(*s)).is_some()).collect();
    let there = !mine.is_empty() && mine.iter().all(|s| lock(*s) != libc::EAGAIN) && (here.is_none() || mine.iter().any(|s| id_of(&at(*s)) == here));
    there || !LOST.swap(true, Ordering::Relaxed) && matches!(claim(), Claim::New | Claim::Heir)
}

/// PID holding this instance's lock file, if visible.
pub fn whose() -> Option<i32> {
    let p = lock_path();
    let (s, mut l) = (open_file(&p, false), whole());
    if s < 0 { return None; }
    let r = unsafe { libc::fcntl(s, libc::F_GETLK, &mut l) };
    sock::close(s);
    (r == 0 && l.l_type != libc::F_UNLCK as i16 && l.l_pid > 0).then_some(l.l_pid)
}

/// True if this process was spawned by the running instance owning the same storage lock.
pub fn child() -> bool {
    let file = |p: &str| std::fs::metadata(format!("/proc/{p}/exe")).map(|m| (m.dev(), m.ino())).ok();
    let parent = |p: i32| std::fs::read_to_string(format!("/proc/{p}/stat")).ok()?.rsplit_once(") ")?.1.split(' ').nth(1)?.parse::<i32>().ok();
    let Some(me) = file("self") else { return false };
    let up: Vec<i32> = std::iter::successors(Some(std::os::unix::process::parent_id() as i32), |p| parent(*p)).take_while(|p| file(&p.to_string()) == Some(me)).collect();
    !up.is_empty() && whose().is_some_and(|p| up.contains(&p))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_storage_dirs_lock_independently() {
        let root = std::env::temp_dir().join(format!("multidroid-lock-test-{}", std::process::id()));
        let (d1, d2) = (root.join("inst1"), root.join("inst2"));
        std::fs::create_dir_all(&d1).unwrap();
        std::fs::create_dir_all(&d2).unwrap();
        let p1 = crate::instance::lock_file(d1.to_str().unwrap());
        let p2 = crate::instance::lock_file(d2.to_str().unwrap());
        let f1 = open_file(&p1, true);
        let f2 = open_file(&p2, true);
        assert!(f1 >= 0 && f2 >= 0);
        assert_eq!(lock(f1), 0);
        // A different storage directory locks cleanly at the exact same time.
        assert_eq!(lock(f2), 0);
        // Re-opening and locking the same file via a separate open description fails with EAGAIN.
        let dup = open_file(&p1, false);
        assert_eq!(lock(dup), libc::EAGAIN);
        sock::close(dup);
        sock::close(f1);
        sock::close(f2);
        let _ = std::fs::remove_dir_all(root);
    }
}
