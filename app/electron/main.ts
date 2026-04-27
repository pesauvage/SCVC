import path from "node:path";
import fs from "node:fs";
import { app, BrowserWindow, globalShortcut, ipcMain, Menu, Tray, nativeImage } from "electron";
import Store from "electron-store";
import { ManualTokenProvider } from "./auth/manual-token-provider";
import { SpotifyClient } from "./services/spotify-client";
import { VolumeController } from "./volume-controller";
import { defaultSettings, type AppSettings, type RuntimeStatus } from "../shared/settings-schema";

const isDev = Boolean(process.env.VITE_DEV_SERVER_URL);
let store: Store<AppSettings> | null = null;
let authProvider: ManualTokenProvider | null = null;
const spotifyClient = new SpotifyClient();
let volumeController: VolumeController | null = null;

let mainWindow: BrowserWindow | null = null;
let tray: Tray | null = null;
let isQuitting = false;
const singleInstanceLock = app.requestSingleInstanceLock();

if (!singleInstanceLock) {
  // #region agent log
  fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H7", location: "app/electron/main.ts:singleInstance", message: "Second instance blocked", data: { action: "app.quit" }, timestamp: Date.now() }) }).catch(() => {});
  // #endregion
  app.quit();
}

function getSettings(): AppSettings {
  // #region agent log
  fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H2", location: "app/electron/main.ts:getSettings", message: "Reading settings from electron-store", data: { hasStoreInstance: Boolean(store) }, timestamp: Date.now() }) }).catch(() => {});
  // #endregion
  if (!store) {
    throw new Error("Store is not initialized yet.");
  }
  return store.store;
}

function registerHotkeys(settings: AppSettings): string[] {
  globalShortcut.unregisterAll();
  const failures: string[] = [];
  // #region agent log
  fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H3", location: "app/electron/main.ts:registerHotkeys", message: "Registering global hotkeys", data: { volumeUp: settings.hotkeys.volumeUp, volumeDown: settings.hotkeys.volumeDown }, timestamp: Date.now() }) }).catch(() => {});
  // #endregion

  const upOk = globalShortcut.register(settings.hotkeys.volumeUp, () => {
    void volumeController?.adjustByStep("up", settings.volumeStep);
  });
  if (!upOk) {
    failures.push(`Could not register volume up hotkey: ${settings.hotkeys.volumeUp}`);
  }

  const downOk = globalShortcut.register(settings.hotkeys.volumeDown, () => {
    void volumeController?.adjustByStep("down", settings.volumeStep);
  });
  if (!downOk) {
    failures.push(`Could not register volume down hotkey: ${settings.hotkeys.volumeDown}`);
  }

  return failures;
}

async function runVolume(direction: "up" | "down"): Promise<RuntimeStatus> {
  const settings = getSettings();
  try {
    if (!volumeController) {
      throw new Error("Volume controller is not initialized yet.");
    }
    await volumeController.adjustByStep(direction, settings.volumeStep);
    return { ok: true, message: `Volume ${direction} action executed.` };
  } catch (error) {
    return {
      ok: false,
      message: error instanceof Error ? error.message : "Unknown Spotify error."
    };
  }
}

async function connectSpotify(token: string): Promise<RuntimeStatus> {
  const trimmedToken = token.trim();
  if (!trimmedToken) {
    return { ok: false, message: "Please paste a Spotify access token." };
  }

  try {
    await spotifyClient.validateAccessToken(trimmedToken);
    await authProvider?.setAccessToken(trimmedToken);
    if (store) {
      store.set("spotifyAccessToken", trimmedToken);
    }
    return { ok: true, message: "Connected to Spotify successfully." };
  } catch (error) {
    return {
      ok: false,
      message: error instanceof Error ? error.message : "Unable to connect to Spotify."
    };
  }
}

function createMainWindow(): void {
  const preloadPath = path.join(__dirname, "preload.js");
  // #region agent log
  fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H5", location: "app/electron/main.ts:createMainWindow", message: "Creating BrowserWindow with preload", data: { preloadPath, preloadExists: fs.existsSync(preloadPath) }, timestamp: Date.now() }) }).catch(() => {});
  // #endregion
  mainWindow = new BrowserWindow({
    width: 500,
    height: 580,
    show: false,
    title: "SpotiVol",
    webPreferences: {
      preload: preloadPath,
      contextIsolation: true,
      nodeIntegration: false
    }
  });

  mainWindow.on("ready-to-show", () => mainWindow?.show());

  if (isDev && process.env.VITE_DEV_SERVER_URL) {
    void mainWindow.loadURL(process.env.VITE_DEV_SERVER_URL);
  } else {
    void mainWindow.loadFile(path.join(app.getAppPath(), "dist", "index.html"));
  }

  mainWindow.on("close", (event) => {
    if (!isQuitting) {
      event.preventDefault();
      mainWindow?.hide();
    }
  });
}

