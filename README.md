# Tinydial

Control your music from the keyboard on macOS: volume, play/pause, next and previous,
with global shortcuts, for the **Spotify app** on your Mac and your **Sonos speakers**.
A small bubble shows what happened.

**macOS only for now.** Windows 10/11 and an optional Spotify API mode are in progress.

<p align="center">
  <img src="docs/bubble.png" width="620" alt="Two bubbles: the volume at 45%, and the track “Les Nuits de juillet” by Camille Arden after Next">
</p>

Tinydial lives in the menu bar. It works locally, with no account and no setup: press
<kbd>⌃</kbd><kbd>⌥</kbd><kbd>⌘</kbd><kbd>↑</kbd> and the volume of whatever is playing
goes up.

Tinydial is not affiliated with, endorsed by or sponsored by Spotify or Sonos.

- [What it does](#what-it-does)
- [Install](#install)
- [Permissions](#permissions)
- [Use](#use)
- [Sonos](#sonos)
- [Settings](#settings)
- [Coming from SCVC](#coming-from-scvc)
- [Uninstall](#uninstall)
- [Known limitations](#known-limitations)
- [Build from source](#build-from-source)
- [License](#license)

## What it does

- **Controls the Spotify app on your Mac**, including when it plays on another device
  through Spotify Connect (a Spotify Connect or Google Cast speaker, a TV…). Tinydial
  never opens Spotify by itself.
- **Controls the Sonos speakers on your local network**, group by group, with the same
  group volume as the slider of the Sonos app.
- **Picks the player for you**, at each key press, one player at a time:
  1. a Sonos group that is playing, then the Spotify app if it is playing;
  2. otherwise the last player you controlled, so Play resumes what you just paused;
  3. otherwise the Spotify app if it is open, then a paused Sonos group.

  When the Spotify app plays on a Sonos speaker, Tinydial controls the Sonos group
  directly: it is faster, and the group's volume stays balanced.
- **Shows a bubble** under the notch (or the menu bar) of the screen with the pointer:
  the volume, Play or Pause, the new track after Next or Previous, or what went wrong.
  It follows the system's light or dark appearance and its transparency settings
  (Liquid Glass on macOS 26 and later).
- **Shows the volume in its menu bar icon**: the needle of the dial turns with the volume
  of the current player, in steps of 10%.
- **Stays small**: about 20 MB of memory and no CPU when idle (a little more once the
  Settings have been opened). The shortcuts are
  registered with macOS, so Tinydial needs no Accessibility or Input Monitoring
  permission.
- **Sends nothing over the Internet.** It talks only to the Spotify app on your Mac and
  to the Sonos speakers on your network. *Check for Updates* opens the Releases page in
  your browser.

It speaks English and French, following the language of macOS. To choose its language
alone, use System Settings → General → Language & Region → Applications.

**Requirements**: macOS 13 or later, on Apple Silicon or Intel. For Spotify, the
Spotify desktop app (not tested with a Spotify Free account). For Sonos, a Mac on the
same network as the speakers.

## Install

1. Download the `.dmg` file from the
   [Releases page](https://github.com/pesauvage/tinydial/releases).
2. Open it and drag **Tinydial** to **Applications**. Tinydial must be in Applications
   to open at login.
3. Open Tinydial from Applications. Its icon, a small dial, appears in the menu bar; it
   has no Dock icon.

### First launch: “Open Anyway”

Tinydial is signed ad hoc: it is neither signed with an Apple Developer ID nor
notarized by Apple. So the first time you open it, macOS refuses and says it cannot check the app.
To open it anyway:

1. Open Tinydial, and close the warning with **Done** (not *Move to Trash*).
2. Go to **System Settings → Privacy & Security**. Near the bottom, a message says
   Tinydial was blocked: click **Open Anyway**, and confirm.

macOS remembers this choice: later launches open directly.

Alternatively, in the Terminal, remove the quarantine flag that macOS puts on
downloaded files:

```sh
xattr -dr com.apple.quarantine /Applications/Tinydial.app
```

### Mac managed by an organization

On a Mac managed by an employer or a school (MDM), the organization may forbid
**Open Anyway**: macOS then keeps refusing to open Tinydial, and only an app signed with
an Apple Developer ID and notarized would pass. Removing the quarantine flag would get
around the organization's rules: ask its IT department first. An app built on the Mac
itself is not quarantined (see [Build from source](#build-from-source)).

## Permissions

macOS asks for each permission once, the first time Tinydial needs it. Tinydial's
explanation appears in each request.

- **Automation**, to control Spotify: asked the first time Tinydial talks to the
  Spotify app (at launch if Spotify is open). Its request says: *“Tinydial controls the
  Spotify app (volume, playback) with your keyboard shortcuts.”*
- **Local Network**, to find and control the Sonos speakers: asked at the first search
  for speakers, at launch. Its request says: *“Tinydial controls your Sonos speakers on
  the local network.”* If you don't use Sonos, turn off *Control Sonos speakers on the
  local network* in Settings → Players: Tinydial then doesn't search, and macOS doesn't
  ask.
- **Firewall**, only if the macOS firewall is on: macOS may ask whether Tinydial may
  accept incoming network connections. Allow it. The Sonos speakers answer Tinydial's
  search from their own address, and the firewall takes these answers for incoming
  connections. While the request is open, Tinydial finds no speaker; it searches again
  after 5, 15 and 60 seconds.

If you denied a permission, the menu says so with an orange warning line,
**Allow Tinydial to Control Spotify…** or **Allow Local Network Access…**, which opens
the right page of System Settings: **Privacy & Security → Automation** (turn on Spotify
under Tinydial) or **Privacy & Security → Local Network** (turn on Tinydial).

## Use

| Action | Default shortcut |
|---|---|
| Volume Up | <kbd>⌃</kbd><kbd>⌥</kbd><kbd>⌘</kbd><kbd>↑</kbd> |
| Volume Down | <kbd>⌃</kbd><kbd>⌥</kbd><kbd>⌘</kbd><kbd>↓</kbd> |
| Play/Pause | <kbd>⌃</kbd><kbd>⌥</kbd><kbd>⌘</kbd><kbd>Space</kbd> |
| Next | <kbd>⌃</kbd><kbd>⌥</kbd><kbd>⌘</kbd><kbd>→</kbd> |
| Previous | <kbd>⌃</kbd><kbd>⌥</kbd><kbd>⌘</kbd><kbd>←</kbd> |

(<kbd>⌃</kbd> Control, <kbd>⌥</kbd> Option, <kbd>⌘</kbd> Command.)

- Each press changes the volume by 5% (from 2 to 50% in Settings). Hold the keys to
  keep going.
- **Previous** goes back to the start of the track after about 3 seconds of play, and
  to the previous track before, like the Spotify app.

<img src="docs/menu.png" width="345" align="right" alt="Tinydial's menu: the track, the player “Arc Ultra + One (Sonos) · 45%”, Previous, Pause, Next, Settings…, Open Log, Tinydial 0.1.0 — Check for Updates, Quit">

Click the icon for the menu. It shows the track, the player that a shortcut would
control and its volume, then:

- **Previous**, **Play** or **Pause**, **Next**, with their shortcuts;
- **Settings…**;
- **Open Log**;
- **Tinydial x.y.z — Check for Updates**, which opens the Releases page (Tinydial
  doesn't update itself);
- **Quit**.

After an error, a line **Error: …** stays at the top of the menu until the next action
that works. If you turn the bubble off, an orange triangle also replaces the dial in the
menu bar icon.

<br clear="right">

## Sonos

- Tinydial finds the speakers by itself, and controls each **group**: the menu shows
  its rooms, such as *Living Room + Kitchen (Sonos)*. The volume is the group's volume.
- It searches again when the Mac wakes up, when the network changes, and when a speaker
  stops responding. Settings → Players lists the speakers found, with **Search Again**.
- On a TV or line-in input, the volume works; Play/Pause, Next and Previous show
  *Action not available for this source*.
- Some networks block the search (guest Wi-Fi, VLANs, some mesh systems). Then give the
  speakers' IP addresses in [`config.toml`](#the-configtoml-file):

  ```toml
  sonos_hosts = ["192.168.1.20", "192.168.1.21"]
  ```

## Settings

<img src="docs/settings-shortcuts.png" width="600" alt="The Settings window on the Shortcuts tab: Volume Up, Volume Down, Play/Pause, Next and Previous with their shortcuts, and Restore Defaults">

Open them from the menu, **Settings…**. Each change applies and is saved at once.

- **Players**: the Spotify app (open or not, and the Automation permission); the Sonos
  speakers (on or off, and the speakers found).
- **API Mode**: available in a future version.
- **Shortcuts**: click a field, then press the new combination. It must include
  <kbd>⌘</kbd> or <kbd>⌃</kbd> (macOS refuses <kbd>⌥</kbd> alone). The keys are
  recorded by their position, so the shortcuts also work with layouts such as AZERTY.
  **Restore Defaults** brings back the shortcuts above.
- **General**:
  - the volume step;
  - the bubble: on or off, the player's name above the volume bar, its width and the
    speed at which long titles scroll. Moving a slider shows the real bubble on screen;
  - **Open Tinydial at login**. It turns on by itself after the first action that
    works, if Tinydial is in Applications. It also appears in System Settings →
    General → Login Items;
  - **Reset and quit** (see [Uninstall](#uninstall));
  - the version, and **Open Log**.

### The `config.toml` file

The settings are in `~/Library/Application Support/Tinydial/config.toml`. You can edit
it by hand: quit Tinydial first, as it reads the file at launch. A missing key takes its
default value. If the file can't be read, Tinydial keeps it as
`config.toml.bak-YYYYMMDD-HHMMSS`, starts over with the default values, and the Settings
show where the old file is.

```toml
version = 1
volume_step = 5          # 2 to 50
osd_enabled = true       # the bubble
osd_show_player = false  # the player's name in the volume bubble
osd_width = 280          # the bubble's width, 260 to 400 pt
osd_scroll_speed = 35    # scrolling speed of long titles, 20 to 60 pt/s
sonos_enabled = true
sonos_hosts = []         # the speakers' IP addresses, if the search fails

[spotify_api]            # the upcoming API mode
enabled = false
client_id = ""
redirect_port = 8765

[shortcuts]
volume_up = "Ctrl+Alt+Cmd+Up"
volume_down = "Ctrl+Alt+Cmd+Down"
play_pause = "Ctrl+Alt+Cmd+Space"
next_track = "Ctrl+Alt+Cmd+Right"
prev_track = "Ctrl+Alt+Cmd+Left"
```

### The log

`~/Library/Application Support/Tinydial/logs/tinydial.log`, in English, kept to three
files of 512 KB. It records the actions sent to the players and the errors. Open it
from the menu, **Open Log**.

## Coming from SCVC

Tinydial was called SCVC before. To switch:

1. Quit SCVC.
2. Put Tinydial in Applications and open it. It takes over SCVC's settings and log:
   `~/Library/Application Support/SCVC` becomes `~/Library/Application Support/Tinydial`
   (unless a Tinydial folder already exists).
3. For macOS, Tinydial is a new app: it asks again for the Automation and Local Network
   permissions, and maybe for the firewall (see [Permissions](#permissions)).
   **Open Tinydial at login** turns on again after the first action that works.
4. Move `SCVC.app` to the Trash. If SCVC is still in System Settings → General → Login
   Items, remove it. SCVC's entries in Privacy & Security no longer do anything.
   You can also delete `~/Library/WebKit/io.github.pesauvage.scvc`.

## Uninstall

1. Optional: in Settings → General, **Reset and quit** turns off **Open Tinydial at
   login**, deletes the settings and quits Tinydial. The log stays.
2. Quit Tinydial (menu → **Quit**), and move `Tinydial.app` from Applications to the
   Trash.
3. Delete its files:

   ```sh
   rm -rf ~/Library/Application\ Support/Tinydial \
          ~/Library/WebKit/io.github.pesauvage.tinydial \
          ~/Library/Caches/io.github.pesauvage.tinydial
   ```

4. If Tinydial is still in System Settings → General → Login Items, remove it.

## Known limitations

- One player at a time, chosen by Tinydial; no way to pick one by hand.
- No mute, like, shuffle or repeat, no switching the Spotify device, no grouping of Sonos
  speakers.
- The media keys of the keyboard (⏯, ⏭…) can't be used as shortcuts: they would need
  the Accessibility permission. Neither can a shortcut that another app or macOS already
  uses (such as <kbd>⌘</kbd><kbd>Space</kbd>).
- Tinydial relies on the Spotify app's scripting interface and on the Sonos speakers'
  local interface (UPnP). Neither is guaranteed by its maker: an update of the Spotify
  app or of the Sonos firmware could break them.
- No automatic updates: **Check for Updates** in the menu opens the Releases page.

## Build from source

You need the Xcode Command Line Tools, [Rust](https://rustup.rs) and
[Node.js](https://nodejs.org) (the release builds use Node.js 24).

```sh
git clone https://github.com/pesauvage/tinydial.git
cd tinydial
npm ci
npx tauri build
```

The app is in `src-tauri/target/release/bundle/macos/Tinydial.app`: move it to
Applications.

To work on it: `cd src-tauri && cargo build && cargo test`, and `cargo run` to launch
it. The specification, in French, is in [`SPEC.md`](SPEC.md).

## License

Copyright (C) 2026 pesauvage

Tinydial is free software: you can redistribute it and/or modify it under the terms of
the GNU General Public License as published by the Free Software Foundation, either
version 3 of the License, or (at your option) any later version. It is distributed in
the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied
warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See [`LICENSE`](LICENSE)
for the full text.

Spotify and Sonos are trademarks of their respective owners.
