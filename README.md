# SpotiVol

Desktop app to control Spotify volume with global hotkeys.

## What and why

SpotiVol gives you system-wide shortcuts for Spotify volume, so you can adjust sound without focusing Spotify.

Built with Electron + React + TypeScript, it targets a simple MVP: fast setup, minimal UI, reliable hotkeys.

## Features

- global hotkeys for volume up/down
- configurable volume step (`1-50%`)
- manual Spotify access token input
- tray/menu-bar app behavior
- persisted local settings

## Tech base

- Electron (desktop shell)
- React + Vite (UI)
- TypeScript
- `electron-store` (settings)
- `electron-builder` (packaging)

## Install and run

```bash
npm install
npm run dev
```

Other commands:

- `npm run build` - build renderer + Electron
- `npm run start` - start built Electron app
- `npm run dist` - create distributables (`dmg/zip` on macOS, `nsis/zip` on Windows)

## Usage

1. Open SpotiVol.
2. Paste a Spotify access token.
3. Set hotkeys/step size and save.
4. Use shortcuts globally.

Default hotkeys:

- `CommandOrControl+Shift+Up`
- `CommandOrControl+Shift+Down`

## Future features

- Spotify OAuth (PKCE)
- automatic token refresh
- better error feedback/retry handling
- improved tray UX and distribution readiness

## License

MIT