function createTray(): void {
  const icon = process.platform === "darwin"
    ? path.join(__dirname, "assets", "trayTemplate.png")
    : path.join(__dirname, "assets", "tray.png");
  const trayIcon = nativeImage.createFromPath(icon);
  tray = new Tray(trayIcon.isEmpty() ? nativeImage.createEmpty() : trayIcon);
  tray.setToolTip("SpotiVol");
  tray.setContextMenu(Menu.buildFromTemplate([
    {
      label: "Show SpotiVol",
      click: () => mainWindow?.show()
    },
    {
      label: "Quit",
      click: () => {
        isQuitting = true;
        app.quit();
      }
    }
  ]));
}

app.whenReady().then(async () => {
  // #region agent log
  fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H1", location: "app/electron/main.ts:app.whenReady", message: "Electron app ready handler entered", data: { isDev }, timestamp: Date.now() }) }).catch(() => {});
  // #endregion
  try {
    const userDataPath = app.getPath("userData");
    store = new Store<AppSettings>({
      defaults: defaultSettings,
      name: "settings",
      cwd: userDataPath
    });
    authProvider = new ManualTokenProvider(store.get("spotifyAccessToken"));
    volumeController = new VolumeController(spotifyClient, authProvider);
    // #region agent log
    fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H6", location: "app/electron/main.ts:storeInit", message: "Store and controller initialized", data: { userDataPath, hasToken: store.get("spotifyAccessToken").length > 0 }, timestamp: Date.now() }) }).catch(() => {});
    // #endregion
  } catch (error) {
    // #region agent log
    fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H6", location: "app/electron/main.ts:storeInit", message: "Store initialization failed", data: { error: error instanceof Error ? error.message : "unknown" }, timestamp: Date.now() }) }).catch(() => {});
    // #endregion
    throw error;
  }
  createMainWindow();
  createTray();
  registerHotkeys(getSettings());

  ipcMain.handle("settings:get", () => getSettings());

  ipcMain.handle("settings:save", async (_event, settings: AppSettings) => {
    // #region agent log
    fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H4", location: "app/electron/main.ts:settingsSave", message: "Persisting settings from renderer IPC", data: { volumeStep: settings.volumeStep, hasToken: settings.spotifyAccessToken.length > 0 }, timestamp: Date.now() }) }).catch(() => {});
    // #endregion
    store?.set(settings);
    await authProvider?.setAccessToken(settings.spotifyAccessToken);
    const failures = registerHotkeys(settings);
    if (failures.length > 0) {
      throw new Error(failures.join("\n"));
    }
    return getSettings();
  });

  ipcMain.handle("volume:up", () => runVolume("up"));
  ipcMain.handle("volume:down", () => runVolume("down"));
  ipcMain.handle("spotify:connect", (_event, token: string) => connectSpotify(token));
});

app.on("will-quit", () => {
  globalShortcut.unregisterAll();
});

app.on("window-all-closed", () => {
  if (process.platform !== "darwin") {
    isQuitting = true;
    app.quit();
  }
});

app.on("activate", () => {
  if (BrowserWindow.getAllWindows().length === 0) {
    createMainWindow();
  } else {
    mainWindow?.show();
  }
});

app.on("second-instance", () => {
  // #region agent log
  fetch("http://127.0.0.1:7908/ingest/f72099a8-1741-44eb-9582-876fa7a8ea76", { method: "POST", headers: { "Content-Type": "application/json", "X-Debug-Session-Id": "7d0b88" }, body: JSON.stringify({ sessionId: "7d0b88", runId: "initial", hypothesisId: "H7", location: "app/electron/main.ts:secondInstance", message: "Second instance detected; focusing existing window", data: { hasMainWindow: Boolean(mainWindow) }, timestamp: Date.now() }) }).catch(() => {});
  // #endregion
  if (mainWindow) {
    if (mainWindow.isMinimized()) {
      mainWindow.restore();
    }
    mainWindow.show();
    mainWindow.focus();
  }
});
