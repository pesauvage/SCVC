# Tinydial

Control your music from the keyboard on macOS: volume, play/pause, next and previous,
with global shortcuts, for the **Spotify app** on your Mac and your **Sonos speakers**.
A small bubble shows what happened.

**macOS only for now.** Windows 10/11 and an optional Spotify API mode are in progress.

<p align="center">
  <img src="docs/bubble.png" width="620" alt="Two bubbles: the volume at 45%, and the track “Les Nuits de juillet” by Camille Arden after Next">
</p>

Tinydial lives in the menu bar. Press your shortcut, and the volume of whatever is
playing goes up.

Tinydial is not affiliated with, endorsed by or sponsored by Spotify or Sonos.

## Why

On Windows, I used Toastify to change Spotify's volume with a shortcut. But it only
changes the volume in the Windows volume mixer, so it can't control Spotify when it
plays on another device, like my Sonos speakers. And I couldn't find a light,
cross-platform app that does it.

I wanted a very simple app:

- change Spotify's volume with a shortcut of my choice;
- whatever device is playing: my PC or my Sonos setup;
- simple, efficient and light, using very few resources.

So I built Tinydial.

## Features

<img src="docs/menu.png" width="345" align="right" alt="Tinydial's menu: the track, the player “Arc Ultra + One (Sonos) · 45%”, Previous, Pause, Next, Settings…, Open Log, Tinydial 0.1.0 — Check for Updates, Quit">

- **Your shortcuts**: volume up and down, play/pause, next and previous, with the keys
  you choose. Hold a volume key to keep going.
- **The device that is playing**: the Spotify app, even when it plays on a speaker or a
  TV through Spotify Connect, and your Sonos speakers, with their group volume. Tinydial
  changes the player's own volume, never your Mac's.
- **No player to choose**: Tinydial controls what is playing, or else the last player
  you controlled, so Play resumes it. The menu shows which one.
- **Feedback**: a small bubble under the notch shows the new volume or track, and the
  menu bar icon shows the volume.
- **Light and private**: about 20 MB of memory and no CPU when idle. No account, no
  Accessibility permission, nothing sent over the Internet.

<br clear="right">

**Requirements**: macOS 13 or later (Apple Silicon or Intel), the Spotify desktop app,
and for Sonos, a Mac on the same network as the speakers.

## Install

1. Download the `.dmg` file from the
   [Releases page](https://github.com/pesauvage/tinydial/releases).
2. Open it and drag **Tinydial** to **Applications**. Tinydial must be in Applications
   to open at login.
3. Open Tinydial from Applications. Its icon, a small dial, appears in the menu bar; it
   has no Dock icon.

### First launch: “Open Anyway”

Tinydial is signed ad hoc: it is neither signed with an Apple Developer ID nor
notarized by Apple. So the first time you open it, macOS refuses and says it cannot
check the app. To open it anyway:

1. Open Tinydial, and close the warning with **Done** (not *Move to Trash*).
2. Go to **System Settings → Privacy & Security**. Near the bottom, a message says
   Tinydial was blocked: click **Open Anyway**, and confirm.

macOS remembers this choice: later launches open directly.

Alternatively, in the Terminal, remove the quarantine flag that macOS puts on
downloaded files:

```sh
xattr -dr com.apple.quarantine /Applications/Tinydial.app
```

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

## Sonos

- Tinydial finds the speakers by itself, and controls each **group**: the menu shows
  its rooms, such as *Living Room + Kitchen (Sonos)*. The volume is the group's volume.
- It searches again when the Mac wakes up, when the network changes, and when a speaker
  stops responding. Settings → Players lists the speakers found, with **Search Again**.
- On a TV or line-in input, the volume works; Play/Pause, Next and Previous show
  *Action not available for this source*.
- Some networks block the search (guest Wi-Fi, VLANs, some mesh systems). Then quit
  Tinydial and give the speakers' IP addresses in
  `~/Library/Application Support/Tinydial/config.toml`:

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
  **Restore Defaults** brings back the default shortcuts, shown above.
- **General**:
  - the volume step;
  - the bubble: on or off, the player's name above the volume bar, its width and the
    speed at which long titles scroll. Moving a slider shows the real bubble on screen;
  - **Open Tinydial at login**. It turns on by itself after the first action that
    works, if Tinydial is in Applications. It also appears in System Settings →
    General → Login Items;
  - **Reset and quit** (see [Uninstall](#uninstall));
  - the version, and **Open Log**.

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
- Not tested with a Spotify Free account.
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
