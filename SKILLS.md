# MunimJi — Skills & Architecture Reference

Living reference for humans and AI agents working on MunimJi. Every module is described as a
**skill**: what it does, where it lives, its inputs/outputs, and how to extend it.
Update this file in the same change as the code it describes.

> Status: ✅ built · 🚧 in progress · ⏳ planned

---

## 1. Product in one paragraph

MunimJi is a voice-first shop assistant for solo shop owners in India. The owner speaks Hindi /
Hinglish ("Do kilo chawal aur tel, Sharma ji ka"); the app turns it into a structured entry, reads
it back, and saves it only after "haan". It tracks UPI/cash sales, udhaar (credit), stock and
reminders, and answers questions ("Is hafte sabse zyada kya bika?") from recorded data.
Source brief: `~/Hackathon/{idea,impact,prompt}_readme.md`.

## 2. Ground rules (do not break)

1. **The NLP layer only converts speech to structure.** It never computes totals or balances.
2. **All numbers come from code** (`services::calc`) over stored entries, never from a model.
3. **Unspoken = `null`, never guessed.** A missing required field becomes one short question.
4. **Nothing is written before "haan".** Parsing is read-only; `LedgerService::commit` is the only write path.
5. **Entries are never deleted.** A correction adds a `reversal` entry and marks the original.
6. **Every write is idempotent.** Same idempotency key or same UPI `txnId` → no second write.
7. **No paid AI calls per utterance.** The intent model runs locally on our own server.

## 3. Stack

| Layer | Choice | Status |
|---|---|---|
| Mobile app | React Native + Expo, TypeScript, Android first (iOS later, same code) | ⏳ |
| Wake word | Picovoice Porcupine, **"MunimJi"** (on device) | ⏳ |
| Speech-to-text / TTS | Phone's native recogniser (`hi-IN`), native TTS at rate 0.9 | ⏳ |
| Backend | **Rust** (edition 2024): axum 0.8, tokio | ✅ |
| Database | DynamoDB single-table (DynamoDB Local in dev, AWS `ap-south-1` later) | ✅ |
| NLP | Local `multilingual-e5-base` (int8 ONNX via `ort`) + HF `tokenizers`; temperature-weighted k-NN intent on delexicalised text | ✅ (accuracy work ongoing) |
| Validation | serde (shape) + `validate()` (values) | ✅ |

Why Rust: RAM. The model dominates memory either way (same ONNX runtime); Rust removes the ~60–80 MB
Node runtime and keeps us on one efficient language as the product grows. The earlier TypeScript
backend (same design, 12 passing tests) is archived in `_old/ts-backend/` (not committed).

## 4. Repository layout

```
backend/                         Rust crate `munimji`
  Cargo.toml
  src/
    lib.rs  main.rs  config.rs  error.rs
    domain/        records.rs (Customer, Entry, StockItem, Reminder, Payment, enums), spoken.rs
    db/            client.rs keys.rs table.rs seed/{customers,items,history}.rs
    repositories/  base.rs transaction.rs customers.rs entries.rs stock.rs reminders.rs payments.rs
    services/      ledger.rs stock.rs udhaar.rs calc.rs reports.rs answers.rs reminders.rs payments.rs
    nlp/           vocab/ normalizer/ resolver/ slots/ intent/ extract delexicalize questions readback pipeline followup
    validation/    parsed.rs (spec §5 schema) commit.rs
    http/          mod.rs (router) state.rs routes/{nlp,entries,views,reminders,payments,bills,admin}.rs
    utils/         time.rs ids.rs units.rs format.rs random.rs
    bin/           create_table.rs seed.rs eval_intent.rs eval_bulk/ parse_one.rs
  tests/           common/mod.rs services.rs (15 integration tests)
  scripts/         download-model.sh smoke.py
  build.rs         macOS: links clang runtime needed by prebuilt ONNX Runtime
  models/          multilingual-e5-small/{model.onnx, tokenizer.json}  (gitignored; scripts/download-model.sh)
  .dynamodb/       DynamoDB Local jar (gitignored)
mobile/            Expo app (⏳)
SKILLS.md          this file
```

