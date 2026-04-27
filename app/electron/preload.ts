import { contextBridge, ipcRenderer } from "electron";
import type { AppSettings, RuntimeStatus } from "../shared/settings-schema";

const api = {
  getSettings: (): Promise<AppSettings> => ipcRenderer.invoke("settings:get"),
  saveSettings: (settings: AppSettings): Promise<AppSettings> => ipcRenderer.invoke("settings:save", settings),
  connectSpotify: (token: string): Promise<RuntimeStatus> => ipcRenderer.invoke("spotify:connect", token),
  triggerVolumeUp: (): Promise<RuntimeStatus> => ipcRenderer.invoke("volume:up"),
  triggerVolumeDown: (): Promise<RuntimeStatus> => ipcRenderer.invoke("volume:down")
};

contextBridge.exposeInMainWorld("spotivol", api);
