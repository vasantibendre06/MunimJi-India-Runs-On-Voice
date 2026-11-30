// The conversation (spec §7) and its failure handling (spec §8), as one controller hook.
//
//   idle ──tap mic (or "MunimJi")──▶ "Haan, kahiye" ▶ listening ──"bas"/"ho gaya"/"that's it" or tap──▶ thinking
//        thinking ──┬─▶ ask      (question; tap the mic to answer, or the buttons)
//                   ├─▶ confirm  (read-back "… Sahi hai?"; tap + "haan"/"nahi", or the buttons)
//                   └─▶ idle     (answered from data, or not understood)
//   confirm ──haan──▶ (discount?) ──▶ saving ──▶ done (bill)      confirm ──nahi──▶ correct ──tap──▶ thinking
//   The mic turns on only when asked (tap / wake word) and off at an ending phrase, a second tap, or 12 s of silence.
//
// Nothing is written until "haan". Offline commits are queued on the phone with their idempotency key.
import { useCallback, useRef, useState } from 'react';

import { ApiError, OfflineError } from '@/api/client';
import { api } from '@/api/endpoints';
import type { Choice, CommitResult, Draft, RateCard, SimulatedPayment, Spoken, StockAlert } from '@/api/types';
import { newIdempotencyKey } from '@/offline/ids';
import { enqueue } from '@/offline/queue';
import { hasCorrectionContent, localReply } from '@/voice/localReply';
import { type Utterance, useRecognizer } from '@/voice/recognizer';
import { say, stopSpeaking } from '@/voice/tts';
import { endsWithStopPhrase, stripStopPhrase } from '@/voice/endPhrases';
import { stopWakeWord } from '@/voice/wakeword';

export type Phase = 'idle' | 'listening' | 'thinking' | 'ask' | 'confirm' | 'correct' | 'saving' | 'done';
/** What the next utterance is for: a new entry, an answer to a question, haan/nahi, or a correction. */
type ListenMode = 'new' | 'ask' | 'confirm' | 'correct';
const modeFor = (p: Phase): ListenMode => (p === 'ask' || p === 'confirm' || p === 'correct' ? p : 'new');

/** Below this speech-to-text confidence: "Awaaz saaf nahi aayi" (spec §8). */
const MIN_STT_CONFIDENCE = 0.6;
/** "Itna hi?" rounds before going ahead with what was said. */
const MAX_MORE_ROUNDS = 4;
/** After "Itna hi?": silence this long means "that's all" (the first utterance still gets 15 s). */
const MORE_WAIT_MS = 6000;
/** Entries that can have more lines; questions, payments back, expenses etc. never ask "Itna hi?". */
const GROWS: ReadonlySet<string> = new Set(['log_sale', 'log_udhaar', 'log_restock']);

/** "Itna hi?" only for a list that may continue: an item entry with no payment said yet. */
function mayContinue(d: Draft): boolean {
  return GROWS.has(d.parsed.intent) && d.parsed.items.length > 0 && !d.parsed.payment_method && d.parsed.intent !== 'log_udhaar' && !d.pendingPayment;
}

/** Words that mean "that's all" after "Itna hi?" (anything left over is more content for the entry). */
const DONE_WORDS = new Set([
  'haan', 'haa', 'ha', 'han', 'haanji', 'ji', 'bas', 'itna', 'itnaa', 'hi', 'ho', 'gaya', 'theek', 'thik', 'hai', 'ok', 'okay',
  'yes', 'done', 'correct', 'sahi', 'nahi', 'nahin', 'no', 'that', "that's", 'all', 'enough', 'aur', 'kuch',
  'हाँ', 'हां', 'हा', 'हान', 'हाँजी', 'हांजी', 'जी', 'बस', 'इतना', 'ही', 'हो', 'गया', 'ठीक', 'है', 'ओके', 'सही', 'नहीं', 'नही', 'ना', 'और', 'कुछ', 'यस', 'डन',
]);
/** Sales and udhaar ask "Koi discount diya?" once before saving (not when the bank fixed the amount). */
function needsDiscountQuestion(d: Draft): boolean {
  return (d.parsed.intent === 'log_sale' || d.parsed.intent === 'log_udhaar') && !d.discountAsked && !d.pendingPayment && d.parsed.amount != null;
}

