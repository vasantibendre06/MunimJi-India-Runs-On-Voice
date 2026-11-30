// Types mirroring the backend JSON (backend/src/**). Keep in sync with SKILLS.md §5.12.

export type Unit = 'kg' | 'g' | 'l' | 'ml' | 'pcs' | 'pack' | 'dozen';
export type PaymentMethod = 'upi' | 'cash';
export type Period = 'today' | 'week' | 'month';
export type Intent =
  | 'log_sale' | 'log_expense' | 'log_udhaar' | 'settle_udhaar' | 'log_restock'
  | 'set_stock' | 'set_reminder' | 'query' | 'correct_last' | 'set_rate' | 'unknown';

/** Screen text (Hinglish) + speech text (Devanagari). */
export interface Spoken {
  show: string;
  say: string;
  /** English version (app language English). */
  en?: string | null;
}

/** Spec §5 schema (snake_case, as the backend sends it). */
export interface ParsedUtterance {
  intent: Intent;
  payment_method: PaymentMethod | null;
  amount: number | null;
  items: { name: string; quantity: number | null; unit: Unit | null; rate?: number | null }[];
  customer: { id: string | null; name_spoken: string | null } | null;
  supplier: string | null;
  reminder: { remind_on: string | null; stock_below: number | null; item: string | null; customer_id: string | null } | null;
  query: { metric: 'top_items' | 'sales' | 'udhaar_total' | 'stock'; period: Period } | null;
  source: 'upi_verified' | 'owner_entered';
  confidence: number;
  needs_confirmation: boolean;
  confirmation_question: string | null;
}

export type Choice =
  | { kind: 'customer'; id: string; label: string }
  | { kind: 'customer_new'; name: string; label: string }
  | { kind: 'item'; for: string; item: string; label: string }
  | { kind: 'item_new'; for: string; item: string; label: string }
  | { kind: 'variant'; for: string; item: string; label: string }
  | { kind: 'amount'; value: number; label: string }
  | { kind: 'intent'; intent: Intent; label: string }
  /** "Koi discount diya?" → "Nahi" (value 0). */
  | { kind: 'discount'; value: number; label: string };

/** Opaque to the app except for what it displays; always sent back unchanged. */
export interface Draft {
  parsed: ParsedUtterance;
  transcript: string;
  items: {
    name: string; nameHi: string | null; quantity: number | null; unit: Unit | null; known: boolean;
    stockUnit?: Unit | null; rate?: number | null; rateIsNew?: boolean; dozen?: boolean; variants?: { item: string; nameHi: string | null }[];
  }[];
  rateTotal?: number | null;
  /** Discount given (₹), asked before saving a sale. */
  discount?: number | null;
  /** The discount question was already asked for this entry. */
  discountAsked?: boolean;
  spokenAmount?: number | null;
  customer: { id: string | null; display: string; displayHi: string | null } | null;
  note: string | null;
  pendingPayment: { txnId: string; amount: number } | null;
  awaiting: string | null;
  choices: Choice[];
  question: Spoken | null;
  readback: Spoken | null;
  [key: string]: unknown;
}

export interface ParseResponse {
  draft: Draft;
  answer: (Spoken & { data: unknown }) | null;
}

export interface StockAlert extends Spoken {
  item: string;
}

export interface CommitResult {
  status: 'saved' | 'duplicate';
  entryId: string | null;
  billNo: string | null;
  message: Spoken;
  alerts: StockAlert[];
  /** What MunimJi learned from the owner's corrections ("Seekh liya: …"). */
  learned?: Spoken | null;
}

/** Self-learning: one confirmed entry where the first guess needed a correction. */
export interface Lesson {
  id: string;
  at: string;
  transcript: string;
  guessedIntent: string;
  finalIntent: string;
  firstTryCorrect: boolean;
  intentExample: boolean;
  itemAliases: [string, string][];
  customerAlias: [string, string] | null;
  fixes: string[];
}

export interface LearningSummary {
  lessons: number;
  learnedSentences: number;
  learnedWords: number;
  /** Share of confirmed entries MunimJi got fully right the first time (0..1). */
  firstTryRate: number | null;
  byDay: { day: string; entries: number; firstTryCorrect: number }[];
  recent: Lesson[];
}

export interface Payment {
  txnId: string;
  amount: number;
  payerVpa: string | null;
  status: 'pending' | 'tagged';
  entryId: string | null;
  createdAt: string;
}

