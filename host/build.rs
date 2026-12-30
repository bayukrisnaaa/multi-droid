//! Icon, version and manifest of the Windows program. host/win/multi-droid.o is made from multi-droid.rc by
//! `llvm-windres multi-droid.rc -O coff -o multi-droid.o` (or `zig rc /:auto-includes none /:output-format coff /:target x64 multi-droid.rc multi-droid.o`).
//! And with TINYDROID_OWN=<file.zip> those parts of the image that belong to this very version: see `own.rs`.
fn main() {
    println!("cargo:rerun-if-changed=win/multi-droid.o");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let win = format!("{}/win", std::env::var("CARGO_MANIFEST_DIR").unwrap());
        // On Windows itself gcc links a manifest of its own, puts it in front, and Windows sees nothing else: no icon and no version. It joins the two only
        // if ours comes from windres, which every gcc there has beside it.
        let own = format!("{}/multi-droid.o", std::env::var("OUT_DIR").unwrap());
        let here = std::env::var("HOST").is_ok_and(|h| h.contains("windows")) && std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "gnu");
        let made = here && std::process::Command::new("windres").args(["multi-droid.rc", "-O", "coff", "-o", &own]).current_dir(&win).status().is_ok_and(|s| s.success());
        for f in ["rc", "ico", "manifest"] { println!("cargo:rerun-if-changed=win/multi-droid.{f}"); }
        println!("cargo:rustc-link-arg-bins={}", if made { own } else { format!("{win}/multi-droid.o") });
    }
    println!("cargo:rerun-if-env-changed=TINYDROID_OWN");
    let own = std::env::var("TINYDROID_OWN").unwrap_or_default();
    if !own.is_empty() { println!("cargo:rerun-if-changed={own}"); }
    let b = if own.is_empty() { vec![] } else { std::fs::read(&own).expect("TINYDROID_OWN") };
    std::fs::write(format!("{}/own.zip", std::env::var("OUT_DIR").unwrap()), b).unwrap();
}
