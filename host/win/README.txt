MULTIDROID FOR WINDOWS (Multi-Instance Edition)
(Bahasa Indonesia: lihat bagian kedua.)

Requires 64-bit Windows 10 (1803) or newer.
Based on Tinydroid (PolyForm Noncommercial License 1.0.0 — see LICENSE.txt & NOTICE.txt).

Getting started
1. Unpack the whole ZIP into one folder. Do not run it from inside the ZIP.
2. Start multi-droid.exe for Instance #1, or MultiDroid-Manager.cmd to launch
   multiple isolated instances (e.g. 1 to 10 or more).
3. Drag an app into any window: .apk, .xapk, .apks, .apkm, or a .zip with APKs.
   Native libraries must be arm64-v8a.

Running 2, 10, or more instances simultaneously
- Option A (One install, multiple slots):
    multi-droid.exe --instance 1   (storage\, ADB 5555)
    multi-droid.exe --instance 2   (instances\2\, ADB 5557)
    ...
    multi-droid.exe --instance 10  (instances\10\, ADB 5573)
  Or launch the next free slot automatically:
    multi-droid.exe --new
  Or double-click MultiDroid-Manager.cmd to open 1..10+ instances in one step.
- Option B (Separate folders):
  Copy this folder as MultiDroid-1, MultiDroid-2, ..., MultiDroid-10 and run
  multi-droid.exe in each folder. Each folder uses its own storage, mutex,
  window class, serial number, android_id seed, and auto-assigned ADB port.

List running/stopped instances:
  multi-droid.exe --list

ADB Ports (auto-assigned odd emulator ports, 5555..5655):
  Instance #1  -> localhost:5555 (emulator-5554)
  Instance #2  -> localhost:5557 (emulator-5556)
  Instance #10 -> localhost:5573 (emulator-5572)
  Override explicitly with --adb PORT or disable with --no-adb.

Files
- Instance #1 uses "storage\" next to the program.
- Instance #2..N use "instances\<id>\" next to the program.
- If the folder is read-only, data goes to %LOCALAPPDATA%\MultiDroid\.
- Logs: <instance-folder>\multidroid.log

Controls
  Mouse, wheel         finger, scrolling
  Right button, Esc    Back
  F11                  full screen
  Ctrl+R               turn the device
  F10                  show the frame rate
  Ctrl+V               paste

RAM limit: none by default (memory packing and budget trimming are disabled, and
full host RAM is reported to apps). Use --budget MB to enforce a limit if needed.

All options: multi-droid.exe --help
Licences: LICENSE.txt, NOTICE.txt and image\NOTICE.txt
Android is a trademark of Google LLC. MultiDroid is an independent project.


------------------------------------------------------------------------------

MULTIDROID UNTUK WINDOWS (Edisi Multi-Instance)

Memerlukan Windows 10 (1803) atau yang lebih baru, 64-bit.
Berdasarkan Tinydroid (PolyForm Noncommercial License 1.0.0 — lihat LICENSE.txt & NOTICE.txt).

Memulai
1. Ekstrak seluruh isi ZIP ke satu folder. Jangan dijalankan dari dalam ZIP.
2. Jalankan multi-droid.exe untuk Instance #1, atau buka MultiDroid-Manager.cmd
   untuk menjalankan banyak instance sekaligus (misalnya 1 sampai 10 atau lebih).
3. Seret aplikasi (.apk, .xapk, .apks, .apkm, atau .zip berisi APK arm64-v8a)
   ke jendela mana saja.

Menjalankan 2, 10, atau lebih instance bersamaan
- Cara A (Satu folder instalasi):
    multi-droid.exe --instance 1   (storage\, ADB 5555)
    multi-droid.exe --instance 2   (instances\2\, ADB 5557)
    ...
    multi-droid.exe --instance 10  (instances\10\, ADB 5573)
  Atau buka slot kosong berikutnya secara otomatis:
    multi-droid.exe --new
  Atau klik dua kali MultiDroid-Manager.cmd untuk membuka 1..10+ sekaligus.
- Cara B (Salin folder):
  Salin folder ini menjadi MultiDroid-1, MultiDroid-2, ..., MultiDroid-10 lalu
  jalankan multi-droid.exe di masing-masing folder. Setiap folder otomatis
  terpisah (storage, mutex, window class, serial, android_id, dan port ADB).

Melihat daftar instance:
  multi-droid.exe --list

Port ADB otomatis:
  Instance #1  -> localhost:5555
  Instance #2  -> localhost:5557
  Instance #10 -> localhost:5573
  Pakai --adb PORT untuk port tertentu atau --no-adb untuk mematikan.

Berkas & Log
- Instance #1 ada di folder "storage\".
- Instance #2..N ada di folder "instances\<id>\".
- Jika folder tidak bisa ditulisi, data pindah ke %LOCALAPPDATA%\MultiDroid\.
- Log: <folder-instance>\multidroid.log

Kendali
  Tetikus, roda        jari, menggulir
  Tombol kanan, Esc    Kembali
  F11                  layar penuh
  Ctrl+R               memutar perangkat
  F10                  menampilkan laju gambar (FPS)
  Ctrl+V               menempel

Batas RAM: tidak ada secara bawaan (pengepakan memori & pemangkasan budget
dimatikan, dan RAM penuh komputer dilaporkan ke aplikasi). Gunakan --budget MB
jika ingin membatasi sendiri.

Semua opsi: multi-droid.exe --help
Lisensi: LICENSE.txt, NOTICE.txt, dan image\NOTICE.txt
Android adalah merek dagang Google LLC. MultiDroid adalah proyek independen.
