# MultiDroid

**Multi-Instance Android 11 (API 30) Compatibility Layer for Windows** — maintained by **[@bayukrisnaaa](https://github.com/bayukrisnaaa/multi-droid)**.

Run **2, 10, or more** isolated Android instances simultaneously on Windows without a heavy VM or BIOS virtualization. No RAM budget limit or memory packing is enforced by default (full host RAM is reported; pass `--budget MB` to cap if desired). Telemetry is disabled by default.

## Download & Install (Windows 10/11 64-bit)

Download from **[Releases](https://github.com/bayukrisnaaa/multi-droid/releases)**:
- **`multi-droid-windows-x86_64.zip`** — complete ready-to-run package (recommended: contains `multi-droid-v0.11.5.exe`, `image/`, `MultiDroid-Manager.cmd`, `LICENSE.txt`, `NOTICE.txt`).
- **`multi-droid-v0.11.5.exe`** — standalone executable (for updating an existing extracted folder).

1. Extract `multi-droid-windows-x86_64.zip` into a folder.
2. Run **`multi-droid-v0.11.5.exe`** for Instance #1, or double-click **`MultiDroid-Manager.cmd`** to launch 1–10+ instances at once.
3. Drag any `.apk`, `.xapk`, `.apks`, `.apkm`, or APK `.zip` (arm64-v8a native libs) into any window to install.

## Running 2–10+ Instances Simultaneously

```bat
:: Option A: one install, multiple isolated slots
multi-droid-v0.11.5.exe --instance 1      :: storage\       ADB 5555 (emulator-5554)
multi-droid-v0.11.5.exe --instance 2      :: instances\2\   ADB 5557 (emulator-5556)
multi-droid-v0.11.5.exe --instance 10     :: instances\10\  ADB 5573 (emulator-5572)
multi-droid-v0.11.5.exe --new             :: picks first free slot (1..64)
multi-droid-v0.11.5.exe --list            :: shows status and ADB ports

:: Option B: copy the extracted folder as MultiDroid-1 .. MultiDroid-10
:: Run multi-droid-v0.11.5.exe in each — storage, mutex, window class, serial, and ADB port auto-isolate.
```

## Multi-Instance Architecture

| Area | Implementation |
|---|---|
| Instance lock (Windows) | Per-storage `Global\MultiDroid_<key16>` mutex + `<data>\.multidroid.lock` (`LockFileEx`) |
| Instance lock (Linux) | Per-storage `<data>/.multidroid.lock` (`flock` + `fcntl`) |
| Window class (Windows) | Per-instance `MultiDroid_<key16>` (drag-and-drop and OAuth links stay inside the right instance) |
| ADB ports | Auto-assigned odd emulator ports `5555, 5557, ..., 5585` (up to `5655`) |
| Device identity | Unique `ro.serialno = MD-<id>` + per-storage random `/data/system/seed` for `android_id` |
| Read-only fallback | `%LOCALAPPDATA%\MultiDroid\instances\<id>` or `\by-<hash8>` |
| Telemetry | Disabled by default (no external endpoint configured) |
| Launcher | `MultiDroid-Manager.cmd` + `--instance`, `--new`, `--list` |

## Building the Windows Package

GitHub Actions (`.github/workflows/build-windows.yml`) builds `multi-droid-windows-x86_64.zip` + `multi-droid-v0.11.5.exe`, runs a 10-instance smoke check on `windows-latest`, and publishes them to **GitHub Releases**.

Manual build on Linux x86-64:

```bash
rustup target add x86_64-pc-windows-gnu
python3 -m venv /tmp/zig && /tmp/zig/bin/pip install --require-hashes -r tools/dev/zig.txt
export PATH="/tmp/zig/bin:$PATH"
bash tools/dev/setup.sh -y
bash tools/dev/java.sh
bash tools/dist-win.sh image out/multi-droid-windows-x86_64.zip
```

## License

Distributed under the **PolyForm Noncommercial License 1.0.0** — original `LICENSE` and `NOTICE` files (including required upstream and third-party open-source attribution notices) are preserved verbatim in this repository and in every release package.
