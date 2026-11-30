// One function per backend endpoint (backend/src/http/mod.rs).
import { request } from './client';
import type {
  Bill, Choice, CommitResult, ItemEdit, LearningSummary, OtpSent, ShopProfile, SignedIn, RateCard, Dashboard, DeliveryChannel, Draft, Ledger, ParseResponse, Payment, Period,
  Reminder, SimulatedPayment, Spoken, StockAlert, StockRow, UdhaarRow,
} from './types';

export const api = {
  // sign in / account
  requestOtp: (phone: string) => request<OtpSent>('POST', '/auth/otp', { phone }),
  verifyOtp: (phone: string, code: string) => request<SignedIn>('POST', '/auth/verify', { phone, code }),
  logout: () => request<{ ok: boolean }>('POST', '/auth/logout', {}),
  me: () => request<{ phone: string; shopId: string; profile: ShopProfile | null }>('GET', '/me'),
  saveProfile: (p: Omit<ShopProfile, 'phone'>) => request<ShopProfile>('PUT', '/profile', p),

  // speech → draft (read-only)
  parse: (text: string, opts: { sttConfidence?: number | null; pendingTxnId?: string | null } = {}) =>
    request<ParseResponse>('POST', '/nlp/parse', { text, sttConfidence: opts.sttConfidence ?? null, pendingTxnId: opts.pendingTxnId ?? null }),
  followup: (draft: Draft, text: string) => request<{ draft: Draft }>('POST', '/nlp/followup', { draft, text }),
  choice: (draft: Draft, choice: Choice) => request<{ draft: Draft }>('POST', '/nlp/choice', { draft, choice }),
  discountQuestion: (draft: Draft) => request<{ draft: Draft }>('POST', '/nlp/discount-question', { draft }),
  setRate: (draft: Draft, index: number, rate: number) => request<{ draft: Draft }>('POST', '/nlp/set-rate', { draft, index, rate }),
  removeItem: (draft: Draft, index: number) => request<{ draft: Draft }>('POST', '/nlp/remove-item', { draft, index }),
  reply: (text: string) => request<{ reply: 'yes' | 'no' | 'other' }>('POST', '/nlp/reply', { text }),

  // writes (after "haan")
  commit: (draft: Draft, idempotencyKey: string) => request<CommitResult>('POST', '/entries', { draft, idempotencyKey }),
  reverse: (entryId: string, idempotencyKey: string) => request<CommitResult>('POST', `/entries/${entryId}/reverse`, { idempotencyKey }),
  saveRates: (rates: { item: string; rate: number }[]) => request<{ changed: number; message: Spoken }>('POST', '/rates/save', { rates }),
  learning: () => request<LearningSummary>('GET', '/learning'),
  forgetLesson: (id: string) => request<{ forgotten: boolean }>('DELETE', `/learning/${id}`),
  closingPrompt: () => request<Spoken>('GET', '/closing'),
  closing: (text: string) => request<{ draft: Draft | null; message: Spoken }>('POST', '/closing', { text }),

  // screens
  ledger: (period: Period) => request<Ledger>('GET', `/ledger?period=${period}`),
  dashboard: (period: Period) => request<Dashboard>('GET', `/dashboard?period=${period}`),
  udhaar: () => request<UdhaarRow[]>('GET', '/udhaar'),
  stock: () => request<StockRow[]>('GET', '/stock'),
  editItem: (item: string, edit: ItemEdit) => request<StockRow>('POST', `/stock/${encodeURIComponent(item)}/edit`, edit),
  stockAlerts: () => request<StockAlert[]>('GET', '/stock/alerts'),

  // reminders
  reminders: () => request<Reminder[]>('GET', '/reminders'),
  dueReminders: () => request<Reminder[]>('GET', '/reminders/due'),
  sendReminder: (id: string) => request<{ delivery: { status: string; text: string; to: string | null } }>('POST', `/reminders/${id}/send`, {}),
  dismissReminder: (id: string) => request<{ ok: boolean }>('POST', `/reminders/${id}/dismiss`, {}),

  // simulated UPI
  simulatePayment: (amount?: number, txnId?: string) => request<SimulatedPayment>('POST', '/payments/simulate', { amount, txnId }),
  pendingPayments: () => request<Payment[]>('GET', '/payments/pending'),

  // rates (daily card)
  rates: () => request<RateCard>('GET', '/rates'),
  confirmRates: () => request<{ ok: boolean; confirmed: number; message: Spoken }>('POST', '/rates/confirm', {}),

  // bills
  bills: (limit = 50) => request<Bill[]>('GET', `/bills?limit=${limit}`),
  bill: (no: string) => request<Bill>('GET', `/bills/${no}`),
  billReceipt: (no: string) => request<string>('GET', `/bills/${no}/receipt`, undefined, 'text'),
  billHtml: (no: string) => request<string>('GET', `/bills/${no}/html`, undefined, 'text'),
  deliverBill: (no: string, channel: DeliveryChannel, to?: string | null) =>
    request<{ delivery: { status: string }; message: string | null }>('POST', `/bills/${no}/deliver`, { channel, to: to ?? null }),

  // demo
  reset: () => request<{ ok: boolean; entries: number }>('POST', '/admin/reset', {}),
};
