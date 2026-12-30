//! Per-instance claim keyed by the storage directory (`crate::instance`): two processes never
//! share the same `storage` folder simultaneously, while 2, 10, or more isolated instances run side
//! by side with independent mutexes, lock files, window classes, and ADB ports.
use crate::{link, os, Opt};
use std::sync::atomic::*;
use std::time::{Duration, Instant};
use tinydroid_core::lang;
use tinydroid_core::machine::Machine;
#[cfg(windows)]
use tinydroid_core::tr;

pub enum Claim { /* nobody had it */ New, /* the process before this one has left it to it, for the next app */ Heir, /* somebody else has it */ Taken, /* the system does not say whether somebody has it, and why */ Unknown(String) }
/// With this code a process ends when this instance is already running
pub const TAKEN: i32 = 3;

/// Try to get it, for so long
fn within(most: Duration) -> Claim { let t = Instant::now(); loop { match os::one::claim() { Claim::Taken if t.elapsed() < most => std::thread::sleep(Duration::from_millis(20)), c => return c } } }
/// Before anything is read or written: this process owns its storage instance from now on, or it ends here.
/// `turn`: a script has started it, and it waits until another run on the same storage finishes.
pub fn claim(o: &mut Opt, turn: bool) {
    // a program of an app needs none: it is a part of the instance that has started it, and of nobody else's
    if o.program { if !os::one::child() { eprintln!("--program: no app has started this"); std::process::exit(TAKEN); } return; }
    // one that was ended a moment ago may still be on its way out; and on Windows whoever follows another process may be here before that has said so
    let mut c = within(Duration::from_millis(if cfg!(windows) && (o.age != 0. || std::env::args().any(|a| a == "--from" || a == "--rose")) { 10_000 } else { 300 }));
    if let Claim::Heir = c { return; }
    // an address from the browser is for the instance that runs, which has no ear for a moment while it goes over to another app
    if let Some(u) = &o.link {
        let d = std::path::absolute(&o.data).map_or(o.data.clone(), |p| p.to_string_lossy().into_owned());
        for _ in 0..100 {
            if !matches!(c, Claim::Taken) { break; }
            match link::pass(&d, u) { Some(false) => c = within(Duration::from_millis(100)), Some(true) => std::process::exit(0), None => { eprintln!("nobody waits for this address"); std::process::exit(0) } }
        }
    }
    #[cfg(windows)]
    let check = std::env::args().any(|a| a == "--check");
    #[cfg(windows)]
    if o.window && !check && !matches!(c, Claim::Unknown(_)) {
        let files: Vec<String> = Some(&o.apk).filter(|a| !a.is_empty()).into_iter().chain(&o.apps).map(|a| std::path::absolute(a).map_or(a.clone(), |p| p.to_string_lossy().into_owned())).collect();
        if let Some(code) = os::one::meet(matches!(c, Claim::New), &files) { std::process::exit(code); }
        c = Claim::New;
    }
    if cfg!(feature = "trace") && turn { while let Claim::Taken = c { c = within(Duration::from_secs(60)); } }
    if let Claim::Taken = c { c = within(Duration::from_secs(1)); }
    // what one process tells the next one means nothing when somebody else says it
    if let Claim::New | Claim::Heir = c { (o.age, o.fds, o.afds) = (0., None, None); #[cfg(windows)] { (o.from, o.died, o.rose) = (0, None, None); } return; }
    // in English where it goes to a terminal or a log
    let why = |tr: fn(&'static str) -> &'static str| match &c {
        Claim::Unknown(e) => lang::fill(tr("MultiDroid can't lock this instance folder: {0}"), &[e]),
        _ => tr("This MultiDroid instance is already running. Use --instance <name> or --new to open another one.").to_string(),
    };
    #[cfg(unix)]
    let by = if let Claim::Taken = c { os::one::whose().map_or(String::new(), |p| format!(" It is process {p}.")) } else { String::new() };
    #[cfg(windows)]
    let by = "";
    eprintln!("{}{by}", why(|x| x));
    #[cfg(windows)]
    if o.window { os::window::say(&[&why(lang::find), if check { tr!("Close that one first, then check again.") } else { "" }]); }
    std::process::exit(TAKEN)
}
/// Every few seconds verify this process still holds its storage lock.
pub fn look(m: &mut Machine) {
    static BEGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    static NEXT: AtomicU64 = AtomicU64::new(EVERY);
    const EVERY: u64 = 5;
    let now = BEGIN.get_or_init(Instant::now).elapsed().as_secs();
    if now < NEXT.load(Ordering::Relaxed) { return; }
    NEXT.store(now + EVERY, Ordering::Relaxed);
    if os::one::look() { return; }
    eprintln!("This MultiDroid instance ends because it lost its storage lock.");
    tinydroid_core::hands::halt();
    crate::leave(m);
    #[cfg(windows)]
    os::window::end(TAKEN as u32);
    #[cfg(unix)]
    std::process::exit(TAKEN)
}
