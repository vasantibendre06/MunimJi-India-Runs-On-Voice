// Minimal ESC/POS encoder for 58 mm thermal printers. The backend already lays the receipt out in
// 32 columns (GET /api/bills/{no}/receipt); this only adds printer commands around that text.
// Text is ASCII (Hinglish) on purpose: most cheap printers have no Devanagari font.

const ESC = 0x1b;
const GS = 0x1d;

const INIT = [ESC, 0x40]; // reset printer
const ALIGN_LEFT = [ESC, 0x61, 0x00];
const BOLD_ON = [ESC, 0x45, 0x01];
const BOLD_OFF = [ESC, 0x45, 0x00];
const FEED_AND_CUT = [ESC, 0x64, 0x04, GS, 0x56, 0x42, 0x00]; // feed 4 lines, partial cut (ignored if no cutter)

/** Replace anything a basic code page can't print. */
function toAscii(text: string): number[] {
  const out: number[] = [];
  for (const ch of text) {
    const c = ch.codePointAt(0) ?? 63;
    out.push(c === 0x0a || (c >= 0x20 && c < 0x7f) ? c : 0x3f); // '?' for non-ASCII
  }
  return out;
}

/** Bytes for one receipt. Lines containing TOTAL / KUL BAAKI / status are printed bold. */
export function encodeReceipt(receipt: string): Uint8Array {
  const bytes: number[] = [...INIT, ...ALIGN_LEFT];
  for (const line of receipt.split('\n')) {
    const strong = /TOTAL|KUL BAAKI|PAID|NOT PAID|CANCELLED/.test(line);
    if (strong) bytes.push(...BOLD_ON);
    bytes.push(...toAscii(line), 0x0a);
    if (strong) bytes.push(...BOLD_OFF);
  }
  bytes.push(...FEED_AND_CUT);
  return Uint8Array.from(bytes);
}

/** Split into chunks small enough for one BLE write (most printers accept ≤ 180 bytes; 100 is safe). */
export function chunk(bytes: Uint8Array, size = 100): Uint8Array[] {
  const parts: Uint8Array[] = [];
  for (let i = 0; i < bytes.length; i += size) parts.push(bytes.slice(i, i + size));
  return parts;
}

/** Base64 for react-native-ble-plx writes (no Buffer in React Native). */
export function toBase64(bytes: Uint8Array): string {
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  let out = '';
  for (let i = 0; i < bytes.length; i += 3) {
    const [a, b = 0, c = 0] = [bytes[i]!, bytes[i + 1], bytes[i + 2]];
    const n = (a << 16) | (b << 8) | c;
    out += alphabet[(n >> 18) & 63]! + alphabet[(n >> 12) & 63]!;
    out += i + 1 < bytes.length ? alphabet[(n >> 6) & 63]! : '=';
    out += i + 2 < bytes.length ? alphabet[n & 63]! : '=';
  }
  return out;
}
