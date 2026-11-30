// Offline fallback for "haan" / "nahi" when the server can't be reached. The server's
// /api/nlp/reply is the source of truth; this only covers the common words.
const YES = /\b(haan|haa|ha|han|ji|sahi|theek|thik|ok|okay|bilkul|bhej|bhejo|likho|likh do|yes|correct|right|done)\b|हाँ|हां|हा|सही|ठीक|ओके|बिलकुल|भेज|करेक्ट|यस/i;
// Checked first: "not correct" / "sahi nahi" is a no.
const NO = /\b(nahi|nahin|na|galat|mat|no|not|wrong|incorrect)\b|नहीं|नही|ना|गलत|मत|नो|नॉट|रॉन्ग/i;

export function localReply(text: string): 'yes' | 'no' | 'other' {
  if (NO.test(text)) return 'no';
  if (YES.test(text)) return 'yes';
  return 'other';
}

/** "nahi" alone vs "nahi, 3 kilo" (a correction to apply directly). */
export function hasCorrectionContent(text: string): boolean {
  return text.replace(NO, '').replace(/[,.!?।\s]/g, '').length > 0;
}
