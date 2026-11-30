// Text-to-speech, rate 0.9 (spec §2), in the app language:
//   English  → the message's English version, Indian-English voice;
//   Hindi / Hinglish → the Devanagari `say` text, Hindi voice.
// Without a Hindi voice an English voice can't read Devanagari (it reads only "?" as "question mark"),
// so the Hinglish `show` text is spoken with an English voice instead.
import * as Speech from 'expo-speech';

import type { Spoken } from '@/api/types';
import { getLang } from '@/i18n/current';

const RATE = 0.9;

interface Voices {
  hindi?: string;
  hasHindi: boolean;
  english?: string;
}

let voices: Promise<Voices> | null = null;

function pickVoices(): Promise<Voices> {
  voices ??= Speech.getAvailableVoicesAsync()
    .then((list) => {
      const hindi = list.find((v) => v.language.toLowerCase().startsWith('hi'));
      const english = list.find((v) => v.language.toLowerCase().replace('_', '-') === 'en-in') ?? list.find((v) => v.language.toLowerCase().startsWith('en'));
      // Android usually has a Hindi voice even when it doesn't list voices.
      return { hindi: hindi?.identifier, hasHindi: !!hindi || list.length === 0, english: english?.identifier };
    })
    .catch(() => ({ hasHindi: true }));
  return voices;
}

/** Make Hinglish/English screen text pleasant for an English voice: "Rs 240" → "240 rupees". */
function forEnglishVoice(text: string, rupeeWord: string): string {
  return text
    .replace(/(?:Rs|₹)\s?([\d,]+)/g, `$1 ${rupeeWord}`)
    .replace(/[()"]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

/** Speak and resolve when finished (or failed), so the caller can start listening afterwards. */
export async function say(message: Spoken | string): Promise<void> {
  const v = await pickVoices();
  const english = getLang() === 'en';
  let text: string;
  let language: string;
  let voice: string | undefined;
  if (typeof message === 'string') {
    text = message;
    language = english ? 'en-IN' : 'hi-IN';
    voice = english ? v.english : v.hindi;
  } else if (english) {
    text = forEnglishVoice(message.en || message.show, 'rupees');
    language = 'en-IN';
    voice = v.english;
  } else if (v.hasHindi) {
    text = message.say;
    language = 'hi-IN';
    voice = v.hindi;
  } else {
    text = forEnglishVoice(message.show, 'rupaye');
    language = 'en-IN';
    voice = v.english;
  }
  if (!text) return;
  await Speech.stop();
  return new Promise((resolve) => {
    Speech.speak(text, { language, rate: RATE, voice, onDone: () => resolve(), onError: () => resolve(), onStopped: () => resolve() });
  });
}

export function stopSpeaking(): void {
  void Speech.stop();
}

/** For Settings: which voice MunimJi is using. */
export async function voiceInfo(): Promise<string> {
  const v = await pickVoices();
  if (getLang() === 'en') return v.english ? 'English voice' : 'Default voice';
  return v.hasHindi ? 'Hindi voice' : 'Hindi voice nahi mili — Hinglish (English voice) mein bol raha hoon';
}
