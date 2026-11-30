// Idempotency keys: one per confirmed entry, generated on the phone (survives offline + retries).
import * as Crypto from 'expo-crypto';

export const newIdempotencyKey = (): string => `app-${Crypto.randomUUID()}`;
