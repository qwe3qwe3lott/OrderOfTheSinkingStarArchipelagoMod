# Order of the Sinking Star — Archipelago Native Mod

Native Rust proxy DLL (`winmm.dll`) for **Order of the Sinking Star**, designed to work alongside the Archipelago Python client (`worlds/sinking_star/client.py`).

## How It Works
- `sinking_star.exe` imports a single symbol from `WINMM.dll` (`timeBeginPeriod`).
- This proxy DLL resolves the real system `winmm.dll` dynamically via `GetSystemDirectoryW` and forwards `timeBeginPeriod` transparently.
- On startup (in a background thread outside the OS loader lock), the mod locates `load_level` dynamically in memory by scanning the executable's PE sections for the `"Loading level '"` string reference and resolving its function entry point via `RtlLookupFunctionEntry`.
- A `MinHook` detour on `load_level` hot-reloads `ap_state.json` from the active campaign's save folder and:
  - redirects puzzle loads according to `portal_to_level` (`puzzle_shuffle`);
  - optionally blocks entry into locked puzzles when `enforce_locks` is enabled and the puzzle is not yet in `unlocked_puzzles`;
  - writes rotating session logs to `archipelago/{1..20}.log` in the game directory (overwriting the oldest file once all 20 slots are used).

## Platform & Architecture Notes
- **Target Architecture:** The mod must match the architecture of `sinking_star.exe` (`x86_64` on PC).
  - On **x86_64 Windows**, **ARM64 Windows** (running the x64 game binary under emulation), and **Linux / Steam Deck via Proton/Wine**, build the DLL for the `x86_64-pc-windows-msvc` target.
  - Non-`x86_64` targets are guarded at compile time (`#[cfg(target_arch = "x86_64")]`) so the crate does not silently emit invalid x86-64 instruction scanning on other architectures.
- **Proton / Wine:** To ensure Wine loads the local `winmm.dll` proxy instead of its built-in library, set the Steam launch options to:
  ```text
  WINEDLLOVERRIDES="winmm=n,b" %command%
  ```

## Building
```bash
cargo build --release --target x86_64-pc-windows-msvc
```

## Installation
1. Copy the compiled `winmm.dll` from `target/x86_64-pc-windows-msvc/release/winmm.dll` (or `target/release/winmm.dll`) into your **Order of the Sinking Star** game directory next to `sinking_star.exe`.
2. Start a fresh campaign in the game and connect the Archipelago client.
3. Check `archipelago/1.log` (up to `20.log`) in the game directory to verify that the `load_level` hook initialized cleanly.

To disable the mod, simply remove or rename `winmm.dll` in the game directory.
