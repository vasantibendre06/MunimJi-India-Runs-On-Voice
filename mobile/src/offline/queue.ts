// Offline queue (spec §8 "Offline: save as pending, sync later without duplicates").
// A confirmed entry is stored on the phone with its idempotency key; `flush` sends them when the
// network is back. The server ignores a key it has already seen, so re-sending is always safe.
import AsyncStorage from '@react-native-async-storage/async-storage';

import { ApiError, OfflineError } from '@/api/client';
import { api } from '@/api/endpoints';
import type { CommitResult, Draft } from '@/api/types';

const KEY = 'munimji.outbox.v1';

export interface QueuedEntry {
  idempotencyKey: string;
  draft: Draft;
  queuedAt: string;
  /** Set when the server rejected it (kept for the owner to see, not retried). */
  rejected?: string;
}

async function read(): Promise<QueuedEntry[]> {
  try {
    return JSON.parse((await AsyncStorage.getItem(KEY)) ?? '[]') as QueuedEntry[];
  } catch {
    return [];
  }
}

async function write(items: QueuedEntry[]): Promise<void> {
  await AsyncStorage.setItem(KEY, JSON.stringify(items));
}

export async function enqueue(draft: Draft, idempotencyKey: string): Promise<void> {
  const items = await read();
  if (!items.some((i) => i.idempotencyKey === idempotencyKey)) {
    items.push({ idempotencyKey, draft, queuedAt: new Date().toISOString() });
    await write(items);
  }
}

export async function pending(): Promise<QueuedEntry[]> {
  return (await read()).filter((i) => !i.rejected);
}

let flushing: Promise<CommitResult[]> | null = null;

/** Send everything queued, oldest first. Stops at the first network failure. */
export function flush(): Promise<CommitResult[]> {
  flushing ??= (async () => {
    const done: CommitResult[] = [];
    try {
      for (const item of await read()) {
        if (item.rejected) continue;
        try {
          done.push(await api.commit(item.draft, item.idempotencyKey));
          await write((await read()).filter((i) => i.idempotencyKey !== item.idempotencyKey));
        } catch (e) {
          if (e instanceof OfflineError) break;
          const reason = e instanceof ApiError ? e.message : String(e);
          await write((await read()).map((i) => (i.idempotencyKey === item.idempotencyKey ? { ...i, rejected: reason } : i)));
        }
      }
      return done;
    } finally {
      flushing = null;
    }
  })();
  return flushing;
}