Dependency direction: `http → services → repositories → db`. `nlp` is used by services/http only.
`domain`, `utils`, `validation` are leaf modules usable everywhere. Nothing imports upwards.

---

## 5. Skills

### 5.1 Configuration ✅ — `src/config.rs`
`Config::from_env()` reads env once (and `.env` via dotenvy).

| Var | Default | Meaning |
|---|---|---|
| `PORT` | 4000 | HTTP port |
| `SHOP_ID` / `SHOP_NAME` | demo / Shubh Kirana Store | partition + name used in reminder drafts |
| `DYNAMO_ENDPOINT` | `http://localhost:8000` | DynamoDB Local; **set to empty for real AWS** |
| `AWS_REGION` / `DYNAMO_TABLE` | ap-south-1 / munimji | |
| `MODEL_DIR` | `backend/models/multilingual-e5-base` | `model.onnx` + `tokenizer.json` (`scripts/download-model.sh [base|small]`) |

### 5.2 Data model ✅ — `src/db/keys.rs`, `src/db/table.rs`, `src/domain/records.rs`
Table `munimji`, on-demand billing, keys `PK`/`SK`, one GSI `GSI1`.

| PK | SK | Record | Notes |
|---|---|---|---|
| `SHOP#<shop>` | `CUSTOMER#<id>` | Customer | name, nameHi (speech), phone |
| `SHOP#<shop>` | `ITEM#<item>` | StockItem | quantity, unit, avgDailyUse (14-day), usualPrice, aliases |
| `SHOP#<shop>` | `ENTRY#<entryId>` | Entry | items embedded; id = IST `yyyymmddThhmmss`+ms+seq+`-rand` → SK sorts by time |
| `SHOP#<shop>` | `IDEMP#<key>` | guard | conditional put; duplicate → whole transaction fails |
| `SHOP#<shop>` | `REMINDER#<id>` | Reminder | `udhaar` (date) or `stock` (watched item) |
| `SHOP#<shop>` | `PAYMENT#<txnId>` | Payment | simulated UPI inbox: pending → tagged |
| GSI1 `SHOP#<shop>#CUST#<id>` | `ENTRY#<entryId>` | Entry | a customer's ledger → udhaar balance |

- Spec §6 mapping: `entries` + `entry_items` → one Entry with `items[]`; attributes camelCase.
- Access patterns: period = one `SK BETWEEN` query; customer = one GSI1 query; others = `begins_with`.
- DynamoDB has no SUM/GROUP BY, so `services::calc` sums queried entries in Rust.

### 5.3 Repositories ✅ — `src/repositories/`
- The **only** code issuing DynamoDB calls. `Repos::new(client, table, shop_id)`.
- Reads: async methods (`by_id`, `all`, `between`, `for_customer`, `latest_active`, …).
- Writes: return `WriteOp` (`put_op`, `add_quantity_op`, `mark_tagged_op`, `idempotency_op`, …);
  `repos.commit(ops)` → one `TransactWriteItems` (all-or-nothing, ≤100 ops).
- `TxError::ConditionFailed(indexes)` tells services which condition failed (index 0 = duplicate).
- Extend: new `<name>.rs` with `pub struct <Name>Repo(RepoCtx)`, register in `mod.rs`, add a key prefix in `db/keys.rs` and a row above.

### 5.4 Utilities ✅ — `src/utils/`
| File | Exports |
|---|---|
| `time.rs` | IST `ist_timestamp`, `ist_day`, `add_days`, `weekday_of`, `next_day_of_month`, `Period`, `period_range` |
| `ids.rs` | `entry_id`, `entry_id_lower_bound`, `reminder_id`, `customer_id`, `txn_id` |
| `units.rs` | `to_stock_unit` (g↔kg, ml↔l) |
| `format.rs` | `rupees` ("Rs 8,400", Indian grouping), `rupees_hi`, `item_text`, `item_speech` (पाव/आधा/डेढ़) |
| `random.rs` | `SeededRng` (mulberry32) for deterministic demo data |