/** What's left after removing "that's all" words. Script-agnostic (\b doesn't work for Devanagari). */
const extraContent = (text: string) => {
  const rest = text.toLowerCase().split(/[\s,.!?।]+/).filter((w) => w && !DONE_WORDS.has(w));
  // A single short leftover with no number ("हम", "हू") is a mis-heard "haan", not a new item.
  if (rest.length === 1 && rest[0].length <= 2 && !/\d/.test(rest[0])) return '';
  return rest.join(' ');
};
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

const LINES = {
  unclear: { show: 'Awaaz saaf nahi aayi. Mic dabakar dobara boliye.', say: 'आवाज़ साफ़ नहीं आई। माइक दबाकर दोबारा बोलिए।', en: "I couldn't hear clearly. Hold the mic and say it again." },
  whatWrong: { show: 'Maaf kijiye. Kya galat hai? Mic dabakar sahi boliye — main yaad rakhunga.', say: 'माफ़ कीजिए। क्या गलत है? माइक दबाकर सही बोलिए, मैं याद रखूँगा।', en: "Sorry. What's wrong? Hold the mic and say the correction — I'll remember it." },
  notHeard: { show: 'Kuch sunai nahi diya. Mic dabakar boliye, aur "bas" bolkar khatam kijiye.', say: '', en: 'I couldn\'t hear anything. Tap the mic, speak, and say "done" to finish.' },
  offlineSaved: { show: 'Internet nahi hai. Entry phone mein rakh li, baad mein bhej dunga.', say: 'इंटरनेट नहीं है। एंट्री फ़ोन में रख ली, बाद में भेज दूँगा।', en: "No internet. I've kept the entry on the phone and will send it later." },
  offlineParse: { show: 'Internet nahi hai. Baad mein koshish kijiye ya type kijiye.', say: 'इंटरनेट नहीं है। बाद में कोशिश कीजिए।', en: 'No internet. Please try later or type it.' },
  cancelled: { show: 'Theek hai, chhod diya.', say: 'ठीक है, छोड़ दिया।', en: 'OK, cancelled.' },
  itnaHi: { show: 'Itna hi?', say: 'इतना ही?', en: 'Is that all?' },
  yesListening: { show: 'Haan, kahiye.', say: 'हाँ, कहिए।', en: 'Yes, tell me.' },
} satisfies Record<string, Spoken>;

export interface FlowState {
  phase: Phase;
  draft: Draft | null;
  /** What MunimJi heard last (final transcript). */
  heard: string;
  /** Current on-screen message (question, read-back, answer, result). */
  message: Spoken | null;
  alerts: StockAlert[];
  saved: CommitResult | null;
  /** UPI payment being described ("Rs 240 aaye, kis cheez ke liye?"). */
  pendingTxnId: string | null;
  failures: number;
  /** Prefilled text for tap-to-type after repeated failures (spec §8 "keep a draft"). */
  typedFallback: string;
}

const INITIAL: FlowState = { phase: 'idle', draft: null, heard: '', message: null, alerts: [], saved: null, pendingTxnId: null, failures: 0, typedFallback: '' };

