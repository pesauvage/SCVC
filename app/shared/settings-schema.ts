export type HotkeyAction = "volumeUp" | "volumeDown";

export interface AppSettings {
  spotifyAccessToken: string;
  volumeStep: number;
  hotkeys: {
    volumeUp: string;
    volumeDown: string;
  };
}

export const defaultSettings: AppSettings = {
  spotifyAccessToken: "",
  volumeStep: 5,
  hotkeys: {
    volumeUp: "CommandOrControl+Shift+Up",
    volumeDown: "CommandOrControl+Shift+Down"
  }
};

export interface RuntimeStatus {
  ok: boolean;
  message: string;
}
