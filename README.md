<div align="center">
  <img src="Hymn.png" width="140" alt="HymnBeam">
  <h1>HymnBeam</h1>
  <p>Church song-lyrics projector for macOS and Windows — dual-window operator/projector layout, KJV Bible integration, and a portable song library.</p>

  [![Latest Release](https://img.shields.io/github/v/release/wanmekwi/hymnbeam?label=download&color=4f6ef7)](https://github.com/wanmekwi/hymnbeam/releases/latest)
  [![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
  [![Platform: macOS | Windows](https://img.shields.io/badge/platform-macOS%2010.15%2B%20%7C%20Windows%2010%2B-lightgrey)]()

  **[hymnbeam.mekwi.net](https://hymnbeam.mekwi.net)**
</div>

---

## Install

### macOS — Homebrew (recommended)

```bash
brew tap wanmekwi/hymnbeam
brew trust --cask wanmekwi/hymnbeam/hymnbeam
brew install --cask hymnbeam
```

Recent versions of Homebrew refuse to install casks from third-party taps until
you explicitly trust them, hence the `brew trust` step. The Homebrew cask then
strips the Gatekeeper quarantine flag automatically — no extra steps needed.

### macOS — Direct download

1. Go to the [latest release](https://github.com/wanmekwi/hymnbeam/releases/latest) and download **HymnBeam\_x.x.x\_universal.dmg**.
2. Open the DMG and drag **HymnBeam** to `/Applications`.
3. Eject the DMG.
4. **First launch only** — macOS will block the app because it is not notarized. Choose one of:
   - Right-click **HymnBeam.app** → **Open** → confirm in the dialog, **or**
   - Run this once in Terminal to clear the quarantine flag:
     ```bash
     xattr -dr com.apple.quarantine "/Applications/HymnBeam.app"
     ```

The DMG is a **universal binary** — runs natively on Apple Silicon and Intel Macs.

### Windows

Windows installers ship with releases from **v0.1.5** onwards.

1. Go to the [latest release](https://github.com/wanmekwi/hymnbeam/releases/latest) and download **HymnBeam\_x.x.x\_x64-setup.exe**.
2. Run the installer. Because the app is not code-signed, Microsoft Defender SmartScreen will warn on first run — click **More info** → **Run anyway**.

---

## Screenshots

| Operator window | Projector output |
|---|---|
| ![Operator panel](docs/operator.png) | ![Projector view](docs/projector.png) |

---

## Features

- **Dual-window layout** — operator control panel on one screen, full-screen projector output on another.
- **Multi-monitor routing** — automatically sends the projector window to a secondary display.
- **KJV Bible integration** — browse books, chapters, and verses; project any passage with the same keyboard-first workflow as songs. Translator-added words shown in italics.
- **Reference lookup** — type any common abbreviation or variation (`Ecc 9:11`, `ec 9 11`, `ecclesiastes 9:11`) and HymnBeam resolves it to the right verse.
- **Order of service** — build a collection from songs, Bible passages, logo slides and, with a message library installed, prepared quotes (a place in a message, with its highlights, added from the reader) in one ordered list, then drive the whole service through it with a single keystroke.
- **Next-slide preview** — the operator always sees what the next advance will project, alongside what's on screen now.
- **Status bar** — a quiet line along the foot of the window names what is on the projector now, gives the app's version, and offers an update when one is found.
- **Logo / holding slide** — show the church logo (or a plain themed slide) for pre-service and transitions, separate from blanking.
- **Remote control** — the worship leader or preacher can drive the screen from a tablet or phone on the same network: next and back, blank and logo, the order of service, and finding a song, a passage or a sermon to project. Off until turned on in Settings (see [Remote control](#remote-control)).
- **Announcement banner** — flash a one-line alert (e.g. a nursery call) over whatever is projected, with optional auto-clear.
- **Full-text search** — search songs by title, author, or lyrics; search the entire KJV by keyword.
- **Song import / export** — JSON, CSV, and plain-text formats. Imports can add to the current library or replace it entirely (with confirmation).
- **Background images** — upload custom backgrounds per-song or as a global default.
- **Portable library** — single SQLite database in `~/Library/Application Support/HymnBeam/`.
- **Data protection** — automatic daily backups (plus before any library replace or restore) with one-click restore; deleted songs recoverable for 30 days with instant undo; duplicate-song finder. All under Settings → Library.
- **Keyboard-first** — every action reachable without a mouse (see shortcuts below).

---

## Remote control

For whoever is leading from the front. A tablet or phone shows what is on screen now and what comes next, and can:

- step on and back through whatever is on screen (a song's verses, a chapter's verses, a sermon's text);
- blank the screen or show the logo;
- go to any place in the song on screen, or any item of the order of service;
- find a song by its number, its title or a line of it, a passage by reference or by a word, or a sermon by title or phrase, and project it.

Next, Back, Blank and Logo act at one tap. Anything found in a list is first *chosen*, and goes on screen only when **Project** is tapped, so a finger resting on a list never changes what the room is looking at.

**To use it**

1. On the computer: **Settings → Remote**, and turn on *Remote control from a tablet or phone*. The first time, the computer may ask whether HymnBeam may accept incoming connections: allow it.
2. On the tablet: point the camera at the QR code, or open the address shown in a browser and type the six-digit PIN.
3. Add the page to the tablet's Home Screen if you like, and set the tablet not to lock itself during the service (a page served this way cannot keep the screen awake).

A green dot on the Settings button shows that the remote is on. It stays on across restarts until you turn it off.

**What it needs, and what it allows**

- The tablet and the computer must be on the **same network**, and that network must let its devices talk to each other. Many guest Wi-Fi networks do not; use the church's own network or the computer's hotspot. Some phone hotspots give the computer no address a tablet can reach (they are IPv6 only): Settings → Remote says so in place of the code, and shows the code once the computer is on another network.
- While it is on, HymnBeam listens on port 8790 (the next few are tried if that one is taken). While it is off, which is how it starts, nothing on the network can reach HymnBeam.
- A device must be paired with the PIN before it can read or do anything. Five wrong PINs lock pairing for a minute. Turning the remote off, or quitting HymnBeam, forgets every paired device and makes a new PIN.
- A paired device can read the library and put things on screen. It **cannot** add, edit or delete songs or collections, change settings, or reach backups, import or export: those routes are not served over the network at all.
- The connection is plain HTTP, as on any local web page: use it on a network you trust, not on public Wi-Fi.

The computer stays in charge. Everything the tablet asks for is carried out in the operator window, by the same code the keyboard uses, so the operator always sees what the tablet did and can override it.

---

## Song Database Conversion

The companion website **[vsb.bibeltroen.no](https://vsb.bibeltroen.no)** lets you convert song databases between different formats online. Use it to migrate an existing library into one of the formats HymnBeam can import (JSON, CSV, plain text), or to convert a HymnBeam export for use in another application.

---

## Keyboard Shortcuts

Press `?` in the operator window (or **View → Keyboard Shortcuts**) for this list
without leaving the app. On Windows, `⌘` below is `Ctrl`.

**During the service**

| Key | Action |
|-----|--------|
| `→` / `←` | Next / previous verse of the song or scripture on screen, or roll a message on screen three lines (hold to keep it rolling) |
| `↓` / `↑` | Roll a message on screen a line (hold to keep it rolling); otherwise move the highlight in the reader |
| `⇧↓` / `⇧↑` | Roll a message on screen a screen at a time (`⇧→` / `⇧←` do too) |
| Mouse wheel / trackpad | Roll a message on screen like a page: over the reader, the preview or the projector window. With `⌥` held over the reader, scroll the reader alone |
| `Enter` | Project the highlighted paragraph |
| `⌘F` | Find in the open message: `↓` / `↑` choose a result, `Enter` goes to it, and `Enter` again projects it |
| `1`–`9` | Jump to verse 1–9 of the song or scripture on screen |
| `0` | Jump to verse 10 |
| `PgDn` / `PgUp` | Next / previous item in the open collection |
| `.` / `,` | Same, without reaching for the page keys |
| Drag an item | In the open collection: move it to another place in the order. `Escape` puts it back |
| `Space` | Blank / unblank screen |
| `L` | Show / hide logo slide |
| Drag across words | In the reader, on the message on screen: highlight those words on the projector. Click a highlight to take it off |
| `Escape` | Close dialog, clear alert, take off a message's highlights, or clear display — in that order |

**Projector**

| Key | Action |
|-----|--------|
| `P` | Open / close projector |
| `F` | Open projector (never closes it, so a stray press can't kill the output) |
| `⌘⇧P` | Open / close projector |
| `⌘B` | Blank screen |
| `⌘L` | Show / hide logo slide |

**Alerts**

| Key | Action |
|-----|--------|
| `A` | Open the alert box |
| `⇧A` | Clear the alert on screen |

**Getting around**

| Key | Action |
|-----|--------|
| `/` | Search the song library |
| `⌃1` / `⌃2` / `⌃3` / `⌃4` | Library / Collections / Bible / message tab (shown once a message library is imported under Settings → Library) |
| `[` / `]` | Previous / next sidebar tab |
| `?` | Show the shortcut list |

**Library**

| Key | Action |
|-----|--------|
| `⌘N` | New song |
| `⌘E` | Edit selected song |
| `⌘⌫` | Delete selected song |
| `⌘I` | Import songs |
| `⌘⇧I` | Import from database |
| `⌘,` | Display settings |

Single-key shortcuts are ignored while you are typing in a search or text field.

---

## Song File Formats

### JSON

```json
{
  "title": "Song Title",
  "author": "Author Name",
  "verses": [
    { "label": "Verse 1", "text": "Lyrics here..." },
    { "label": "Chorus",  "text": "More lyrics..." }
  ]
}
```

### CSV

```csv
title,author,verse_label,verse_text
Song Title,Author,Verse 1,"Lyrics here..."
Song Title,Author,Chorus,"More lyrics..."
```

### Plain Text

```
Song Title
Author Name

[Verse 1]
Lyrics here...

[Chorus]
More lyrics...
```

---

## Development

**Requirements:** a Rust toolchain ([rustup.rs](https://rustup.rs)) and the Tauri CLI.

```bash
cargo install tauri-cli
cargo tauri dev
```

The backend is an `axum` router mounted on a Tauri custom protocol (`axum://localhost`, or `http://axum.localhost` on Windows) — there is no TCP port and no separate backend process. The one exception is the opt-in remote control (`src-tauri/src/remote.rs`): while it is turned on, a second, much smaller router is served on the local network.

### Tests

```bash
npm install          # once — installs jsdom, the only test dependency
npm test             # frontend: boots the real operator UI against a fake backend
cd src-tauri && cargo test   # backend
```

The frontend tests (`tests/`) load `frontend/index.html` and its scripts unmodified, press keys the way an operator does, and assert on what would have been sent to the projector. The remote control is tested in three parts: its server in `src-tauri/src/remote.rs`, the operator window's side in `tests/remote.test.js`, and the tablet's page in `tests/remote-page.test.js`. Both suites run on every push and pull request, and a release tag only builds installers once they pass.

Song library and uploaded backgrounds are stored in `~/Library/Application Support/HymnBeam/`.

### Follow (not in releases yet)

The slides can keep up with the singing: a listening engine hears which song is being sung and where in it. While nobody sings, it hears which Bible verse is announced or read aloud, and shows that (Settings → Follow can turn this part off). It is only in builds with the cargo feature `follow`, and even there nothing shows until its model file is in place.

```bash
cd src-tauri         # cargo must be run from here: .cargo/config.toml sets how whisper.cpp is built
cargo run --features follow
cargo test --features follow
```

This also needs CMake, a C++ compiler and libclang; on Linux, `libasound2-dev`. The model goes in a `models` folder beside the song library, as `follow-base.bin` (82 MB) and, for computers too slow for it, `follow-tiny.bin` (44 MB): the `base.en` and `tiny.en` of [FUTO's whisper-acft](https://github.com/futo-org/whisper-acft) (Apache-2.0), as `q8_0`. Ordinary Whisper models are not trained for the short stretches of sound used here.

`src-tauri/src/follow.rs` explains the parts. The deciding ones, `follow/sing.rs`, `follow/decide.rs` and `follow/verses.rs`, are ports of `research/follow`, with its settings under the same names; change the Python first, where it can be scored. `tests/follow-parity.py` and the ignored tests `parity_with_the_bench` and `verses_parity_with_the_bench` check that both decide the same (the second also without any recording, on text made from the KJV), and `a_recorded_service_reaches_the_operator_window` plays a recording through the whole of it. `frontend/js/follow.js` carries out the decisions and gives way to the operator.

**On macOS 10.15 and Intel Macs.** HymnBeam supports macOS 10.15, which takes three measures: whisper.cpp is built without BLAS, which would need macOS 13.3 (`src/follow/whisper.cmake`, instead of a patched `whisper-rs-sys`); CoreAudio is linked weakly, because `cpal` mentions functions of macOS 14.2 (`build.rs`); and AVX and F16C are asked for by name, or the Intel half of a build made on Apple Silicon would have neither (`.cargo/config.toml`). `tests/follow-macos-check.py` checks all three on a finished build, along with every other system function the app needs. It cannot replace running it on such a Mac, which nobody has done yet. The microphone's text in `src-tauri/Info.plist` should appear when Follow is first turned on, and probably again after each update, as the app is not signed with a Developer ID.

**AVX2.** On Intel and AMD, whisper.cpp is built for AVX and F16C, and the app says so and does without Follow where they are missing. Its matrix multiplication, where most of the time goes, is in the build a second time for AVX2 and FMA, and used where the processor has them (`src/follow/sgemm-avx2.cpp` and `whisper.cmake`). `tests/follow-macos-check.py --cpu` checks that nothing else needs them. After changing any of these files, run `cargo clean --release -p whisper-rs-sys`.

**How fast it is.** `python3 tests/follow-speed.py <folder>` fetches the models and a free recording, and times the app's own listener on the computer it is run on. Follow needs a pass well within a second; the app falls back to one thread and then to the small model where it is slower. `.github/workflows/follow.yml` does the same on GitHub's machines when asked, by hand or by a push with `[speed]` in its last commit message. Those are not old laptops: the slow computers it must also run on still have to be measured.

---

## Project Structure

```
hymnbeam/
├── src-tauri/            # Tauri (Rust) shell + embedded HTTP server
│   ├── src/main.rs       # Window management, IPC, native menus
│   ├── src/api.rs        # axum routes (songs, collections, settings, …)
│   ├── src/db.rs         # SQLite setup, FTS5 tables, migrations
│   ├── src/songs.rs      # Song CRUD
│   ├── src/collections.rs# Collections CRUD
│   ├── src/import.rs     # JSON / CSV / text parsers
│   ├── src/export.rs     # JSON / CSV / text exporters
│   ├── src/settings.rs   # Display settings (single-row JSON blob)
│   ├── src/backgrounds.rs# Background image upload + serving
│   ├── src/bible.rs      # KJV Bible lookup + FTS5 search
│   ├── src/remote.rs     # Opt-in remote control: pairing + a narrow LAN server
│   ├── src/follow.rs     # Following the singing: turning a listening engine on and off
│   ├── src/follow/       # That engine, only with the cargo feature `follow`
│   └── tauri.conf.json   # Bundle config
├── frontend/             # Web UI loaded by the Tauri webview
│   ├── index.html        # Operator window
│   ├── projector.html    # Projector display
│   ├── remote.html       # Remote-control page, served to a tablet or phone
│   ├── css/              # Stylesheets
│   ├── js/               # Application logic, one plain script per area
│   ├── fonts/            # Bundled WOFF2 fonts (SIL OFL)
│   └── img/              # In-app logo art
├── src-tauri/icons/      # App icon variants (.icns / .ico / png)
├── tests/                # Frontend tests (jsdom) — `npm test`
├── songs/                # Sample song files
├── docs/                 # Screenshots for README
└── build-macos.sh        # Universal-binary build + ad-hoc sign
```

---

## Building for Distribution

### macOS

Build a universal (Apple Silicon + Intel) `.app` and `.dmg`, ad-hoc signed:

```bash
./build-macos.sh
```

Output lands in `src-tauri/target/universal-apple-darwin/release/bundle/`.

For a single-arch local build: `cargo tauri build` from inside `src-tauri/`.

### Windows

On a Windows machine: `cargo tauri build --bundles nsis` produces the installer under `src-tauri\target\release\bundle\nsis\`. Releases are built automatically by the [Release workflow](.github/workflows/release.yml) on GitHub Actions — pushing a `v*` tag attaches both the macOS DMG and the Windows installer to the release.

### Notarization (optional upgrade)

The distributed binary is ad-hoc signed. With an Apple Developer ID you can notarize it with `notarytool` + `stapler` to remove all Gatekeeper prompts for end users. See [Apple's notarization guide](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) for details.

---

## License

MIT — see [LICENSE](LICENSE).
