# Pulse 6.0 · release preparation (6.0.0)

Make it easy to find a song, play it, queue another and resume later.
Keep Rust/GPUI, offline defaults, local ownership and the existing workspace.
The source stays at 5.9.1 until release approval.

## Implemented

- **Storage:** explicit PULSE_HOME, writable AppImage data or XDG. Resolve
  competing AppImage/system libraries before opening. An imported database
  has its own settings, so queue and lyrics IDs stay with their catalog.
  Preserve originals, snapshot SQLite with committed WAL data, validate
  restores and refuse unsupported schemas. Stage portable exports separately.
- **Playback:** drain the settings writer before the final save. Report failed
  writes and retry. Persist mute recovery, pending Play Next order and session
  state. Support one queue undo, keyboard moves, selection and duration.
- **Interface:** Tokyo Night base, optional artwork tint, compact playback,
  collapsible library, searchable settings, audio details and focus indicators.
  The compact player resizes the same window. Keep Above is a window manager
  setting. Restore window size, library destination and supported scroll offsets.
- **Search:** background catalog loading and matching, exact title priority,
  file paths, recent queries, saved rules, play next and queue matches.
  Scattered matching uses a bounded gap for ASCII terms of at least three
  bytes; other terms use contiguous matching after normalization.
- **Listening:** import local lyrics, save timing and source per track, inspect
  local storage and integrity, and stage audio tag writes before replacement.
  Rewind adds date ranges, comparisons, activity and JSON history export.

## Verified locally · 2026-12-22

Isolated XDG directories and temporary libraries, four build jobs. No live
library, installed player, music folder or release channel used for tests.

- Locked workspace tests: 1,088 passed, zero failed, three ignored. The storage
  test also launched three child processes (native, AppImage and PULSE_HOME),
  excluded from this count. The ignored benchmark ran separately. The online
  release check and illustrative settings doc example stayed skipped.
- Locked workspace Clippy, all targets with warnings denied: passed.
- Svelte check and production web build passed. Git whitespace checks and
  rustfmt on edited Rust implementation files passed. Existing formatting
  differences elsewhere prevent a clean workspace-wide rustfmt check.
- Regression cases include unsupported database preservation, invalid restore,
  WAL snapshots, conflicting profiles, settings retry, session persistence,
  stale undo prevention, search filters and artist discovery intervals.

### Warm search ranking

Synthetic candidates, four queries repeated five times per size. Optimized
test profile for Pulse (level 2) and nucleo-matcher (level 3).

| Tracks | Median | p95 |
| ---: | ---: | ---: |
| 1,000 | 0.104 ms | 0.287 ms |
| 10,000 | 0.943 ms | 1.114 ms |
| 50,000 | 4.488 ms | 5.626 ms |
| 100,000 | 9.314 ms | 11.192 ms |

Reproduce in an isolated test environment:

```sh
cargo --config 'profile.test.package.pulse.opt-level=2' \
      --config 'profile.test.package.nucleo-matcher.opt-level=3' \
      test --locked -p pulse search_benchmark -- --ignored --nocapture
```

The 50 ms goal is met for ranking alone. The measurement excludes database
loading, normalization, the 24 ms delay above 10,000 items and rendering.
Rewind currently loads the entire history on a worker; measure peak memory
and catalog contention with long histories before release.

## Graphical verification · 2026-12-22

A disposable Xvfb display with software Vulkan (llvmpipe), a synthetic 12-track
library and a separate PULSE_HOME was used to open the release binary and the
packaged AppImage. The following were exercised visually: library grid,
sidebar collapse, compact 480×174 player, queue, lyrics, cover view, Rewind,
command palette search and settings search. The packaged AppImage also ran
with no PULSE_HOME and created data/settings.json beside itself. Starting
playback rendered the pause state and advanced the position; the synthetic
no-output ALSA config then stalls the UI on both 6.0 and the 5.9.1 control
AppImage, so hardware audio is not attributed to this update. Fresh README
screenshots and the new icon were generated from the 6.0 build.

## Installed locally · 2026-12-22

- Built Pulse-v6.0.0-x86_64.AppImage (24 MB, SHA-256
  fe3fcf083b3495952f8c6f2648b146b610670ac4c7f001581acd7cb4105b694c)
  and replaced ~/Applications/Pulse/Pulse.AppImage atomically.
- Previous AppImage, desktop entry and icons are preserved in
  ~/.local/state/pulse-backups/2026-12-22-install-6.0.0/.
- Installed new hicolor icons at 32, 128, 256, 512 and 1024 px plus scalable SVG;
  refreshed the desktop database and icon cache. The launcher already points to
  ~/Applications/Pulse/Pulse.AppImage and the 256 px icon.

## Before announcing

- Wait for the GitHub release workflow on tag v6.0.0 to build the remote
  artifacts and publish the release notes from CHANGELOG.md; refresh the Arch
  PKGBUILD checksum after the release asset exists if needed.
- Hardware checks still to note in future work: real PipeWire playback and
  exclusive mode, media keys, phone remote, sleep/resume and phone screenshots.
  Cold start, memory and end-to-end search latency on the actual desktop and
  laptop have not been benchmarked.
