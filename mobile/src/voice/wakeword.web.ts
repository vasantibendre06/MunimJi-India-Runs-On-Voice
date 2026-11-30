// Web build: Porcupine is native-only, so the "MunimJi" wake word is off in the browser.
// The mic button (and "Khata likh lo") still work. Same exports as wakeword.ts.
export const wakeWordConfigured = () => false;

export async function startWakeWord(_onWake: () => void, _onError?: (msg: string) => void): Promise<boolean> {
  return false;
}

export async function stopWakeWord(): Promise<void> {}

export async function releaseWakeWord(): Promise<void> {}
