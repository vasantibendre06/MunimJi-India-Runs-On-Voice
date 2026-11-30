// "I'm done speaking" phrases: saying one at the END of an utterance stops the mic, and the phrase is
// cut off before the sentence is understood. Latin and Devanagari spellings, because the phone's Hindi
// recogniser writes Marathi, Gujarati, Bengali, Punjabi and South Indian words in Devanagari too.
// Not "khatam" alone: "tel khatam" (oil finished) is shop content, not "stop".
const PHRASES = [
  // Hindi / Hinglish
  'bas itna hi', 'bas itna', 'itna hi', 'bas ho gaya', 'ho gaya', 'ho gya', 'bas karo', 'khatam karo', 'bas',
  'बस इतना ही', 'बस इतना', 'इतना ही', 'बस हो गया', 'हो गया', 'बस करो', 'ख़त्म करो', 'खत्म करो', 'बस',
  // English
  "that's it", 'thats it', "that's all", 'thats all', 'that is it', 'done', 'finish', 'finished', 'stop', 'over',
  'दैट्स इट', 'दैट इज इट', 'डन', 'फिनिश', 'स्टॉप', 'ओवर',
  // Marathi
  'bas zala', 'zala', 'jhala', 'itkach', 'sampla', 'बस झालं', 'बस झाला', 'झालं', 'झाला', 'इतकंच', 'संपलं',
  // Gujarati
  'bas thai gayu', 'thai gayu', 'thai gayo', 'puru', 'बस थई गयु', 'थई गयु', 'थई गयो', 'पूरु', 'બસ', 'થઈ ગયું',
  // Bengali
  'hoye geche', 'hoye gelo', 'shesh', 'होये गेछे', 'हये गेछे', 'शेष', 'হয়ে গেছে', 'শেষ',
  // Punjabi
  'mukk gaya', 'mukk gya', 'मुक्क गया', 'मुक गया', 'ਬੱਸ', 'ਹੋ ਗਿਆ',
  // Tamil / Telugu / Kannada / Malayalam
  'podhum', 'pothum', 'aipoyindi', 'saaku', 'saku', 'mathi', 'पोदुम', 'पोथुम', 'अयिपोयिंदि', 'साकु', 'मति',
];

const normalise = (s: string) => s.toLowerCase().replace(/[’']/g, "'").replace(/[,.!?।|]+/g, ' ').replace(/\s+/g, ' ').trim();

// Longest first, so "bas itna hi" is removed whole, not just "hi".
const SORTED = [...new Set(PHRASES.map(normalise))].sort((a, b) => b.length - a.length);

/** The ending phrase the text ends with, if any. */
function trailing(text: string): string | null {
  const t = normalise(text);
  return SORTED.find((p) => t === p || t.endsWith(` ${p}`)) ?? null;
}

/** True when the owner has said an ending phrase at the end ("do kilo chawal, bas"). */
export function endsWithStopPhrase(text: string): boolean {
  return trailing(text) !== null;
}

/** The sentence without its ending phrase(s): "do kilo chawal, bas itna hi" → "do kilo chawal". */
export function stripStopPhrase(text: string): string {
  let t = normalise(text);
  for (let p = trailing(t); p; p = trailing(t)) {
    t = t === p ? '' : t.slice(0, t.length - p.length).trim();
  }
  return t;
}
