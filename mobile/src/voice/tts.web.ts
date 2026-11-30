// Web build of tts.ts (same exports), using the browser's speechSynthesis directly.
// Chrome loads its voice list asynchronously (empty at first), so we wait for it, then:
//  - a Hindi voice exists (e.g. macOS "Lekha") → speak the Devanagari `say` text;
//  - otherwise → speak the Hinglish `show` text with an (Indian-)English voice. Without this, an
//    English voice skips Devanagari and reads only "?" aloud as "question mark".
import type { Spoken } from '@/api/types';
import { getLang } from '@/i18n/current';

const RATE = 0.9;

function loadVoices(): Promise<SpeechSynthesisVoice[]> {
  const synth = window.speechSynthesis;
  const now = synth.getVoices();
  if (now.length > 0) return Promise.resolve(now);
  return new Promise((resolve) => {
    const done = () => resolve(synth.getVoices());
    synth.addEventListener('voiceschanged', done, { once: true });
    setTimeout(done, 1500); // some browsers never fire the event
  });
}

async function pickVoice(): Promise<{ voice: SpeechSynthesisVoice | null; hindi: boolean }> {
  const voices = await loadVoices();
  const hindi = voices.find((v) => v.lang.toLowerCase().startsWith('hi'));
  if (hindi) return { voice: hindi, hindi: true };
  const english =
    voices.find((v) => v.lang.toLowerCase().replace('_', '-') === 'en-in') ??
    voices.find((v) => v.lang.toLowerCase().startsWith('en')) ??
    null;
  return { voice: english, hindi: false };
}

/** Hinglish screen text for an English voice: "Rs 240" → "240 rupaye", no symbols it would spell out. */
function forEnglishVoice(text: string): string {
  return text
    .replace(/(?:Rs|₹)\s?([\d,]+)/g, '$1 rupaye')
    .replace(/[()"•]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

export async function say(message: Spoken | string): Promise<void> {
  if (typeof window === 'undefined' || !window.speechSynthesis) return;
  const english = getLang() === 'en';
  const picked = await pickVoice();
  // English app language: the English message with an English voice.
  const voice = english ? (window.speechSynthesis.getVoices().find((v) => v.lang.toLowerCase().replace('_', '-') === 'en-in') ?? window.speechSynthesis.getVoices().find((v) => v.lang.toLowerCase().startsWith('en')) ?? null) : picked.voice;
  const hindi = !english && picked.hindi;
  const text = typeof message === 'string' ? message : english ? forEnglishVoice(message.en || message.show).replace(/ rupaye\b/g, ' rupees') : hindi ? message.say : forEnglishVoice(message.show);
  if (!text) return;
  window.speechSynthesis.cancel();
  return new Promise((resolve) => {
    const u = new SpeechSynthesisUtterance(text);
    u.rate = RATE;
    if (voice) {
      u.voice = voice;
      u.lang = voice.lang;
    } else {
      u.lang = hindi ? 'hi-IN' : 'en-IN';
    }
    u.onend = () => resolve();
    u.onerror = () => resolve();
    window.speechSynthesis.speak(u);
  });
}

export function stopSpeaking(): void {
  if (typeof window !== 'undefined') window.speechSynthesis?.cancel();
}

export async function voiceInfo(): Promise<string> {
  const { voice, hindi } = await pickVoice();
  return hindi ? `Hindi voice: ${voice?.name}` : `Hindi voice nahi mili — Hinglish mein bol raha hoon (${voice?.name ?? 'default'})`;
}
