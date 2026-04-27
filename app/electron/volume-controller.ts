import type { AuthProvider } from "./auth/auth-provider";
import { SpotifyClient } from "./services/spotify-client";

export type VolumeDirection = "up" | "down";

export class VolumeController {
  private readonly spotifyClient: SpotifyClient;
  private readonly authProvider: AuthProvider;
  private inFlight = false;
  private lastRequestAt = 0;
  private readonly minRequestIntervalMs = 150;

  public constructor(spotifyClient: SpotifyClient, authProvider: AuthProvider) {
    this.spotifyClient = spotifyClient;
    this.authProvider = authProvider;
  }

  public async adjustByStep(direction: VolumeDirection, step: number): Promise<void> {
    if (this.inFlight) {
      return;
    }

    const now = Date.now();
    if (now - this.lastRequestAt < this.minRequestIntervalMs) {
      return;
    }

    this.inFlight = true;
    this.lastRequestAt = now;

    try {
      const token = await this.authProvider.getAccessToken();
      const current = await this.spotifyClient.getCurrentVolumePercent(token);
      const delta = direction === "up" ? step : -step;
      const nextVolume = Math.max(0, Math.min(100, current + delta));
      await this.spotifyClient.setVolumePercent(token, nextVolume);
    } finally {
      this.inFlight = false;
    }
  }
}