### 5.5 Demo seed ✅ — `src/db/seed/`, `src/bin/{create_table,seed}.rs`
5 customers, 13 items (Hindi names, aliases, prices), ~180 entries over 14 days (seed 42),
2 expenses, Sharma ji owes Rs 500, tel ~2 days of stock left.
`cargo run --bin create_table` · `cargo run --bin seed` · `cargo run --bin seed -- --reset`.

### 5.6 Services ✅ — `src/services/` (assembled by `Services::new(repos, shop_name)`)
| Service | Responsibilities |
|---|---|
| `ledger` | **Only write path.** `commit(&CommitRequest)` → guard (op 0) + entry + stock + UPI tag + new customer in one transaction; `reverse(entry_id, key)`. Required-field guard per intent. Returns `CommitResult { status: saved/duplicate, entryId, message, alerts }`. |
| `stock` | `plan_adjust` / `plan_set` (ops; clamp at 0; merges repeated items), `recompute_averages`, `list` (daysLeft, watched, low), `alerts` (watched items only, ≤3 days or below threshold). |
| `udhaar` | `balance(customer)` = credit sales − settlements (active only); `list`, `total`. Pure `balance_of`. |
| `calc` | Pure: `sales_summary`, `expenses`, `settlements`, `top_items`, `by_hour`, `by_weekday`, `by_day`. |
| `reports` | `dashboard(period)`, `ledger(period)` (rows incl. reversed + same totals). |
| `answers` | Spoken answers for `query` (top_items, sales, udhaar_total, stock) + `closing_prompt`. |
| `reminders` | `list`, `due`, `send` (WhatsApp **mock** → "sent (mock)"), `dismiss`; Hindi + Latin drafts. |
| `payments` | `simulate` (duplicate txnId ignored), `pending`. |

Every message is `Spoken { show (Hinglish), say (Devanagari) }`. Errors: `error::AppError`
(BadRequest/NotFound/Conflict/Internal) → JSON `{ error: { code, message, spoken } }`.

### 5.7 Validation ✅ — `src/validation/`
- `parsed.rs`: `ParsedUtterance` = spec §5 JSON (snake_case), enums `Intent`, `QueryMetric`; `validate()` checks ranges and date format.
- `commit.rs`: `CommitRequest { parsed, idempotencyKey, context { pendingTxnId, note, customerNameHi, itemNamesHi } }`.

### 5.8 Tests ✅ — `tests/services.rs` (needs DynamoDB Local)
12 tests, each on its own table `munimji_test_<name>`: UPI tag + stock, duplicate txnId, duplicate
commit (offline re-sync), missing amount rejected, udhaar credit/settle, new customer, reversal,
restock, watched-item warning, due reminder + mock send, **dashboard == ledger** (spec §9), answers.

### 5.9 NLP pipeline ✅ — `src/nlp/`
Speech → `Draft` (spec §5 `ParsedUtterance` + display data). Read-only; never computes totals.

