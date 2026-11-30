//! HELD-OUT TEST SET — never used for tuning examples or thresholds.
//! A different shop (customers + catalogue), different templates, amounts and quantities than
//! `generator.rs` (the dev set). Only numbers from this set go in the hackathon report.
use std::collections::HashSet;

use munimji::domain::{Customer, PaymentMethod, StockItem, Unit};
use munimji::utils::random::SeededRng;
use munimji::utils::time::{add_days, weekday_of, Period};
use munimji::validation::parsed::{Intent, QueryMetric};

use super::generator::{Case, ExpCustomer, ExpItem};

/// (id, name, Hindi name)
const CUSTOMERS: &[(&str, &str, &str)] = &[
    ("t_tiwari", "Tiwari ji", "तिवारी जी"),
    ("t_yadav", "Yadav ji", "यादव जी"),
    ("t_khan", "Khan sahab", "ख़ान साहब"),
    ("t_sunita", "Sunita didi", "सुनीता दीदी"),
    ("t_raju", "Raju bhaiya", "राजू भैया"),
];
const NEW_CUSTOMERS: &[(&str, &str)] = &[("Chauhan ji", "चौहान जी"), ("Meena didi", "मीना दीदी")];

/// (item, Hindi, unit, price)
const ITEMS: &[(&str, &str, Unit, f64)] = &[
    ("maida", "मैदा", Unit::Kg, 45.0),
    ("besan", "बेसन", Unit::Kg, 90.0),
    ("ghee", "घी", Unit::Kg, 600.0),
    ("sooji", "सूजी", Unit::Kg, 50.0),
    ("haldi", "हल्दी", Unit::Pack, 40.0),
    ("poha", "पोहा", Unit::Kg, 60.0),
    ("dahi", "दही", Unit::Kg, 70.0),
    ("bread", "ब्रेड", Unit::Pack, 40.0),
    ("toothpaste", "टूथपेस्ट", Unit::Pcs, 55.0),
    ("machis", "माचिस", Unit::Pack, 10.0),
];

pub fn shop() -> (Vec<Customer>, Vec<StockItem>) {
    let customers = CUSTOMERS
        .iter()
        .map(|(id, n, hi)| Customer { id: (*id).into(), name: (*n).into(), name_hi: Some((*hi).into()), phone: None, created_at: String::new(), aliases: vec![] })
        .collect();
    let items = ITEMS
        .iter()
        .map(|(i, hi, u, p)| {
            let mut s = StockItem::new(*i, *u);
            s.name_hi = Some((*hi).into());
            s.quantity = 20.0;
            s.usual_price = Some(*p);
            s.rate = Some(*p);
            s
        })
        .collect();
    (customers, items)
}

struct T<'a> {
    rng: SeededRng,
    dv: bool,
    today: &'a str,
}

type Qty = (&'static str, &'static str, f64, Option<Unit>);
const QTY: &[Qty] = &[
    ("sawa kilo", "सवा किलो", 1.25, Some(Unit::Kg)),
    ("dedh kilo", "डेढ़ किलो", 1.5, Some(Unit::Kg)),
    ("chaar packet", "चार पैकेट", 4.0, Some(Unit::Pack)),
    ("aadha litre", "आधा लीटर", 0.5, Some(Unit::L)),
    ("do darjan", "दो दर्जन", 24.0, Some(Unit::Pcs)),
    ("250 gram", "250 ग्राम", 250.0, Some(Unit::G)),
    ("ek", "एक", 1.0, None),
    ("paanch", "पांच", 5.0, None),
];
const BULK_QTY: &[Qty] = &[
    ("30 kilo", "30 किलो", 30.0, Some(Unit::Kg)),
    ("15 packet", "15 पैकेट", 15.0, Some(Unit::Pack)),
    ("12 kilo", "12 किलो", 12.0, Some(Unit::Kg)),
    ("bees packet", "बीस पैकेट", 20.0, Some(Unit::Pack)),
];
const AMOUNTS: &[(&str, &str, f64)] = &[
    ("180", "180", 180.0),
    ("paune teen sau", "पौने तीन सौ", 275.0),
    ("sawa sau", "सवा सौ", 125.0),
    ("dedh sau", "डेढ़ सौ", 150.0),
    ("2 hazaar", "2 हज़ार", 2000.0),
    ("650", "650", 650.0),
    ("do hazaar paanch sau", "दो हज़ार पांच सौ", 2500.0),
    ("90", "90", 90.0),
];

