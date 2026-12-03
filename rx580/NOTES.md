# victory-rx580: technical notes (simo-rx580 runtime)

This branch is **Simo's (@Nharzallah) fork of VIctory** (SimLauncher source, as received 2026-11-28) with RX 580 changes on top. The main work is Simo's. VIctory itself is by Marvisak and contributors. License: GPL-3.0-or-later.

**Not stable yet.** Tested on one PC only (RX 580 8 GB, i5-9600K, 32 GB RAM, Windows 10):

- The GPU can hang (Windows driver reset), seen 5 to 39 minutes in. In the last sessions it came some 25 seconds after the effect shown when someone dies was drawn; with that effect left out (`killfx` below, the default) two sessions with kills had no hang. Two sessions are no proof. One run froze the whole PC and needed a reboot: save your work.
- Textures can be missing or blurry, and there are stutters when new areas load.
- About 20 to 23 GB of RAM in use, 8 GB card: 6 to 6.6 GB of it.
- 10 to 13 fps at 1080p output in daylight with the tested set (2/3 render scale), clouds on.

No game files are included and none will be. You need your own copy.

## Stretched meshes near NPCs

Fixed here by settings, no code change (2026-11-29):

| Settings | Meshes near NPCs | Card busy | Frame time |
|---|---|---|---|
| `VICTORY_RELAY=2 VICTORY_CARD_STEPS=2` | stretched | 96% | 156 ms (720p) |
| `VICTORY_RELAY=1` | clean | 62 to 65% | 206 ms (720p) |
| `VICTORY_RELAY=2 VICTORY_CARD_STEPS=0` | clean | 64% | 226 ms (720p) |
| `VICTORY_RELAY=2 VICTORY_CARD_STEPS=0 VICTORY_FILL_TITLE=1` | clean | 86% | 202 ms (1080p) |
| **`VICTORY_RELAY=2 VICTORY_CARD_STEPS=2 VICTORY_FILL_TITLE=1`** | clean so far | 95% | 175 ms (1080p) |

Medians at 3,800 to 4,400 draws, one RX 580, one session each, scenes not identical, some sessions were being recorded: take the numbers as rough. The cause is the constant fills done on the card (`VICTORY_CARD_STEPS`): about 3,300 of them a frame, with `VICTORY_FILL_TITLE=1` only 0 to 220 are left. "Clean so far" is one session of 9 minutes.

## What changed on 29 November 2026

| Problem | Change | Measured (one RX 580) |
|---|---|---|
| Models and objects appear and vanish | `VICTORY_MESH_SLOT_MB=32`: an emulated mesh draw's groups past its output slot (8 MB) were dropped without a word. The slot holds 202 to 780 groups of the sizes the title uses, it asked for up to 1,248 | gone for the user in one session after it; Wyrchik pointed at the output capacity on an RX 580 |
| Stalls of 2 to 17 seconds, the whole PC starved | `VICTORY_TITLE_HIGHEST=-1`: the title's six or seven "highest" job threads polled all six cores, the threads that submit the frame waited (priority inversion) | frozen log lines (over 600 ms) 22 of 32 before, 0 of 300 and 0 of 319 after |
| Ray tracing work that shows nothing on a card without it | skip lists, live through `VICTORY_SKIP_FILE` | about 15 to 20 ms for the screen probes, 10 ms for the rest, a scene at a time |

The skip groups (`rx580/skip`) hold shader hashes only. Where they came from: the lists of `Dathinel/victory-4gb` (`bvh_skinning`, light probes) and trustno1-coder's, by way of `vix0e0e/VIctory-LITE`, and groups by shader name of ours. A pass can also run every 2nd or 4th frame (`%2` and `%4` lines).

`TemporalResolve` of the screen probes must run: our ambient light hangs on it, without it everything is black in daylight.

## Mod menu

`rx580/modmenu` (.NET 8 SDK: `dotnet build rx580/modmenu -c Release`). `run_rx580.ps1` starts it. Numpad 0 (or top-row 0, F8, Insert) shows and hides it, 8/2 move, 4/6 change, 5 select, 7/9 change the page; without a number pad the arrows, Enter and Tab / Page Up / Page Down do the same (only while the menu is open). English and Turkish (Tools page). It changes passes (off, every 2nd or 4th frame), object and vehicle detail, ambient light, the largest texture size, sound and frame generation while the game runs, and saves your set. Groups on the Risky page leave ghosts or black areas when off: a pass that makes something is off while another that shows it still runs.

