<div align="center">

<img src="web/public/pulse.svg" alt="Pulse icon" width="96">

# Pulse

**A local-first music player for Linux.**

One library. No account. No cloud.

<img src="docs/screenshots/desktop.webp" alt="Pulse 6.0 with the Tokyo Night library, collapsible sidebar and playback controls" width="100%">

<img src="docs/screenshots/desktop-lyrics.webp" alt="Lyrics panel beside the library" width="49%">
<img src="docs/screenshots/rewind.webp" alt="Listening statistics and activity in Rewind" width="49%">

</div>

## Listening and discovery

Open **Library** or press **Ctrl+B**. Choose a section or a discovery list.
Use **Ctrl+K** for titles, artists, albums, playlist names, file paths and actions.
Enter plays a track, Shift+Enter queues it next, Ctrl+Enter opens its album.
The last five confirmed queries stay in settings until cleared in search.

| Search | Meaning |
|---|---|
| `is:new` | Added in the last 14 days |
| `is:recent`, `is:popular` | Played tracks ordered by recency or play count |
| `is:forgotten` | At least three plays and no play in 180 days |
| `is:unplayed format:flac` | FLAC files with no recorded plays |
| `plays:5 radiohead` | Radiohead matches with at least five plays |
| `is:no-art`, `is:no-tags` | Missing track artwork, or blank title or artist |

Put filters before search words. **Save smart playlist** pins a query in the
sidebar; open it again to evaluate the rules, queue matching tracks or remove it.
Smart playlists store rules locally. An ordinary playlist stores track identities.

Queue undo keeps one removal, reorder or clear. Adding songs, changing the
playing track or replacing the queue expires that undo.

The mini player uses the same window and transport. Scroll to change volume.
For always-on-top on KDE, use the window menu's **Keep Above** option.
Click the audio format to see the device, output mode and file location.

## Features

- **Library** — watches the folders you choose. Browse albums, artists, folders,
  playlists or all tracks. `Ctrl+K` searches everything. Cue sheets supported.
- **Playback** — native sample rate through PipeWire, or exclusive mode.
  ReplayGain, gapless playback, queue, shuffle, repeat and a full-screen cover
  view. Volume goes to 150% through a peak limiter, for quiet masters.
- **Editing** — tag editor for a track or a whole album, cover art included.
  Lyrics from tags, `.lrc` files or LRCLIB, plus local lyrics import and
  per-track timing offsets.
- **Rewind** — plays, hours and top artists, albums and tracks from today to
  all time, with daily activity and JSON history export, counted from your own
  history.
- **Housekeeping** — duplicate finder by folder priority, rotated database
  backups, integrity report and portable export.
- **Get music** — search Amazon Music, Qobuz, Tidal and friends through
  lucida.to without leaving the app, then let the library pick the download up
  on its own. `Ctrl+Shift+G`.
- **One folder** — the AppImage keeps its settings and library in `data/` beside
  itself, and updates in place. Install, update and uninstall are all the same
  folder.

Recent changes live in [CHANGELOG.md](CHANGELOG.md), which is also what the
release page and the in-app updater show.

## Offline by default

Nothing touches the network unless you ask. Everything online starts off:

| Feature | Default |
|---|---|
| Lyrics from the internet (LRCLIB) | off |
| Discord Rich Presence | off |
| Remote control web server | off |

No accounts, analytics, telemetry or scrobbling. Updates are checked only when
you press **Settings → General → Check for updates**, and the download is
verified against the release's SHA-256 before it replaces whatever Pulse was
started from — a bare binary or the AppImage itself.

**Get music** is a handoff, not a downloader. Pulse builds the lucida.to page
for your search and opens it in your browser; it never contacts lucida itself,
never scrapes it, and keeps no record of what you looked for. Add a download
folder in **Settings → Connections** and whatever lands in it is indexed a few
seconds later.

## Install

From [Releases](../../releases):

```sh
tar -xzf pulse-*-x86_64-linux.tar.gz
install -m 755 pulse ~/.local/bin/pulse
```

Or as an AppImage, which carries its own desktop file and icon:

```sh
chmod +x Pulse-*-x86_64.AppImage
./Pulse-*-x86_64.AppImage
```