export function useVoiceFlow() {
  const [state, setState] = useState<FlowState>(INITIAL);
  const ref = useRef(state);
  const recognizer = useRecognizer();
  // Read through a ref: the hook returns a new object each render, and callbacks must stay stable
  // (otherwise Home re-subscribes the background listener on every render and it restarts constantly).
  const rec = useRef(recognizer);
  rec.current = recognizer;

  const update = useCallback((patch: Partial<FlowState>) => {
    ref.current = { ...ref.current, ...patch };
    setState(ref.current);
  }, []);

  /** Kept for callers that still stop it; nothing listens in the background any more. */
  const stopWakeListening = useCallback(async () => {}, []);

  const speak = useCallback(async (m: Spoken) => {
    update({ message: m });
    await say(m);
  }, [update]);

  /**
   * After a pause: "Itna hi?" — up to 15 s for more ("aur ek packet maggi"), appended to the entry.
   * "haan"/"bas"/silence ends it.
   */
  const collectMore = useCallback(async (first: string, confidence: number | null): Promise<Utterance> => {
    let transcript = first;
    let conf = confidence;
    for (let round = 0; round < MAX_MORE_ROUNDS; round++) {
      await speak(LINES.itnaHi);
      update({ phase: 'listening', heard: transcript });
      const more = await rec.current.listen({ waitMs: MORE_WAIT_MS });
      const extra = extraContent(more.transcript);
      if (!extra) break;
      transcript = `${transcript}, ${extra}`;
      if (more.confidence !== null) conf = conf === null ? more.confidence : Math.min(conf, more.confidence);
    }
    return { transcript, confidence: conf };
  }, [speak, update]);

  // ------------------------------------------------------------------ presenting a draft

  /** Show + speak the draft's question or read-back, then listen for the owner's reply. */
  const present = useCallback(async (draft: Draft) => {
    update({ draft, failures: 0 });
    if (draft.question) {
      update({ phase: 'ask' });
      await speak(draft.question);
      // Answer with the buttons, or hold the mic and say it ("basmati", "190"). No automatic listening.
      if (draft.parsed.intent === 'unknown') update({ phase: 'idle', draft: null });
      return;
    }
    if (draft.readback) {
      update({ phase: 'confirm' });
      await speak(draft.readback);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [speak, update]);

  // ------------------------------------------------------------------ saving

  const commit = useCallback(async () => {
    const draft = ref.current.draft;
    if (!draft) return;
    // Before saving a sale: "Koi discount diya?" (once per entry; not for a bank-verified UPI amount).
    if (needsDiscountQuestion(draft)) {
      update({ phase: 'thinking' });
      try {
        return void (await present((await api.discountQuestion(draft)).draft));
      } catch (e) {
        if (!(e instanceof OfflineError)) throw e; // offline: save without asking (queued as said)
      }
    }
    update({ phase: 'saving' });
    const key = newIdempotencyKey();
    try {
      const res = await api.commit(draft, key);
      rec.current.cancel(); // entry finished: the mic is released
      update({ phase: 'done', saved: res, alerts: res.alerts, draft: null, pendingTxnId: null });
      await speak(res.message);
      if (res.learned) await speak(res.learned); // self-learning: tell the owner what was remembered
      for (const a of res.alerts) await say(a);
    } catch (e) {
      if (e instanceof OfflineError) {
        await enqueue(draft, key);
        update({ phase: 'done', draft: null, pendingTxnId: null, saved: null });
        await speak(LINES.offlineSaved);
      } else {
        update({ phase: 'idle' });
        await speak(e instanceof ApiError ? e.spoken : LINES.offlineParse);
      }
    }
  }, [speak, update]);

  /** After an answer: the discount question answered "nahi" saves right away; anything else is shown. */
  const settle = useCallback(async (prev: Draft, next: Draft) => {
    if (prev.awaiting === 'discount' && !next.question && !next.discount) {
      update({ draft: next });
      return void (await commit());
    }
    await present(next);
  }, [commit, present, update]);

  // ------------------------------------------------------------------ handling speech

  const handleText = useCallback(async (text: string, mode: ListenMode, collect = false) => {
    const s = ref.current;
    update({ phase: 'thinking', heard: text });
    try {
      if (mode === 'confirm' && s.draft) {
        const reply = await api.reply(text).then((r) => r.reply).catch(() => localReply(text));
        if (reply === 'yes') return void (await commit());
        if (reply === 'no' && !hasCorrectionContent(text)) {
          update({ phase: 'correct' });
          return void (await speak(LINES.whatWrong));
        }
        // "Nahi, 3 kilo" or anything else: apply it as a correction.
        return void (await settle(s.draft, (await api.followup(s.draft, text)).draft));
      }
      if ((mode === 'ask' || mode === 'correct') && s.draft) {
        return void (await settle(s.draft, (await api.followup(s.draft, text)).draft));
      }
      let res = await api.parse(text, { pendingTxnId: s.pendingTxnId });
      if (res.answer) {
        update({ phase: 'idle', draft: null });
        return void (await speak(res.answer));
      }
      // Understood first (≈20 ms): "Itna hi?" only if the list may continue ("2 kilo chawal" — not "…, cash").
      if (collect && mayContinue(res.draft)) {
        const full = await collectMore(text, null);
        if (full.transcript !== text) {
          update({ phase: 'thinking', heard: full.transcript });
          res = await api.parse(full.transcript, { pendingTxnId: s.pendingTxnId });
        }
      }
      await present(res.draft);
    } catch (e) {
      update({ phase: 'idle' });
      await speak(e instanceof OfflineError ? LINES.offlineParse : e instanceof ApiError ? e.spoken : LINES.offlineParse);
    }
  }, [collectMore, commit, settle, present, speak, update]);

  const onUtterance = useCallback(async (u: Utterance, mode: ListenMode) => {
    const unclear = !u.transcript.trim() || (u.confidence !== null && u.confidence < MIN_STT_CONFIDENCE);
    if (unclear) {
      const failures = ref.current.failures + 1;
      update({ failures, phase: mode === 'new' ? 'idle' : mode, typedFallback: u.transcript || ref.current.typedFallback });
      // Nothing heard (or unclear): say so once and stop listening. The mic never re-opens on its own;
      // tap it to try again. What was heard stays in the type box.
      if (u.transcript.trim()) await speak(LINES.unclear);
      if (mode === 'new') update({ phase: 'idle' });
      return;
    }
    update({ failures: 0, typedFallback: '' });
    await handleText(u.transcript, mode, mode === 'new');
  }, [handleText, speak, update]);

  const listenFor = useCallback(async (mode: ListenMode) => {
    await stopWakeListening();
    await stopWakeWord(); // the recogniser needs the microphone
    stopSpeaking();
    update({ phase: mode === 'new' ? 'listening' : mode });
    const u = await rec.current.listen();
    await onUtterance(u, mode);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [stopWakeListening, update]);

  // ------------------------------------------------------------------ public actions

  /** Typed input goes through exactly the same path as speech. */
  const submitTyped = useCallback((text: string) => {
    void stopWakeListening().then(() => handleText(text, modeFor(ref.current.phase)));
  }, [handleText, stopWakeListening]);

  const confirmYes = useCallback(() => void commit(), [commit]);

  const confirmNo = useCallback(async () => {
    update({ phase: 'correct' });
    await speak(LINES.whatWrong);
  }, [speak, update]);

  // ------------------------------------------------------------------ tap-to-talk (main mic + wake word)

  const session = useRef<{ mode: ListenMode; heard: Promise<Utterance> } | null>(null);

  /**
   * Mic button: tap once to start (MunimJi says "Haan, kahiye" for a new entry), then speak and end with
   * "bas" / "ho gaya" / "that's it"… — or tap again to stop. The ending phrase is cut off.
   */
  const toggleMic = useCallback(async () => {
    if (session.current) {
      rec.current.release(); // second tap: stop now, use what was said
      return;
    }
    const p = ref.current.phase;
    if (p === 'thinking' || p === 'saving' || p === 'listening') return;
    stopSpeaking();
    void stopWakeWord(); // Porcupine (if on) gives the mic to the recogniser
    const mode = modeFor(p);
    if (mode === 'new') await speak(LINES.yesListening);
    const heard = rec.current.listen({ until: endsWithStopPhrase });
    session.current = { mode, heard };
    update({ phase: mode === 'new' ? 'listening' : mode, message: null });
    const u = await heard;
    session.current = null;
    const text = stripStopPhrase(u.transcript);
    if (!text) {
      update({ phase: mode === 'new' ? 'idle' : mode, message: LINES.notHeard });
      return;
    }
    update({ failures: 0, typedFallback: '' });
    await handleText(text, mode);
  }, [handleText, speak, update]);

  /** Wake word "MunimJi" (Porcupine): exactly like a tap on the mic. */
  const start = useCallback(() => {
    if (!session.current) void toggleMic();
  }, [toggleMic]);

  const pick = useCallback(async (choice: Choice) => {
    const d = ref.current.draft;
    if (!d) return;
    update({ phase: 'thinking' });
    try {
      await settle(d, (await api.choice(d, choice)).draft);
    } catch (e) {
      update({ phase: 'ask' });
      await speak(e instanceof ApiError ? e.spoken : LINES.offlineParse);
    }
  }, [settle, speak, update]);

  /** Price typed on a cart line: used for this bill, saved as the item's rate on "haan"; total recalculated. */
  const setRate = useCallback(async (index: number, rate: number) => {
    const d = ref.current.draft;
    if (!d) return;
    rec.current.cancel();
    update({ phase: 'thinking' });
    try {
      await present((await api.setRate(d, index, rate)).draft);
    } catch (e) {
      update({ phase: 'confirm' });
      await speak(e instanceof ApiError ? e.spoken : LINES.offlineParse);
    }
  }, [present, speak, update]);

  /** ✕ on a cart line: remove it; the total is recomputed and the card read back again. */
  const removeItem = useCallback(async (index: number) => {
    const d = ref.current.draft;
    if (!d) return;
    await stopWakeListening();
    rec.current.cancel();
    update({ phase: 'thinking' });
    try {
      await present((await api.removeItem(d, index)).draft);
    } catch (e) {
      update({ phase: 'confirm' });
      await speak(e instanceof ApiError ? e.spoken : LINES.offlineParse);
    }
  }, [present, speak, stopWakeListening, update]);

  const cancel = useCallback(async () => {
    rec.current.cancel();
    update({ ...INITIAL, message: LINES.cancelled });
    await say(LINES.cancelled);
  }, [update]);

  /** "Simulate payment": announce it, then listen for what it was for. */
  const announcePayment = useCallback(async (p: SimulatedPayment) => {
    if (p.duplicate) {
      return void (await speak({ show: 'Ye payment pehle hi aa chuki hai — dobara nahi likhenge.', say: 'ये पेमेंट पहले ही आ चुकी है।', en: 'This payment was already received — it won’t be recorded twice.' }));
    }
    update({ pendingTxnId: p.payment.txnId, draft: null, saved: null, phase: 'idle' });
    await speak(p.prompt);
    void listenFor('new');
  }, [listenFor, speak, update]);

  /**
   * Daily rate check: read the card out, then "sab theek" confirms today's rates, or
   * "basmati 110, tukda 55" becomes a rate-update confirm card. Returns true when handled.
   */
  const checkRates = useCallback(async (card: RateCard): Promise<boolean> => {
    await speak(card.prompt);
    await stopWakeWord();
    update({ phase: 'listening', draft: null, saved: null });
    const u = await rec.current.listen();
    const text = u.transcript.trim();
    if (!text) {
      update({ phase: 'idle' });
      return false;
    }
    const reply = await api.reply(text).then((r) => r.reply).catch(() => localReply(text));
    if (reply === 'yes' && !hasCorrectionContent(text.replace(/sab|theek|thik|सब|ठीक/gi, ''))) {
      const res = await api.confirmRates();
      update({ phase: 'done' });
      await speak(res.message);
      return true;
    }
    await handleText(text, 'new');
    return true;
  }, [handleText, speak, update]);

  /** End of day (spec §7): "Aaj Rs 8,400 UPI aaya. Cash kitna aaya?" → listen → confirm the un-logged cash. */
  const closeDay = useCallback(async () => {
    try {
      await speak(await api.closingPrompt());
      await stopWakeWord();
      update({ phase: 'listening', draft: null, saved: null });
      const u = await rec.current.listen();
      update({ phase: 'thinking', heard: u.transcript });
      const res = await api.closing(u.transcript);
      await speak(res.message);
      if (res.draft) await present(res.draft);
      else update({ phase: 'idle' });
    } catch (e) {
      update({ phase: 'idle' });
      await speak(e instanceof ApiError ? e.spoken : LINES.offlineParse);
    }
  }, [present, speak, update]);

  return {
    state, partial: recognizer.partial, listening: recognizer.listening,
    start, toggleMic, submitTyped, confirmYes, confirmNo, pick, cancel, announcePayment, closeDay, speak,
    stopWakeListening, checkRates, removeItem, setRate,
  };
}