| Step | File(s) | Does |
|---|---|---|
| normalise | `normalizer/transliterate.rs`, `tokenizer.rs` | Devanagari → Latin; tokens keep spoken script for display; strips fillers ("arre", "suno", "bhai") and the wake phrase "Khata likh lo" |
| vocabularies | `vocab/{numbers,units,keywords}.rs` | Closed classes only: number words (sawa/saadhe/paune/dedh/dhai, sau/hazaar), units (paav = 0.25 kg, darjan = 12), payment words, udhaar marker, weekdays, honorifics, stopwords. Sound keys that collide with common words ("dhai"~"de", "chhe"~"chai") are exact-spelling only |
| slots | `slots/{numbers,quantities,payment,dates,period}.rs` | Number phrases; quantity vs money ("do kilo" vs "200 ka"); method; udhaar; reminder date; query period |
| resolve | `resolver/{phonetic,customers,items}.rs` | Phonetic key + edit distance vs saved customers/items. Ties → "Sharma ji ya Verma ji?"; close → "Ye 'cheeni' tha?" (3 buttons). New item only when a quantity introduces it ("ek shirt silai") |
| delexicalise | `delexicalize.rs` | Entities → व्यक्ति / सामान / संख्या before the model (same transform for training and live) |
| intent model | `intent/{embedder,classifier,examples}.rs` | `multilingual-e5-small` int8 ONNX via `ort` (1 thread) → k-NN (K=5) over `examples.rs`. `classify_within(allowed)` narrows labels by dialogue state (pending UPI → sale/cancel only). Second k-NN picks the query metric |
| assemble | `extract.rs`, `pipeline.rs` | Runs all extractors; fills fields per intent; clarifying choices; confidence; `finalize()` = next question (choice > missing field > 5× price check > low confidence), read-back, `needs_confirmation` |
| text | `questions.rs`, `readback.rs` | "Kitne rupaye?" etc.; "2 kg chawal, tel, Sharma ji, Rs 240, UPI. Sahi hai?" (+ Devanagari for TTS) |
| follow-ups | `followup.rs` | `apply_followup` (answers, "Nahi, 3 kilo"), `apply_choice` (buttons); intent never re-guessed. `classify_reply` → yes/no/other |

**Teach a new phrasing:** add a sentence to `nlp/intent/examples.rs` (both scripts), rebuild, re-run the evals.

### 5.10 Evaluation ✅ — `src/bin/{eval_bulk,eval_intent,parse_one}.rs`
- `cargo run --release --bin eval_bulk -- dev 1200` — **dev set** (demo shop, `eval_bulk/generator.rs`): may be used to find bugs and add examples.
- `cargo run --release --bin eval_bulk -- test 1200` — **held-out test set** (different shop, templates, amounts; `eval_bulk/test_set.rs`): never tuned on; **the only numbers to report**. Writes `target/eval_test_report.json` + `eval_test_failures.tsv`.
- `parse_one "sentence" [--pending 240]` — prints exactly what MunimJi understood.
- Metrics: intent accuracy, all-fields-correct, asks-to-confirm, **wrong-without-asking** (the trust metric), ms/sentence.

| Date | Set | Intent | All fields | Wrong w/o asking | ms |
|---|---|---|---|---|---|
| 2026-11-29 | dev 1200 | 95.3% | 95.2% | 0.2% | 11 |
| 2026-11-29 | **test 1200** | **78.6%** | **76.4%** | **5.7%** | 11 |
| 2026-11-29 | test 1200 · e5-small + English/name/number fixes | 77.5% | 77.3% | 4.3% | 11 |
| 2026-11-29 | test 1200 · e5-large (threshold not recalibrated) | 75.8% | 75.6% | 3.7% | 55 |
| 2026-11-29 | dev 1200 · **e5-base + temperature voting** | 95.3% | 94.8% | 1.6% | 20 |
| 2026-11-29 | test 1200 · e5-base + temperature voting | 84.9% | 84.8% | 0.7% | 20 |
| 2026-11-29 | **test 1200 · + second opinion, types/rates, English & brand fixes, safety check (current)** | **91.4%** | **91.3%** | **0.0%** | 21 |

Known gap: intent generalisation to unseen phrasings (udhaar vs settlement, sale vs restock). Next: trained classifier
head + calibrated "ask when unsure", and a **gold set written by other people** (real shopkeeper phrasing).
These numbers measure language understanding only; speech-to-text errors need real recordings (pilot).

### 5.11 Bills ✅ — `domain/bill.rs`, `repositories/bills.rs`, `services/{bills,bill_render}.rs`
- One bill per sale/udhaar, created **in the same transaction** as the entry; number `MJ-000042` from an atomic counter (a failed write leaves a gap, never a reuse).
- Contents: shop, bill no, date, customer, items with quantities, **total only** (no invented line prices); status `PAID - UPI` / `PAID - CASH` / `UDHAAR - NOT PAID` (+ "Pichla baaki", "KUL BAAKI") / `CANCELLED` (sale reversed — bill kept, marked).
- Formats: `receipt_text` (32 columns, 58 mm ESC/POS printers; also WhatsApp text), `sms_text`, `html` (PDF/share).
- Delivery log on the bill: print / pdf (done on the phone, reported back) and WhatsApp / SMS (**mocked**: "sent (mock)").