impl T<'_> {
    fn s(&self, latin: &str, hindi: &str) -> String {
        if self.dv { hindi.into() } else { latin.into() }
    }
    fn coin(&mut self) -> bool {
        self.rng.next_f64() < 0.5
    }
    fn qty(&mut self, bulk: bool) -> (String, f64, Option<Unit>) {
        let (l, h, v, u) = *self.rng.pick(if bulk { BULK_QTY } else { QTY });
        (self.s(l, h), v, u)
    }
    fn amount(&mut self) -> (String, f64) {
        let (l, h, v) = *self.rng.pick(AMOUNTS);
        (self.s(l, h), v)
    }
    fn item(&mut self) -> (String, String) {
        let (i, hi, _, _) = *self.rng.pick(ITEMS);
        (self.s(i, hi), i.into())
    }
    fn two_items(&mut self) -> ((String, String), (String, String)) {
        let a = self.item();
        loop {
            let b = self.item();
            if b.1 != a.1 {
                return (a, b);
            }
        }
    }
    fn customer(&mut self) -> (String, ExpCustomer) {
        if self.rng.next_f64() < 0.15 {
            let (l, h) = *self.rng.pick(NEW_CUSTOMERS);
            return (self.s(l, h), ExpCustomer::New);
        }
        let (id, l, h) = *self.rng.pick(CUSTOMERS);
        (self.s(l, h), ExpCustomer::Known(id.into()))
    }
    fn method(&mut self) -> (String, PaymentMethod) {
        if self.coin() { (self.s("cash", "कैश"), PaymentMethod::Cash) } else { (self.s("gpay", "फोनपे"), PaymentMethod::Upi) }
    }
    fn day(&mut self) -> (String, String) {
        let days: &[(&str, &str, Option<u32>, i64)] =
            &[("budhvaar", "बुधवार", Some(3), 0), ("shukravaar", "शुक्रवार", Some(5), 0), ("kal", "कल", None, 1), ("parso", "परसों", None, 2)];
        let (l, h, wd, rel) = *self.rng.pick(days);
        let date = match wd {
            Some(wd) => {
                let diff = (wd + 7 - weekday_of(self.today)) % 7;
                add_days(self.today, if diff == 0 { 7 } else { diff as i64 })
            }
            None => add_days(self.today, rel),
        };
        (self.s(l, h), date)
    }
}

fn case(t: &T<'_>, text: String, intent: Intent) -> Case {
    let mut c = super::generator::blank_case(text, if t.dv { "devanagari" } else { "latin" }, intent);
    c.items = None;
    c
}