## Running it

`rx580/run_rx580.ps1` has all the settings used in the last test (PowerShell, not as administrator). Build first, put `D3D12Core.dll` in a `D3D12` folder next to `victory.exe`, then:

```powershell
.\rx580\run_rx580.ps1 -GameDir D:\path\to\game
```

That is the configuration behind the last row above (5 to 9 fps at 1080p output, 2/3 render scale). It turns sun shadows, sound decoding and many quality settings off; see the switches at the top of the file. The quality patches follow ToLIManl/VIctory-Hydra's engine.rs.

`-NoWatchdog` disables the launcher's memory watchdog only. The game may exhaust RAM and commit, freeze Windows or be terminated by the system; save your work. This does not change Windows' GPU timeout or the game's own watchdogs.

For a pipeline-creation investigation, `-D3D12Debug` enables the D3D12 debug layer in a diagnostics build. Launchers that clear environment variables can instead create an empty file at `%LOCALAPPDATA%\victory-rx580\enable-d3d12-debug` before the runtime starts; remove it after the diagnostic run. The file enables the layer for every diagnostics build using this mechanism while it exists, even if the environment switch is `0`; it does nothing in a non-diagnostics build. Install Windows' optional Graphics Tools first; the runtime logs whether the layer was enabled or unavailable. Its messages can identify validation errors, but can interleave when pipelines are created concurrently. It slows the run and can produce a large log, so do not use it for FPS comparisons. This switch does not enable GPU-based validation.

### Optional 4 GB-oriented settings

`-Vram4GB` opts into settings based on the supplied launcher reference: 8 MiB pool blocks, two spare blocks, one staging block, 2048 MiB L0 overflow limit, 256 MiB target headroom and buffer setting, texture maximum 512 pixels, and render scale 0.5. This is not a hard VRAM cap and may reduce image quality or increase streaming; its performance and stability are not validated. It is explicit, not automatic detection: choose the profile for the adapter actually used. Without it the launcher retains its previous 8 GB-oriented settings. `-Output 1280x720` controls output separately; at render scale 0.5 the internal rendering can be smaller.

## Offline shader and pipeline preparation

`victory shaders <game-path>` scans readable files, translates the shader containers it finds and stores them in the configured shader cache. It reports skipped files and failed packed records; it cannot find every possible runtime shader, and it does not create the game's graphics pipelines. Shader workers default to at most four; `--jobs` can adjust that. `--list <path>` writes game-derived failure details and must stay outside the repository.

With this PowerShell launcher, `-Mode Shaders` and `-Mode WarmUsed` use its same environment settings without starting the game, menu or watchdog. Run them separately before the normal launch; `-PrepareJobs` defaults to 2 and applies only to preparation. For example, add `-Mode Shaders` or `-Mode WarmUsed` to the same `-GameDir`, `-Exe`, `-Output`, `-Vram4GB` and other settings used for the run. WarmUsed needs recorded pipelines from a previous game run and can take substantial time. These modes do not configure OldWolf, whose settings and cache must be checked independently.

The offline command and the game must use the same cache directory, adapter and translation settings. Compare the printed `shader cache base fingerprint` with the line in the game log: a mismatch means those translations will not share the same base key. A match is necessary but not sufficient: shader bytes and per-shader settings also matter. Launchers can override or clear environment settings; OldWolf's cache and profile are not automatically inherited by an independent command.

`victory warm --used` prepares pipelines previously recorded by a game run with `VICTORY_PIPELINE_BOOK=1`. Its progress is specific to the adapter, driver, translator and relevant pipeline settings; refused pipelines are not recorded as ready. The driver's cache can still evict entries, and pipelines not recorded cannot be prepared this way. The stored title shaders and pipeline book are game-derived and stay in the user's cache, not the repository. The separate `warm-bad.txt` crash/hang exclusion list is shared across configurations and is not cleared by a changed fingerprint or `--again`; such entries can remain skipped until investigated. Preparing pipelines can be slow and use substantial memory; the launcher's memory watchdog is not active during preparation. Its child processes isolate driver compiler failures but cannot guarantee stability. A shader or pipeline being cached does not prove its visual output correct, eliminate streaming stalls, or guarantee any FPS target.

The wave32 host also attempts a narrowly checked conversion for software-emulated wave64 mesh shaders that only use all-ones `v_mbcnt` lane-index operations, with no shared LDS, cross-lane access or wave-wide control flow. It remaps mesh exports with the same lane indices. More complex mesh shaders still retain their old requirement. The cache key changes only when the host is wave32 and mesh emulation is active; D3D12 validation, output correctness and the effect on the actual title remain unverified.

