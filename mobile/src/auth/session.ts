// The signed-in session on this phone: token + mobile + shop. Every API call sends the token.
import AsyncStorage from '@react-native-async-storage/async-storage';

const KEY = 'munimji.session.v1';

export interface Session {
  token: string;
  phone: string;
  shopId: string;
}

let current: Session | null = null;
let loaded = false;
const listeners = new Set<(s: Session | null) => void>();

export async function loadSession(): Promise<Session | null> {
  if (!loaded) {
    try {
      const raw = await AsyncStorage.getItem(KEY);
      current = raw ? (JSON.parse(raw) as Session) : null;
    } catch {
      current = null;
    }
    loaded = true;
  }
  return current;
}

export function sessionToken(): string | null {
  return current?.token ?? null;
}

export async function saveSession(s: Session): Promise<void> {
  current = s;
  loaded = true;
  await AsyncStorage.setItem(KEY, JSON.stringify(s));
  listeners.forEach((l) => l(s));
}

export async function clearSession(): Promise<void> {
  current = null;
  loaded = true;
  await AsyncStorage.removeItem(KEY);
  listeners.forEach((l) => l(null));
}

/** Called when the session starts or ends (sign in, sign out, or the server says "sign in again"). */
export function onSessionChange(l: (s: Session | null) => void): () => void {
  listeners.add(l);
  return () => listeners.delete(l);
}
