import type { AuthProvider } from "./auth-provider";

export class ManualTokenProvider implements AuthProvider {
  private token: string;

  public constructor(initialToken = "") {
    this.token = initialToken;
  }

  public async getAccessToken(): Promise<string> {
    if (!this.token.trim()) {
      throw new Error("Missing Spotify access token.");
    }
    return this.token.trim();
  }

  public async setAccessToken(token: string): Promise<void> {
    this.token = token.trim();
  }
}