Texture readback now skips layouts which `tile()` cannot address, avoiding a GPU copy that was previously discarded; it logs the texture kind and layout. This is not a fix for those missing writes: implement the identified layout only after it is known and tested.

The Quadro P2000 wave64 refusals still need validation: after proven jump threading, the translator now retries exact wave32 forms on 32-lane hosts, and keeps an original wave64 result if the retry cannot improve it. Some shaders can still require 64 lanes. The cross-wave branch/barrier form remains opt-in even for the lane-mask fallback; do not enable it without validation. This policy change uses a new shader-cache key on 32-lane hosts, without invalidating other hosts' cache sets.

## Logs for performance tests

`victory` writes its normal diagnostic log to standard error; `run_rx580.ps1` does not create a log file by default. To capture both PowerShell output and the game's log outside the repository (Windows PowerShell, from the repository root):

```powershell
$logDir = Join-Path $env:LOCALAPPDATA 'victory-rx580\logs'
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
$log = Join-Path $logDir 'optimisation-01.log'
.\rx580\run_rx580.ps1 -GameDir 'F:\GTA6 Port\GTA6' -Output 1280x720 -Vram4GB -Exe '.\target\diag\victory.exe' *> $log
```

Replace the game path as needed. This command overwrites the named log; choose a different name for each test. It requires a diagnostic build (`cargo build --profile diag -p victory --features diagnostics`) and `D3D12\D3D12Core.dll` next to that executable. The output is redirected to the file, not the console. In a second PowerShell window, use `Get-Content "$env:LOCALAPPDATA\victory-rx580\logs\optimisation-01.log" -Wait` to follow it, or open it after the game ends. Redirecting and watching logs can affect performance: use the same capture setup in both comparison runs. Logs can contain paths and game-derived data; keep them outside the repository and review before sharing.

## What is on top of Simo's source

| Change | Switch |
|---|---|
| Emulated mesh draws go through the batched indirect clamp | `VICTORY_MESH_CLAMP_BATCH=0` to turn off |
| Skip intro movies, audio decoding off | `VICTORY_SKIP_MOVIES=1`, `VICTORY_AUDIO=off` |
| Barrier and flag fixes meant against GPU hangs (hangs still happen) | `VICTORY_COPY_DEST_FIX`, `VICTORY_CARD_STEPS_SRV`, `VICTORY_MESH_BATCH_SYNC` |
| One-frame draw breakdown | `VICTORY_DRAW_MAP=<file>` |
| Leaving out draws and dispatches by shader, live | `VICTORY_SKIP_FILE=<file>`, `VICTORY_SKIP_PIPELINES=<hash,..>` |
| Ambient light level, texture size limit, sound and frame generation from that file | `@ambient=`, `@texmax=`, `@audio=`, `@fg=` lines |
| Cut a submission in front of a reader of a copy at its place (experiment) | `VICTORY_PLACED_CUT=1` |
| Frame generation on a second GPU (Intel iGPU), experiment, tears at low fps; `@fg=1` in the skip file turns the made frames off | `VICTORY_IGPU_FG`, `VICTORY_IGPU_FG_FLOW` |
| Agility SDK exports and in-memory byte patches (from LilBigJP/ztrx-ps5-save-import) | `VICTORY_PATCH` |

Some parts are ported from other VIctory forks; see the commit messages and code comments.

`SimLauncher.ps1.ref` is Simo's launcher script, kept as a reference. It is not a runnable package in this branch.

---

# SimLauncher Core (Source Code)

Rust workspace for `SimLauncherCore.exe`, licensed under **GNU GPL-3.0-or-later** (see [LICENSE](LICENSE)).

## Build Requirements

- Windows 10/11 (x86_64)
- Rust toolchain specified in [rust-toolchain.toml](rust-toolchain.toml) (`stable`, edition 2024)
- MSVC C++ build tools (`link.exe`)

## Build Release Binary

```powershell
cargo build --release
Copy-Item .\target\release\victory.exe ..\bin\SimLauncherCore.exe -Force
```

## Run Tests

```powershell
cargo test -p victory-loader --lib resolution
cargo test -p victory-gpu --lib igpu_fg::tests
cargo test -p victory-gpu --lib panel::tests
cargo test -p victory-hle --lib lifecycle
```