export interface SimulatedPayment {
  payment: Payment;
  duplicate: boolean;
  prompt: Spoken;
}

export interface EntryItem {
  name: string;
  quantity: number | null;
  unit: Unit | null;
  rate?: number | null;
  lineTotal?: number | null;
}

export interface Entry {
  id: string;
  type: 'sale' | 'expense' | 'restock' | 'settlement' | 'reversal';
  paymentMethod: PaymentMethod | null;
  amount: number | null;
  creditStatus: 'paid' | 'credit' | null;
  customerId: string | null;
  customerName?: string | null;
  supplier: string | null;
  source: 'upi_verified' | 'owner_entered';
  reversedBy: string | null;
  reverses: string | null;
  note: string | null;
  items: EntryItem[];
  billNo: string | null;
  createdAt: string;
}

export interface SalesSummary {
  total: number;
  upi: number;
  cash: number;
  udhaar: number;
  count: number;
}

export interface Ledger {
  period: Period;
  rows: Entry[];
  totals: { sales: SalesSummary; expenses: number; settlements: number };
}

export interface Bucket {
  key: number;
  count: number;
  total: number;
}

export interface Dashboard {
  period: Period;
  sales: SalesSummary;
  expenses: number;
  settlements: number;
  topItems: { item: string; times: number; quantity: number; unit: Unit | null }[];
  busyHours: Bucket[];
  busyDays: Bucket[];
  daily: ({ day: string } & SalesSummary)[];
  udhaarTotal: number;
  udhaar: { id: string; name: string; balance: number }[];
}

export interface UdhaarRow {
  id: string;
  name: string;
  nameHi: string | null;
  phone: string | null;
  balance: number;
  lastCredit: string | null;
  lastPayment: string | null;
}

export interface StockRow {
  item: string;
  nameHi: string | null;
  quantity: number;
  unit: Unit;
  avgDailyUse: number;
  usualPrice: number | null;
  daysLeft: number | null;
  watched: boolean;
  stockBelow: number | null;
  low: boolean;
  /** Selling rate per `unit`. */
  rate?: number | null;
  aliases?: string[];
}

/** Stock screen edit: only the fields being changed. */
export interface ItemEdit {
  name?: string;
  nameHi?: string;
  unit?: Unit;
  rate?: number;
}

export interface Reminder {
  id: string;
  kind: 'udhaar' | 'stock';
  remindOn: string | null;
  item: string | null;
  amount: number | null;
  status: 'pending' | 'sent' | 'dismissed';
  customer: { id: string; name: string; nameHi: string | null; phone: string | null } | null;
  balance: number | null;
  prompt: Spoken | null;
  draft: { hi: string; latin: string } | null;
}

export type BillStatus = 'paid_upi' | 'paid_cash' | 'udhaar' | 'cancelled';
export type DeliveryChannel = 'print' | 'whatsapp' | 'sms' | 'pdf';

export interface Bill {
  billNo: string;
  entryId: string;
  status: BillStatus;
  customerName: string | null;
  customerPhone: string | null;
  items: EntryItem[];
  subtotal?: number | null;
  adjustment?: number | null;
  total: number;
  previousBalance: number | null;
  totalOwed: number | null;
  createdAt: string;
  deliveries: { channel: DeliveryChannel; to: string | null; status: string; at: string }[];
}

export interface ApiErrorBody {
  error: { code: string; message: string; spoken: Spoken };
}

export interface RateRow {
  item: string;
  nameHi: string | null;
  family: string | null;
  variant: string | null;
  unit: Unit;
  rate: number | null;
  rateOn: string | null;
  checkedToday: boolean;
}

export interface RateCard {
  today: string;
  needsCheck: boolean;
  items: RateRow[];
  prompt: Spoken;
}

// ---- sign in & shop profile
export type ShopType = 'kirana' | 'fancy_gifts' | 'books' | 'stationery' | 'pharmacy' | 'dairy' | 'bakery' | 'fruits_vegetables' | 'hardware' | 'other';

export interface ShopProfile {
  ownerName: string;
  shopName: string;
  address: string;
  locality: string;
  shopType: ShopType;
  phone: string;
}

export interface OtpSent {
  phone: string;
  expiresIn: number;
  /** Demo mode only (no SMS yet): the code to show on screen. */
  devCode: string | null;
}

export interface SignedIn {
  token: string;
  shopId: string;
  phone: string;
  newShop: boolean;
  profile: ShopProfile | null;
}
