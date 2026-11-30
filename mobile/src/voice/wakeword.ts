// Wake word "MunimJi" (Picovoice Porcupine, on device). Listens only while the app is open.
// Needs EXPO_PUBLIC_PICOVOICE_ACCESS_KEY and assets/wakeword/munimji_android.ppn (trained at
// console.picovoice.ai). Without them the wake word is simply off and the mic button still works.
import { PorcupineManager } from '@picovoice/porcupine-react-native';

const ACCESS_KEY = process.env.EXPO_PUBLIC_PICOVOICE_ACCESS_KEY ?? '';
/** Copied into android/app/src/main/assets by plugins/withWakewordAsset.js at build time. */
const KEYWORD_FILE = 'munimji_android.ppn';

let manager: PorcupineManager | null = null;
let running = false;

export const wakeWordConfigured = () => ACCESS_KEY.length > 0;

/** Start listening for "MunimJi". Returns false (and stays off) if not configured or it fails. */
export async function startWakeWord(onWake: () => void, onError?: (msg: string) => void): Promise<boolean> {
  if (!wakeWordConfigured()) return false;
  try {
    manager ??= await PorcupineManager.fromKeywordPaths(ACCESS_KEY, [KEYWORD_FILE], () => onWake(), (e) => onError?.(String(e?.message ?? e)));
    if (!running) {
      await manager.start();
      running = true;
    }
    return true;
  } catch (e) {
    onError?.(String(e));
    return false;
  }
}

/** Pause while the speech recogniser or TTS uses the microphone/speaker. */
export async function stopWakeWord(): Promise<void> {
  if (manager && running) {
    await manager.stop();
    running = false;
  }
}

export async function releaseWakeWord(): Promise<void> {
  await stopWakeWord();
  await manager?.delete();
  manager = null;
}
