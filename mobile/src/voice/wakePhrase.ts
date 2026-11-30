// Spotting the wake words in a transcript: "MunimJi" (मुनीम जी, munim ji, muneem ji…) or
// "Khata likh lo". Returns what was said after them, so "MunimJi, do kilo chawal" is one step.
const WAKE = [
  /m[uoa]n+[ie]+m\s*(j[ie]+|g|ji)/i, // munimji, munim ji, muneem jee, monim ji, munim g
  /म[ुू]?न्?न?[ीि]म\s*ज[ीि]/, // मुनीम जी, मुनिमजी, मनीम जी, मुन्नीम जी
  /मुनीम|मुनिम/, // just "मुनीम" (the recogniser sometimes drops जी)
  /kh?aata\s+likh\s+lo|khata\s+likh\s+lo/i,
  /खाता\s+लिख\s+लो/,
];

export interface WakeHit {
  /** Text after the wake words ("" if only the wake word was said). */
  rest: string;
}

export function findWakePhrase(transcript: string): WakeHit | null {
  for (const re of WAKE) {
    const m = re.exec(transcript);
    if (m) {
      const rest = transcript.slice(m.index + m[0].length).replace(/^[\s,.!?।]+/, '').trim();
      return { rest };
    }
  }
  return null;
}
