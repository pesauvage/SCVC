export interface AuthProvider {
  getAccessToken(): Promise<string>;
  setAccessToken(token: string): Promise<void>;
}
