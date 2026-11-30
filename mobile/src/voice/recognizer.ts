// One utterance of speech-to-text: hi-IN. Waits up to 15 s for the owner to start speaking
// (restarting Android's recogniser if it times out early), then stops 1.5 s after the last word,
// or 15 s after speech began. Uses the phone's recogniser; on-device when the Hindi model is installed.
import { ExpoSpeechRecognitionModule, useSpeechRecognitionEvent } from 'expo-speech-recognition';
import { useCallback, useRef, useState } from 'react';

const LANG = 'hi-IN';
/** How long to wait for the owner to START speaking before saying "Awaaz saaf nahi aayi". */
const WAIT_FOR_SPEECH_MS = 15000;
/**
 * After the last word: this much silence ends the utterance. Long enough for a natural pause
 * ("do kilo chawal … aur ek tel") — Android's own end-of-speech (~1 s) is overridden by stitching.
 */
const SILENCE_MS = 2000;
/** Longest single utterance, counted from the first word. */
const MAX_SPEECH_MS = 15000;
/** Hold-to-talk / tap-to-talk safety stop. */
const HOLD_MAX_MS = 60000;
/** Tap-to-talk: no new words for this long → the mic turns off by itself (forgot to say "bas"). */
const UNTIL_SILENCE_MS = 12000;

const SHOP_WORDS = [
  'MunimJi', 'मुनीम जी', 'udhaar', 'उधार', 'cash', 'कैश', 'UPI', 'online', 'kilo', 'किलो', 'packet', 'पैकेट', 'litre', 'लीटर',
  'dozen', 'दर्जन', 'paav', 'पाव', 'sahi', 'galat', 'correct', 'itna hi', 'bas', 'total', 'rate', 'bhav', 'maal aaya', 'kharcha',
];

export interface Utterance {
  transcript: string;
  /** 0..1; null when the recogniser gives none. */
  confidence: number | null;
}

export async function ensureMicPermission(): Promise<boolean> {
  const current = await ExpoSpeechRecognitionModule.getPermissionsAsync();
  if (current.granted) return true;
  return (await ExpoSpeechRecognitionModule.requestPermissionsAsync()).granted;
}

/** Ask Android to download the Hindi model so recognition works without internet (Android 13+). */
export async function downloadHindiModel(): Promise<string> {
  try {
    const r = await ExpoSpeechRecognitionModule.androidTriggerOfflineModelDownload({ locale: LANG });
    return r.status;
  } catch (e) {
    return `unavailable: ${String(e)}`;
  }
}

/**
 * On-device Hindi recognition when the phone has the model (Settings → "Hindi model download karo"):
 * no network round-trip, so words appear as they're spoken. Checked once; falls back to Google's
 * online recogniser otherwise.
 */
let onDevice: boolean | null = null;
async function detectOnDevice(): Promise<boolean> {
  if (onDevice !== null) return onDevice;
  try {
    if (!ExpoSpeechRecognitionModule.supportsOnDeviceRecognition()) return (onDevice = false);
    const { installedLocales } = await ExpoSpeechRecognitionModule.getSupportedLocales({});
    onDevice = installedLocales.some((l) => l.toLowerCase().startsWith('hi'));
  } catch {
    onDevice = false;
  }
  return onDevice;
}

function startOptions() {
  return {
    lang: LANG,
    interimResults: true,
    // One session for the whole utterance: Android doesn't stop (and beep) at every short pause.
    // Our own silence timer decides when the owner is done.
    continuous: true,
    requiresOnDeviceRecognition: onDevice === true,
    addsPunctuation: false,
    // Nudges the recogniser towards shop words (Android 13+): "udhaar" not "udhar mein", "MunimJi" etc.
    contextualStrings: SHOP_WORDS,
    androidIntentOptions: {
      EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS: SILENCE_MS,
      EXTRA_SPEECH_INPUT_POSSIBLY_COMPLETE_SILENCE_LENGTH_MILLIS: SILENCE_MS,
    },
  };
}

