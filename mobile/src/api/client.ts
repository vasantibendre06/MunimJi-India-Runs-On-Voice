// HTTP client: base URL from config, timeouts, typed errors carrying the spoken message.
import Constants from 'expo-constants';
import { Platform } from 'react-native';

import { clearSession, sessionToken } from '@/auth/session';

import type { ApiErrorBody, Spoken } from './types';

/**
 * Backend address. Default ("auto"): the same computer the app's code was loaded from (the Expo
 * dev server), port 4000 — so changing Wi-Fi / hotspot needs no config. Set EXPO_PUBLIC_API_URL
 * to a full URL only for a server elsewhere (e.g. the deployed EC2 backend).
 */
function apiUrl(): string {
  const configured = process.env.EXPO_PUBLIC_API_URL;
  if (configured && configured !== 'auto') return configured.replace(/\/$/, '');
  // Web build (Docker): same origin — the web server forwards /api to the backend.
  if (Platform.OS === 'web' && !Constants.expoConfig?.hostUri) return '';
  const host = Constants.expoConfig?.hostUri?.split(':')[0];
  return host ? `http://${host}:4000` : 'http://10.0.2.2:4000';
}
export const API_URL = apiUrl();

const TIMEOUT_MS = 8000;

export class ApiError extends Error {
  constructor(
    public readonly status: number,
    public readonly code: string,
    message: string,
    public readonly spoken: Spoken,
  ) {
    super(message);
  }
}

/** Network unreachable or timed out — the caller may queue the work for later. */
export class OfflineError extends Error {}

const FALLBACK: Spoken = { show: 'Server se jud nahi paaye.', say: 'सर्वर से जुड़ नहीं पाए।' };

export async function request<T>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', path: string, body?: unknown, accept: 'json' | 'text' = 'json'): Promise<T> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), TIMEOUT_MS);
  let res: Response;
  try {
    res = await fetch(`${API_URL}/api${path}`, {
      method,
      headers: {
        ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
        ...(sessionToken() ? { Authorization: `Bearer ${sessionToken()}` } : {}),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
      signal: controller.signal,
    });
  } catch {
    throw new OfflineError('offline');
  } finally {
    clearTimeout(timer);
  }
  // Session ended (signed out elsewhere / expired): back to sign-in.
  if (res.status === 401 && sessionToken()) void clearSession();
  if (!res.ok) {
    let parsed: ApiErrorBody | null = null;
    try {
      parsed = (await res.json()) as ApiErrorBody;
    } catch {
      // non-JSON error body
    }
    const e = parsed?.error;
    throw new ApiError(res.status, e?.code ?? 'http_error', e?.message ?? `HTTP ${res.status}`, e?.spoken ?? FALLBACK);
  }
  return (accept === 'json' ? await res.json() : await res.text()) as T;
}
