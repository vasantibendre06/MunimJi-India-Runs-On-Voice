// App languages. Hinglish = the app's original text (Hindi in English letters).
export type Lang = 'hinglish' | 'en' | 'hi';

export const LANGS: { id: Lang; label: string; sample: string }[] = [
  { id: 'en', label: 'English', sample: 'Yes, tell me' },
  { id: 'hi', label: 'हिंदी', sample: 'हाँ, कहिए' },
  { id: 'hinglish', label: 'Hinglish', sample: 'Haan, kahiye' },
];
