/// <reference types="vite/client" />

import type { AppSettings, RuntimeStatus } from "../../shared/settings-schema";

declare global {
  interface Window {
    spotivol: {
      getSettings: () => Promise<AppSettings>;
      saveSettings: (settings: AppSettings) => Promise<AppSettings>;
      connectSpotify: (token: string) => Promise<RuntimeStatus>;
      triggerVolumeUp: () => Promise<RuntimeStatus>;
      triggerVolumeDown: () => Promise<RuntimeStatus>;
    };
  }
}

export {};