fn one(t: &mut T<'_>, intent: Intent) -> Case {
    let dv = t.dv;
    match intent {
        Intent::LogSale => {
            let (q, qv, qu) = t.qty(false);
            let ((iw, iname), (iw2, iname2)) = t.two_items();
            let (amt, av) = t.amount();
            let (mw, m) = t.method();
            if t.rng.next_f64() < 0.25 {
                let text = if dv { format!("{iw} और {iw2} के लिए") } else { format!("{iw} aur {iw2} ke liye") };
                let mut c = case(t, text, intent);
                c.pending_amount = Some(180.0);
                c.amount = Some(180.0);
                c.method = Some(PaymentMethod::Upi);
                c.items = Some(vec![ExpItem { name: iname, quantity: None, unit: None }, ExpItem { name: iname2, quantity: None, unit: None }]);
                return c;
            }
            let (text, items) = if t.coin() {
                (if dv { format!("{q} {iw} बेचा, {amt} रुपये {mw}") } else { format!("{q} {iw} becha, {amt} rupaye {mw}") }, vec![ExpItem { name: iname, quantity: Some(qv), unit: qu }])
            } else {
                (
                    if dv { format!("{q} {iw} और {iw2} दिए, {amt} {mw} में मिले") } else { format!("{q} {iw} aur {iw2} diye, {amt} {mw} mein mile") },
                    vec![ExpItem { name: iname, quantity: Some(qv), unit: qu }, ExpItem { name: iname2, quantity: None, unit: None }],
                )
            };
            let mut c = case(t, text, intent);
            c.amount = Some(av);
            c.method = Some(m);
            c.items = Some(items);
            c
        }
        Intent::LogUdhaar => {
            let (cw, ce) = t.customer();
            let (amt, av) = t.amount();
            let text = match (dv, t.coin()) {
                (false, true) => format!("{cw} ka {amt} baaki likh lo"),
                (false, false) => format!("{cw} ko {amt} ka saamaan udhaari pe diya"),
                (true, true) => format!("{cw} का {amt} बाकी लिख लो"),
                (true, false) => format!("{cw} को {amt} का सामान उधारी पर दिया"),
            };
            let mut c = case(t, text, intent);
            c.amount = Some(av);
            c.customer = Some(ce);
            c
        }
        Intent::SettleUdhaar => {
            let (cw, ce) = t.customer();
            let (amt, av) = t.amount();
            let (mw, m) = t.method();
            let text = match (dv, t.coin()) {
                (false, true) => format!("{cw} ne {amt} jama karaye {mw}"),
                (false, false) => format!("{cw} ne apne udhaar ke {amt} de diye {mw} se"),
                (true, true) => format!("{cw} ने {amt} जमा करवाए {mw}"),
                (true, false) => format!("{cw} ने अपने उधार के {amt} दे दिए {mw} से"),
            };
            let mut c = case(t, text, intent);
            c.amount = Some(av);
            c.method = Some(m);
            c.customer = Some(ce);
            c
        }
        Intent::LogExpense => {
            let exps: &[(&str, &str)] = &[("dhulai", "ढुलाई"), ("transport", "ट्रांसपोर्ट"), ("mazdoor ki dihadi", "मज़दूर की दिहाड़ी"), ("pani ka bill", "पानी का बिल")];
            let (el, eh) = *t.rng.pick(exps);
            let e = t.s(el, eh);
            let (amt, av) = t.amount();
            let text = match (dv, t.coin()) {
                (false, true) => format!("aaj {e} pe {amt} lage"),
                (false, false) => format!("{amt} {e} ke liye diye"),
                (true, true) => format!("आज {e} पर {amt} लगे"),
                (true, false) => format!("{e} के लिए {amt} दिए"),
            };
            let mut c = case(t, text, intent);
            c.amount = Some(av);
            c
        }
        Intent::LogRestock => {
            let (q, qv, qu) = t.qty(true);
            let (iw, iname) = t.item();
            let (amt, av) = t.amount();
            let text = match (dv, t.coin()) {
                (false, true) => format!("{q} {iw} ki delivery aayi {amt} ki"),
                (false, false) => format!("wholesale se {q} {iw} mangwaya {amt} mein"),
                (true, true) => format!("{q} {iw} की डिलीवरी आई {amt} की"),
                (true, false) => format!("होलसेल से {q} {iw} मंगवाया {amt} में"),
            };
            let mut c = case(t, text, intent);
            c.amount = Some(av);
            c.items = Some(vec![ExpItem { name: iname, quantity: Some(qv), unit: qu }]);
            c
        }
        Intent::SetStock => {
            let (q, qv, qu) = t.qty(true);
            let (iw, iname) = t.item();
            let text = match (dv, t.coin()) {
                (false, true) => format!("abhi stock mein {q} {iw} hai"),
                (false, false) => format!("{iw} ka stock {q} kar do"),
                (true, true) => format!("अभी स्टॉक में {q} {iw} है"),
                (true, false) => format!("{iw} का स्टॉक {q} कर दो"),
            };
            let mut c = case(t, text, intent);
            c.items = Some(vec![ExpItem { name: iname, quantity: Some(qv), unit: qu }]);
            c
        }
        Intent::SetReminder => {
            if t.coin() {
                let (cw, ce) = t.customer();
                let (amt, av) = t.amount();
                let (dw, date) = t.day();
                let text = if dv { format!("{dw} को {cw} से {amt} माँगना याद दिलाना") } else { format!("{dw} ko {cw} se {amt} maangna yaad dilana") };
                let mut c = case(t, text, intent);
                c.amount = Some(av);
                c.customer = Some(ce);
                c.date = Some(date);
                c
            } else {
                let (iw, iname) = t.item();
                let text = match (dv, t.coin()) {
                    (false, true) => format!("{iw} khatam hone se pehle bata dena"),
                    (false, false) => format!("{iw} kam pade toh yaad dilana"),
                    (true, true) => format!("{iw} खत्म होने से पहले बता देना"),
                    (true, false) => format!("{iw} कम पड़े तो याद दिलाना"),
                };
                let mut c = case(t, text, intent);
                c.reminder_item = Some(iname);
                c
            }
        }
        Intent::Query => {
            let periods: &[(&str, &str, Period)] = &[("aaj", "आज", Period::Today), ("is hafte", "इस हफ्ते", Period::Week), ("is mahine", "इस महीने", Period::Month)];
            let (pl, ph, p) = *t.rng.pick(periods);
            let pw = t.s(pl, ph);
            let r = t.rng.next_f64();
            let (text, metric, period) = if r < 0.3 {
                (if dv { format!("{pw} कौन सी चीज़ सबसे ज़्यादा गई") } else { format!("{pw} kaunsi cheez sabse zyada gayi") }, QueryMetric::TopItems, Some(p))
            } else if r < 0.6 {
                (if dv { format!("{pw} का टोटल कितना हुआ") } else { format!("{pw} ka total kitna hua") }, QueryMetric::Sales, Some(p))
            } else if r < 0.8 {
                let (cw, _) = t.customer();
                (if dv { format!("{cw} पर कितना उधार है") } else { format!("{cw} pe kitna udhaar hai") }, QueryMetric::UdhaarTotal, None)
            } else {
                let (iw, _) = t.item();
                (if dv { format!("{iw} का स्टॉक कितना है") } else { format!("{iw} ka stock kitna hai") }, QueryMetric::Stock, None)
            };
            let mut c = case(t, text, intent);
            c.metric = Some(metric);
            c.period = period;
            c
        }
        Intent::CorrectLast => {
            let opts: &[(&str, &str)] = &[
                ("ye wali entry hatao", "ये वाली एंट्री हटाओ"),
                ("galat likh diya cancel kar do", "गलत लिख दिया, कैंसल कर दो"),
                ("pichla wapas lo", "पिछला वापस लो"),
                ("abhi jo likha woh galat hai", "अभी जो लिखा वो गलत है"),
            ];
            let (l, h) = *t.rng.pick(opts);
            case(t, t.s(l, h), intent)
        }
        Intent::SetRate => {
            let (iw, iname) = t.item();
            let rate = *t.rng.pick(&[55.0, 95.0, 620.0, 42.0, 12.0]);
            let text = match (dv, t.coin()) {
                (false, true) => format!("aaj se {iw} {rate} mein milega"),
                (false, false) => format!("{iw} ka bhav {rate} ho gaya"),
                (true, true) => format!("आज से {iw} {rate} में मिलेगा"),
                (true, false) => format!("{iw} का भाव {rate} हो गया"),
            };
            let mut c = case(t, text, intent);
            c.rates = Some(vec![(iname, rate)]);
            c
        }
        Intent::Unknown => unreachable!(),
    }
}

pub fn generate(n: usize, today: &str) -> Vec<Case> {
    let weights: &[(Intent, usize)] = &[
        (Intent::LogSale, 30), (Intent::LogUdhaar, 10), (Intent::SettleUdhaar, 10), (Intent::LogExpense, 8), (Intent::LogRestock, 10),
        (Intent::SetStock, 6), (Intent::SetReminder, 10), (Intent::Query, 12), (Intent::CorrectLast, 4), (Intent::SetRate, 8),
    ];
    let bag: Vec<Intent> = weights.iter().flat_map(|(i, w)| std::iter::repeat_n(*i, *w)).collect();
    let mut rng = SeededRng::new(2026);
    let mut tl = T { rng: SeededRng::new(101), dv: false, today };
    let mut td = T { rng: SeededRng::new(202), dv: true, today };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut attempts = 0;
    while out.len() < n && attempts < n * 50 {
        attempts += 1;
        let intent = *rng.pick(&bag);
        let t = if rng.next_f64() < 0.55 { &mut td } else { &mut tl };
        let c = one(t, intent);
        if seen.insert(c.text.to_lowercase()) {
            out.push(c);
        }
    }
    out
}