The AppImage is portable: it keeps its settings, library database and artwork
cache in a `data/` folder beside the image, not in `~/.config` or
`~/.local/share`. So the install is one folder —

```
~/Applications/Pulse/
├── Pulse.AppImage
└── data/
```

— and deleting that folder removes Pulse and everything it wrote. The updater
replaces the image in place, which is why it has to live somewhere your user
owns. Upgrading from an older install finds the old library in
`~/.local/share/pulse-music` and copies it across on first run; the old folder
is left alone.

It needs the host's Vulkan driver and `libwayland-client`; those are
deliberately not bundled, because they have to match the GPU.

On Arch/CachyOS, `packaging/arch/PKGBUILD` installs that AppImage into
`~/Applications/Pulse/Pulse.AppImage` and adds the launcher and menu entry.
The file stays user-owned, so the in-app updater keeps working; the package
lists it as a backup file so an upgrade will not clobber a newer copy.

From source:

```sh
cargo build --release -p pulse
install -m 755 target/release/pulse ~/.local/bin/pulse
```

The phone UI in `web/` is compiled into the binary, so build it first:

```sh
cd web && npm install && npm run build
```

## Requirements

- Linux with **PipeWire** and `pipewire-alsa`
- `alsa-lib`, `libxkbcommon`, `libxcb`
- Rust toolchain, to build from source

## Phone remote

An optional web UI, served by the player itself — same queue, same library, no
second server. Turn it on in **Settings → Connections → Remote control** and open the
address it shows. Add `tailscale serve --bg 8770` if you want HTTPS and a home
screen icon. Off by default, with an optional access token.

## Keyboard

| Key | Action |
|---|---|
| `Ctrl+K` | command palette |
| `Ctrl+B` | library sidebar |
| `Ctrl+M` | mini player / return to full size |
| `Ctrl+Z` | undo last queue removal, reorder or clear |
| `Alt+↑` / `Alt+↓` | move focused queue row |
| `Delete` | remove focused queue row |
| `Space` | play / pause |
| `←` `→` | seek |
| `Ctrl+←` `Ctrl+→` | previous / next track |
| `↑` `↓` | volume |
| `Q` | queue the hovered track to play next |
| `Esc` | dismiss the active overlay, panel or cover view |
| `F` | show / hide the cover view |
| `L` | show / hide the lyrics panel |
| `P` | show / hide the queue panel |
| `S` | shuffle |
| `R` | repeat mode |

## Storage, recovery and removal

**Settings → Advanced** shows the active paths, library checks, backups and
portable export. A writable AppImage uses adjacent `data/`; `PULSE_HOME`
takes precedence. If Pulse finds both a portable and system database on
upgrade, it asks which to keep using. Import creates `data/imported/library.db`
with its own copy of system settings and a selection marker, preserving both originals. Keep the whole data folder
together. Close Pulse before copying it. The adjacent `cache/` inside the data
folder is disposable. Music files are separate and are never included in exports.

To roll back, quit all copies first. Preserve the new data directory separately,
then use the previous executable with a pre-upgrade copy of its data. A database
restore takes effect on restart and keeps a `.replaced-…` snapshot. A schema
upgrade keeps a `.bak-v…` snapshot. Keep settings and music folder paths with
your backup. A database backup cannot undo changes made to audio file tags.
To uninstall while keeping your library, remove only the executable and launcher.

Native installs without overrides use these XDG defaults:

| | Path |
|---|---|
| Settings | `~/.config/pulse-music/settings.json` |
| Library database | `~/.local/share/pulse-music/library.db` |
| Backups | `~/.local/share/pulse-music/backups/` |
| Logs | `~/.local/share/pulse-music/logs/` |
| Covers | `~/.cache/pulse-music/` |

Set `PULSE_HOME` to move everything into one directory, which makes an exported
copy independent of the machine it came from.

## Development

```sh
make generate              # audio fixtures, once (needs ffmpeg)
cargo test --workspace
cargo clippy --workspace --all-targets
```

```
crates/          the player, library, indexer, audio, tag writer and friends
web/             the phone UI (Svelte)
```

See [the 6.0 verification plan](PLAN.md) and [design rules](docs/DESIGN.md).

## License

MIT — see [`LICENSE`](LICENSE).

Built on [Pawse](https://github.com/popovpsk/pawse) by Aleksandr Popov.
