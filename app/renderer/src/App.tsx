import { useEffect, useState } from "react";
import { HotkeySettings } from "./components/HotkeySettings";
import { defaultSettings, type AppSettings } from "../../shared/settings-schema";

export function App(): JSX.Element {
  const [settings, setSettings] = useState<AppSettings>(defaultSettings);
  const [status, setStatus] = useState<string>("Loading...");
  const [connectStatus, setConnectStatus] = useState<string>("");
  const [isConnected, setIsConnected] = useState(false);
  const [isConnecting, setIsConnecting] = useState(false);
  const [isSaving, setIsSaving] = useState(false);

  useEffect(() => {
    void window.spotivol
      .getSettings()
      .then((loaded) => {
        setSettings(loaded);
        setStatus("Settings loaded.");
        setConnectStatus("");
      })
      .catch((error) => {
        setStatus(error instanceof Error ? error.message : "Failed to load settings.");
      });
  }, []);

  const saveSettings = async (): Promise<void> => {
    setIsSaving(true);
    try {
      const saved = await window.spotivol.saveSettings(settings);
      setSettings(saved);
      setStatus("Saved. Hotkeys are active globally.");
    } catch (error) {
      setStatus(error instanceof Error ? error.message : "Could not save settings.");
    } finally {
      setIsSaving(false);
    }
  };

  const connectSpotify = async (): Promise<void> => {
    setIsConnecting(true);
    setConnectStatus("");
    try {
      const result = await window.spotivol.connectSpotify(settings.spotifyAccessToken);
      setConnectStatus(result.message);
      setIsConnected(result.ok);
    } catch (error) {
      setConnectStatus(error instanceof Error ? error.message : "Unable to connect to Spotify.");
      setIsConnected(false);
    } finally {
      setIsConnecting(false);
    }
  };

  const triggerVolume = async (direction: "up" | "down"): Promise<void> => {
    const action = direction === "up" ? window.spotivol.triggerVolumeUp : window.spotivol.triggerVolumeDown;
    const result = await action();
    setStatus(result.message);
  };

  return (
    <main className="container">
      <h1>SpotiVol</h1>
      <p className="subtitle">Spotify volume control with global hotkeys</p>

      {!isConnected ? (
        <section className="sectionCard">
          <h2>Connect Spotify</h2>
          <label className="cs-input__label" htmlFor="spotify-token">
            Spotify Access Token
          </label>
          <input
            className="cs-input"
            id="spotify-token"
            value={settings.spotifyAccessToken}
            onChange={(event) => setSettings({ ...settings, spotifyAccessToken: event.target.value })}
            placeholder="Paste your Spotify access token"
            type="password"
          />
          <p className="helperText">
            Get a token from the Spotify Web API console with the `user-modify-playback-state` scope, then paste it
            here.
          </p>
          <button className="cs-btn" disabled={isConnecting} onClick={() => void connectSpotify()}>
            {isConnecting ? "Connecting..." : "Connect"}
          </button>
          {connectStatus ? (
            <p className={isConnected ? "status statusSuccess" : "status statusError"}>{connectStatus}</p>
          ) : null}
        </section>
      ) : (
        <>
          <fieldset className="cs-fieldset sectionCard">
            <legend>Volume</legend>
            <label className="cs-input__label" htmlFor="volume-step">
              Step Size (%)
            </label>
            <input
              className="cs-input"
              id="volume-step"
              value={settings.volumeStep}
              min={1}
              max={50}
              onChange={(event) =>
                setSettings({ ...settings, volumeStep: Math.max(1, Math.min(50, Number(event.target.value) || 1)) })
              }
              type="number"
            />
          </fieldset>

          <HotkeySettings settings={settings} onChange={setSettings} />

          <div className="buttonRow">
            <button className="cs-btn" disabled={isSaving} onClick={() => void saveSettings()}>
              {isSaving ? "Saving..." : "Save Settings"}
            </button>
            <button className="cs-btn" onClick={() => void triggerVolume("up")}>
              Test Volume Up
            </button>
            <button className="cs-btn" onClick={() => void triggerVolume("down")}>
              Test Volume Down
            </button>
          </div>
        </>
      )}

      <p className="status">{status}</p>
    </main>
  );
}
