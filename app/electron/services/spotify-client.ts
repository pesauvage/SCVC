export interface SpotifyPlaybackState {
  device?: {
    volume_percent?: number;
  };
}

export class SpotifyClient {
  private readonly baseUrl = "https://api.spotify.com/v1/me/player";
  private readonly apiBaseUrl = "https://api.spotify.com/v1";

  private async request<T>(token: string, path: string, init?: RequestInit): Promise<T> {
    const response = await fetch(`${this.baseUrl}${path}`, {
      ...init,
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
        ...(init?.headers ?? {})
      }
    });

    if (!response.ok) {
      const body = await response.text();
      throw new Error(`Spotify API error (${response.status}): ${body || response.statusText}`);
    }

    if (response.status === 204) {
      return undefined as T;
    }

    return (await response.json()) as T;
  }

  public async getCurrentVolumePercent(token: string): Promise<number> {
    const playbackState = await this.request<SpotifyPlaybackState>(token, "");
    const volume = playbackState?.device?.volume_percent;
    if (typeof volume !== "number") {
      throw new Error("No active Spotify device found.");
    }
    return volume;
  }

  public async setVolumePercent(token: string, volumePercent: number): Promise<void> {
    const safeVolume = Math.max(0, Math.min(100, Math.round(volumePercent)));
    await this.request<void>(token, `/volume?volume_percent=${safeVolume}`, {
      method: "PUT"
    });
  }

  public async validateAccessToken(token: string): Promise<void> {
    const response = await fetch(`${this.apiBaseUrl}/me`, {
      method: "GET",
      headers: {
        Authorization: `Bearer ${token}`
      }
    });

    if (!response.ok) {
      const body = await response.text();
      throw new Error(`Spotify authentication failed (${response.status}): ${body || response.statusText}`);
    }
  }
}
