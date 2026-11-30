// Translate the app's own Hinglish text, backend messages and item names into the app language.
import type { Spoken } from '@/api/types';

import { itemEnglish } from './itemNames';
import type { Lang } from './langs';
import { PATTERNS, PHRASES } from './phrases';
import { WORDS } from './words';

/** Hinglish → Devanagari word by word (fallback for Hindi when a phrase isn't in the table). */
export function toDevanagari(text: string): string {
  return text.replace(/[A-Za-z][A-Za-z']*/g, (word) => WORDS[word.toLowerCase()] ?? word);
}

/** One value inside a pattern ("kilo" → "kg"/"किलो"); other values (names, numbers) unchanged. */
function value(v: string, lang: 'en' | 'hi'): string {
  const p = PHRASES[v];
  return p ? p[lang] : v;
}

/** The app's own text (written in Hinglish) in `lang`. */
export function translate(text: string, lang: Lang): string {
  if (lang === 'hinglish' || !text) return text;
  const exact = PHRASES[text] ?? PHRASES[text.trim()];
  if (exact) return exact[lang];
  for (const [re, tr] of PATTERNS) {
    const m = re.exec(text);
    if (m) return tr[lang].replace(/\$(\d)/g, (_, i: string) => value(m[Number(i)] ?? '', lang));
  }
  return lang === 'hi' ? toDevanagari(text) : text;
}

/** A backend message in `lang` (falls back to Hinglish when it has no English version). */
export function message(m: Pick<Spoken, 'show' | 'say'> & { en?: string | null } | null | undefined, lang: Lang): string {
  if (!m) return '';
  if (lang === 'en') return m.en || m.show;
  if (lang === 'hi') return m.say || toDevanagari(m.show);
  return m.show;
}

/** An item name in `lang`: English words, its saved Hindi name, or as saved. */
export function itemName(name: string, nameHi: string | null | undefined, lang: Lang): string {
  if (lang === 'en') return itemEnglish(name);
  if (lang === 'hi') return nameHi || toDevanagari(name);
  return name;
}