### 5.12 HTTP API ✅ — `src/http/` (axum 0.8, `cargo run --release` → :4000)
| Method & path | Purpose |
|---|---|
| `POST /api/nlp/parse` `{text, sttConfidence?, pendingTxnId?}` | → `{draft, answer?}` (answer for questions, from data) |
| `POST /api/nlp/followup` `{draft, text}` · `POST /api/nlp/choice` `{draft, choice}` | fill / correct a draft |
| `POST /api/nlp/reply` `{text}` | yes / no / other |
| `POST /api/entries` `{draft, idempotencyKey}` | **save after "haan"** → `{status, entryId, billNo, message, alerts}` |
| `POST /api/entries/{id}/reverse` `{idempotencyKey}` | correction by reversal |
| `GET/POST /api/closing` | "Aaj Rs X UPI aaya. Cash kitna aaya?" → draft for un-logged cash |
| `GET /api/context` · `/ledger?period` · `/dashboard?period` · `/udhaar` · `/stock` · `/stock/alerts` | screens |
| `GET /api/reminders` · `/reminders/due` · `POST /reminders/{id}/send` · `/dismiss` | reminders (send = mock WhatsApp) |
| `POST /api/payments/simulate` `{amount?, txnId?}` · `GET /payments/pending` | simulated UPI |
| `GET /api/bills` · `/bills/{no}` · `/bills/{no}/receipt` · `/bills/{no}/html` · `POST /bills/{no}/deliver` | bills |
| `POST /api/admin/reset` · `GET /health` | demo reset, health |

- Errors: `{error: {code, message, spoken: {show, say}}}` with 400/404/409/500.
- `scripts/smoke.py` — end-to-end check of every spec §7 flow and §9 acceptance test against the live API (23 checks).
- Measured: ~570 MB RSS (model ~200 MB + HF tokenizer ~380 MB — trimming the tokenizer vocab is a known optimisation), 10–20 ms per parse request.

### 5.14 Product types & rates ✅
- **Types:** a product with types = several StockItems sharing `family` ("basmati chawal", "tukda chawal" → family "chawal"). Stock and rate are per type. Said "chawal" with 2+ types → "Kaunsa chawal? Basmati ya Tukda?" (buttons or voice). One type → used directly. ("basmati", "basmati chawal", "chawal basmati" all resolve.)
- **Rates:** `StockItem.rate` (₹ per stock unit) + `rateOn`. Unknown rate on a sale → "Basmati chawal ka rate kya hai?" → saved with the entry (`CommitContext.newRates`). Every change → `RateChange` row (SK `RATE#<item>#<at>`), kept forever.
- **Amounts:** no amount said → total = Σ qty × rate (code). Amount said ≠ rate total → "Rate se ₹X banta hai, aapne ₹Y bola. Kaunsa likhun?" (buttons). Bill lines carry `rate` + `lineTotal` snapshots; bill has `subtotal` and `adjustment` (discount "Chhoot" / "Extra").
- **Rate updates by voice:** new intent `set_rate` ("basmati 110, tukda 55", "tel ka rate 165 kar do").
- **Daily reminder:** `GET /api/rates` (card + prompt, `needsCheck`), `POST /api/rates/confirm` ("sab theek"), `GET /api/rates/history`. App: rate card read out on first open each day + 9 AM local notification (expo-notifications).

### 5.15 Intent: second opinion ✅
- `models/<model>/intent_head.json`: softmax classifier trained by `cargo run --release --bin train_intent` (≈4.5k generated + curated sentences; never the held-out set).
- Alone it overfits (held-out silent errors 5.6%), so it is a **second opinion**: k-NN decides; if the head disagrees → one-tap question "Bikri likhun ya Maal aaya?" (`Choice::Intent` → `Parser::parse_as`).
- Held-out (1200): first-try correct 81.8%, **silently wrong 0.1%** (right-or-asks 99.9%), asks 36.6%, ~21 ms.