export function useRecognizer() {
  const [listening, setListening] = useState(false);
  const [partial, setPartial] = useState('');
  const best = useRef<Utterance>({ transcript: '', confidence: null });
  const resolver = useRef<((u: Utterance) => void) | null>(null);
  const silenceTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const capTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  /** Until this time, an empty result means "not started yet" → restart instead of giving up. */
  const waitUntil = useRef(0);
  const cancelled = useRef(false);
  const background = useRef(false);
  /** Hold-to-talk: listening lasts exactly as long as the button is held (no silence timer). */
  const manual = useRef(false);
  const releaseFallback = useRef<ReturnType<typeof setTimeout> | null>(null);
  /** Released before the session finished starting (very quick tap) → stop as soon as it starts. */
  const releaseRequested = useRef(false);
  /** Tap-to-talk: stop when the text ends with an ending phrase ("bas", "ho gaya", "that's it"…). */
  const until = useRef<((text: string) => boolean) | null>(null);
  /**
   * True between start() and the recogniser's 'start' event. Events seen meanwhile belong to the
   * previous (aborted) session — e.g. the background "MunimJi" listener — and must be ignored,
   * or its late 'end' would end the new utterance with an empty transcript.
   */
  const awaitingStart = useRef(false);
  /** A recogniser session is running (between its 'start' and 'end'). Only one may run at a time. */
  const sessionActive = useRef(false);
  const endWaiters = useRef<(() => void)[]>([]);
  const startRetried = useRef(false);
  /** Text from earlier recogniser sessions of this same utterance (Android stopped at a short pause). */
  const committed = useRef('');
  /** Last finished segment, so a repeated final result isn't appended twice. */
  const lastFinal = useRef('');
  const lastWordAt = useRef(0);
  const speechStartedAt = useRef(0);
  /** We ended the session ourselves (silence window or length cap) → don't stitch, finish. */
  const stoppedByUs = useRef(false);
  const stopNow = () => {
    stoppedByUs.current = true;
    ExpoSpeechRecognitionModule.stop();
  };

  const clearTimers = () => {
    if (silenceTimer.current) clearTimeout(silenceTimer.current);
    if (capTimer.current) clearTimeout(capTimer.current);
    silenceTimer.current = capTimer.current = null;
  };

  const finish = useCallback(() => {
    clearTimers();
    if (releaseFallback.current) clearTimeout(releaseFallback.current);
    releaseFallback.current = null;
    manual.current = false;
    until.current = null;
    setListening(false);
    const r = resolver.current;
    resolver.current = null;
    r?.(best.current);
  }, []);

  useSpeechRecognitionEvent('start', () => {
    awaitingStart.current = false;
    sessionActive.current = true;
  });
  useSpeechRecognitionEvent('audiostart', () => {
    awaitingStart.current = false;
    sessionActive.current = true;
  });
  /** Begin a session; if no 'start' event arrives (some browsers), stop ignoring events after 1 s. */
  const beginSession = () => {
    awaitingStart.current = true;
    try {
      ExpoSpeechRecognitionModule.start(startOptions());
    } catch {
      // "already started": the previous session is still closing — try once more shortly.
      setTimeout(() => ExpoSpeechRecognitionModule.start(startOptions()), 400);
    }
    setTimeout(() => (awaitingStart.current = false), 1000);
  };
  /** Resolve once no session is running (or after `ms`), so a new one can start cleanly. */
  const waitForIdle = (ms = 1200) =>
    new Promise<void>((resolve) => {
      if (!sessionActive.current) return resolve();
      endWaiters.current.push(resolve);
      setTimeout(resolve, ms);
    });
  const markEnded = () => {
    sessionActive.current = false;
    const waiters = endWaiters.current;
    endWaiters.current = [];
    waiters.forEach((w) => w());
  };

  useSpeechRecognitionEvent('result', (event) => {
    if (awaitingStart.current) return;
    const top = event.results[0];
    if (!top) return;
    if (!best.current.transcript && top.transcript) {
      // First words: the utterance has started; cap its length from now.
      waitUntil.current = 0;
      speechStartedAt.current = Date.now();
      if (capTimer.current) clearTimeout(capTimer.current);
      capTimer.current = setTimeout(stopNow, MAX_SPEECH_MS);
    }
    if (!top.transcript) return;
    if (event.isFinal && top.transcript === lastFinal.current) return; // same segment delivered twice
    const text = committed.current ? `${committed.current} ${top.transcript}` : top.transcript;
    // Chrome (web) and some Android recognisers report 0 when they have no score: treat as "unknown".
    const conf = typeof top.confidence === 'number' && top.confidence > 0 ? top.confidence : null;
    const prev = best.current.confidence;
    best.current = { transcript: text, confidence: conf === null ? prev : prev === null ? conf : Math.min(prev, conf) };
    if (!background.current) setPartial(text);
    lastWordAt.current = Date.now();
    if (manual.current) {
      if (event.isFinal) {
        committed.current = text;
        lastFinal.current = top.transcript;
      }
      if (until.current) {
        if (until.current(text)) return stopNow(); // "…bas" / "…that's it": done
        // safety: words stopped coming for a long time → turn the mic off
        if (silenceTimer.current) clearTimeout(silenceTimer.current);
        silenceTimer.current = setTimeout(stopNow, UNTIL_SILENCE_MS);
      }
      return; // the owner decides when it ends, not a short pause
    }
    if (event.isFinal) {
      committed.current = text; // continuous mode: next segment is appended
      lastFinal.current = top.transcript;
    }
    // Restart the silence window on every new word.
    if (silenceTimer.current) clearTimeout(silenceTimer.current);
    silenceTimer.current = setTimeout(stopNow, SILENCE_MS);
  });
  // Android ends a session after a few seconds of silence. If nothing was said yet and we're still
  // inside the 15 s window, start listening again silently.
  const endOrRestart = useCallback(() => {
    markEnded();
    if (awaitingStart.current) return; // late 'end' of the previous session
    if (!resolver.current) return; // nothing is listening (already finished or cancelled)
    if (!cancelled.current && !best.current.transcript && Date.now() < waitUntil.current) {
      beginSession();
      return;
    }
    // Hold-to-talk: Android ended the session while the button is still held → keep listening.
    if (manual.current && !cancelled.current && !stoppedByUs.current) {
      committed.current = best.current.transcript;
      beginSession();
      return;
    }
    // Android stopped at a short pause mid-sentence: keep listening and append (the owner isn't done).
    const now = Date.now();
    const midSentence = !cancelled.current && !stoppedByUs.current && !background.current && !!best.current.transcript
      && now - lastWordAt.current < SILENCE_MS && now - speechStartedAt.current < MAX_SPEECH_MS;
    if (midSentence) {
      committed.current = best.current.transcript;
      beginSession();
      return;
    }
    finish();
  }, [finish]);
  useSpeechRecognitionEvent('end', endOrRestart);
  useSpeechRecognitionEvent('error', (e) => {
    // The new session couldn't start because the old one was still open: retry once.
    if (awaitingStart.current && (e.error === 'busy' || /already|started|InvalidState/i.test(e.message ?? '')) && !startRetried.current) {
      startRetried.current = true;
      setTimeout(() => ExpoSpeechRecognitionModule.start(startOptions()), 400);
      return;
    }
    if (awaitingStart.current || e.error === 'aborted') return; // from the previous session
    // Silence so far: Android reports no-speech / speech-timeout / no-match (and sometimes "client" on a
    // quick restart). Inside the 15 s window that is not a failure — keep waiting for the owner.
    const silence = ['no-speech', 'speech-timeout', 'no-match', 'client', 'busy'].includes(e.error);
    if (silence && !best.current.transcript && Date.now() < waitUntil.current) {
      // 'end' normally follows and restarts; if it doesn't, restart here.
      setTimeout(() => {
        if (resolver.current && !sessionActive.current && !awaitingStart.current && !cancelled.current && Date.now() < waitUntil.current) beginSession();
      }, 600);
      return;
    }
    if (silence) return; // 'end' follows and decides
    waitUntil.current = 0;
  });

  /** Hold-to-talk: the button was released → stop now and deliver what was heard. */
  const release = useCallback(() => {
    releaseRequested.current = true;
    if (!resolver.current) return; // still starting: listen() stops right after it starts
    stoppedByUs.current = true;
    ExpoSpeechRecognitionModule.stop(); // the last words arrive as a final result, then 'end'
    releaseFallback.current = setTimeout(finish, 1200); // if 'end' never comes
  }, [finish]);

  /**
   * Listen for one utterance. Resolves with an empty transcript on silence or error.
   * `background`: wake-word listening — don't show "listening" or the live transcript.
   */
  const listen = useCallback(async (opts: { background?: boolean; waitMs?: number; hold?: boolean; until?: (text: string) => boolean } = {}): Promise<Utterance> => {
    releaseRequested.current = false; // synchronous part: runs before any release() of this hold
    if (!(await ensureMicPermission())) return { transcript: '', confidence: 0 };
    if (opts.hold && releaseRequested.current) return { transcript: '', confidence: null };
    await detectOnDevice();
    await waitForIdle(); // a previous session (e.g. the background listener) must close first
    best.current = { transcript: '', confidence: null };
    committed.current = '';
    lastFinal.current = '';
    stoppedByUs.current = false;
    lastWordAt.current = speechStartedAt.current = 0;
    cancelled.current = false;
    startRetried.current = false;
    background.current = !!opts.background;
    manual.current = !!opts.hold || !!opts.until;
    until.current = opts.until ?? null;
    const waitMs = opts.waitMs ?? WAIT_FOR_SPEECH_MS;
    waitUntil.current = Date.now() + waitMs;
    setPartial('');
    setListening(!opts.background);
    const done = new Promise<Utterance>((resolve) => (resolver.current = resolve));
    awaitingStart.current = true;
    beginSession();
    if (opts.until) {
      // nothing said at all for the usual 15 s → off; after that, 12 s without new words → off
      silenceTimer.current = setTimeout(() => { if (!best.current.transcript) stopNow(); }, WAIT_FOR_SPEECH_MS);
    }
    if (opts.hold || opts.until) {
      waitUntil.current = 0;
      capTimer.current = setTimeout(stopNow, HOLD_MAX_MS); // safety: a stuck finger / missed release
      if (releaseRequested.current) release();
      return done;
    }
    // Hard stop if nobody speaks at all within the window.
    capTimer.current = setTimeout(() => {
      waitUntil.current = 0;
      if (!best.current.transcript) stopNow();
    }, waitMs);
    return done;
  }, [release]);

  const cancel = useCallback(() => {
    cancelled.current = true;
    waitUntil.current = 0;
    ExpoSpeechRecognitionModule.abort();
    finish();
  }, [finish]);

  /** True while a listen() call (foreground or background) is in progress. */
  const busy = useCallback(() => resolver.current !== null, []);

  return { listen, release, cancel, busy, listening, partial };
}
