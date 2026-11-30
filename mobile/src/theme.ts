// Visual tokens. Large type and big touch targets: one free hand, a busy counter.
export const colors = {
  // Blue → pastel blue: deep blue for actions, soft sky tones for surfaces.
  bg: '#EEF5FF', // pastel blue page
  card: '#FFFFFF',
  text: '#0F1B2D',
  muted: '#5B6B82',
  border: '#CFE0F5',
  primary: '#1D4ED8', // blue: the mic, primary actions
  primaryText: '#FFFFFF',
  // Meaning colours stay recognisable (paid = green, warning = amber, udhaar/danger = red), softened to fit.
  ok: '#15803D',
  okBg: '#E3F4EA',
  warn: '#B45309',
  warnBg: '#FFF3D6',
  danger: '#B91C1C',
  dangerBg: '#FDE6E6',
  upi: '#4338CA',
  cash: '#15803D',
  udhaar: '#B91C1C',
} as const;

export const space = { xs: 4, sm: 8, md: 12, lg: 16, xl: 24, xxl: 32 } as const;

export const font = {
  small: 14,
  body: 17,
  large: 21,
  title: 26,
  huge: 34,
} as const;

export const radius = { sm: 8, md: 14, lg: 22, pill: 999 } as const;

export const rupees = (n: number | null | undefined) => (n == null ? '—' : `₹${Number(n).toLocaleString('en-IN')}`);