### 5.13 Mobile app 🚧 (built; see mobile/src)

---

### 5.16 Self-learning (from the owner's corrections)
Every confirmed entry is a lesson. The draft carries `firstGuess` (MunimJi's first reading, kept through every
correction); on commit `services/learning` compares it with what the owner confirmed (`learning/diff.rs`, pure):
- **Intent changed, or the owner answered an intent question** → the delexicalised sentence is added to the
  k-NN as a *learned example* (`nlp/intent/memory.rs`). Instant, no retraining. A learned sentence with
  similarity ≥ 0.93 wins outright (no head disagreement, no question).
- **Unsure word resolved to a saved item/customer** ("Ye 'doodh' tha?" → haan) → saved as an alias.
- Stored as `LESSON#<id>` (with the embedding) and reloaded at startup → learning continues over days.
- `first_try_correct` per entry → `GET /api/learning` gives first-try accuracy by day (the "is it getting
  better?" chart). `DELETE /api/learning/{id}` undoes a wrong lesson (forgets the sentence, removes aliases).
- The app speaks "Seekh liya: …" after a commit that taught something; Settings → *MunimJi seekh raha hai*.
- Test: `cargo test --release --test learning` (teach → right without asking → reload → undo).
- Learning is per shop (one shop's habits don't change another's). Later: periodic retrain of the softmax head
  with learned examples (`train_intent`), and opt-in sharing of common lessons across shops.

### 5.17 Sign in, one shop per number, scripts
- **Sign in**: mobile number → 6-digit OTP (5 min, 5 tries, resend after 30 s, salted hash stored). Demo mode:
  `clients/sms.rs` logs the code and the app shows it; real SMS (MSG91 / AWS SNS) replaces only that file.
  Endpoints: `POST /api/auth/otp`, `POST /api/auth/verify`, `POST /api/auth/logout`, `GET /api/me`, `PUT /api/profile`.
- **One mobile number = one shop**: first sign-in creates `s_<hex>`; records under `PK=AUTH` (PHONE#, OTP#, SESSION#).
  Every other route takes the `Shop` extractor (`http/shop.rs`): token → session → that shop's Repos/Services
  (per request, cheap). Learned sentences are per shop. `DEMO_PHONE` (9999999999) opens the demo shop.
  "Reset demo" clears only the demo shop's partition.
- **Profile**: owner, shop name, address, locality, shop type (`SK=PROFILE`), required after first sign-in.
- **Languages** (real translation): English, हिंदी, Hinglish — chosen at sign-in and in Settings.
  Backend messages carry `show` (Hinglish), `say` (Hindi), `en` (English) — every `Spoken::new(..).en(..)`;
  English item names via `utils/english.rs`. App text: `i18n/phrases.ts` (phrase table + PATTERNS for texts with
  values), `i18n/translate.ts`, `i18n/LanguageProvider.tsx` (`w`, `tx`, `item`); Title/Label/Button/T render
  through it. Voice follows the language (English voice for English). Adding a language = one more field
  per phrase + `say`-like field on messages.
- Every screen scrolls above the keyboard (`Screen` = KeyboardAvoidingView + ScrollView).

## 6. Running locally

```bash
brew install openjdk@21                      # once: Java for DynamoDB Local
curl https://sh.rustup.rs -sSf | sh          # once: Rust
cd backend
./scripts/download-model.sh                  # once: NLP model (~135 MB)
java -Djava.library.path=.dynamodb/DynamoDBLocal_lib -jar .dynamodb/DynamoDBLocal.jar -sharedDb -dbPath ./data -port 8000   # terminal 1
cargo run --bin seed -- --reset              # demo data
cargo test                                   # all tests
cargo run --release                          # API on :4000
python3 scripts/smoke.py                     # end-to-end check (23 checks)
cargo run --release --bin eval_bulk -- test  # held-out accuracy report
```

## 7. Changelog
- 2026-11-30 — Docker: `docker compose up --build` → web app on :3000 (Expo web build behind nginx, /api proxied), backend :4000, DynamoDB Local, xlit. No keys needed; `.env.example` files; app starts without `.env`.
- 2026-11-30 — Bills: Sr. / Item / Rate (per unit: kg, packet, dozen…) / Qty / Total table on the 58 mm receipt, PDF and SMS; Subtotal → Discount → Total. Discount asked before saving every sale/udhaar ("Koi discount diya?": nahi / ₹ / percent; `POST /api/nlp/discount-question`, `Awaiting::Discount`), shown in the read-back and on the bill. Bill lines store `rate_unit`.
- 2026-11-30 — Sign in with mobile + OTP (demo code), one shop per number (all routes shop-scoped), shop profile form, sign-out page, language choice (English / Hindi / Hinglish, real translation incl. MunimJi's voice) at sign-in and in Settings; screens scroll above the keyboard. Blue/pastel-blue theme. Dozen as a unit; Stock-screen item editor.
- 2026-11-29 — Mic only on request: no background recogniser (wake word = Porcupine only, silent/on-device), no auto-read of the rate card, no automatic re-listen after "Awaaz saaf nahi aayi". Recogniser: one continuous session (no restart beeps), on-device Hindi when installed (less lag), 2 s end-of-speech, shop-word biasing. "Itna hi?" only when the list can continue (6 s wait). Embedding cache for repeated sentences (16 → 3 ms).
- 2026-11-29 — Self-learning from corrections (5.16). New held-out *mixed* test (1200 code-mixed English+Hindi sentences, new products, brands, new customers): 67.5% → 96.8% all-fields after general fixes (two-word new products, "basmati rice" = one item, salt/सॉल्ट sound rule, Hindi numbers 21–99, "X के खाते में", "give X", payback vs credit-given rules, arrival words → restock, brands only after a quantity). Held-out 95.0%, dev 97.2%.
- 2026-11-29 — English & brands: plural units (packets, pieces, bottles…), single letters aren't units without a number ("Parle-G"), brand words before a product = a new type of it ("good day biscuit", rate asked once). Udhaar names: "Mohan ka 200 udhaar", "ke naam", trailing name. Safety check: restock without a restock word / payback without a payback word → likelier reading first + one-tap question. Spoken per-unit rates ("110 rupaye kilo", "110 ke bhav", bare number near the rate) update the rate; total always auto-calculated. Cart: ✕ / "hata do" removal, "aur" adds, duplicates merge, "calculate karo". Held-out: 91.3% all-fields, 0 silent errors.
- 2026-11-29 — Product types (family/variant), per-type rates + history, priced bill lines with discount, `set_rate` intent, daily rate card + 9 AM notification; trained intent head as second opinion → held-out silent errors 0.1%. Needs a demo reset (new catalogue) and one app rebuild (expo-notifications).
- 2026-11-29 — Model → multilingual-e5-base (held-out 77% → 85% all-fields, silent errors 4.3% → 0.7%; ~820 MB RSS, 20 ms). k-NN votes now exp((s−best)/0.02) so a near-exact example isn't outvoted. Parser: English function words / "total" / "amount" never items; "total N" = bill amount; names without "ji" via ne/ko/ke liye/for/"X ka <qty>"; "saare"→साढ़े, "5 sau 50"=550, "sawa kilo"=1.25; English aliases matched as heard in Devanagari (rice→राइस). App: wake listening fallback ("MunimJi" → "Haan, kahiye"), "Itna hi?" with 15 s wait. ⚠️ `scripts/smoke.py` resets demo data.
- 2026-11-29 — NLP pipeline in Rust (local e5 model), dev/held-out evaluation (1200–3000 sentences), bills (print/WhatsApp/PDF/SMS), full HTTP API; 26 automated tests + 23 end-to-end checks passing. Wake word changed to "MunimJi".
- 2026-11-29 — Backend rewritten in Rust (from TypeScript) for RAM efficiency; DynamoDB single-table;
  repositories with transactional writes; all services; 12 integration tests passing.
- 2026-11-29 — Earlier: TypeScript + DynamoDB version (archived); before that SQLite + rule parser (discarded).
