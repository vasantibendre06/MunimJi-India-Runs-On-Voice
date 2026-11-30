//! DEV SET generator: labelled sentences from templates × the demo shop's vocabulary, Hinglish and
//! Devanagari, with the expected value of every field. Deterministic (seeded).
//! This set MAY be used to find bugs and add examples. Report numbers from `test_set.rs` only.
use std::collections::HashSet;

use munimji::db::seed::{SEED_CUSTOMERS, SEED_ITEMS};
use munimji::domain::{PaymentMethod, Unit};
use munimji::nlp::intent::examples::intent_examples;
use munimji::utils::random::SeededRng;
use munimji::utils::time::{add_days, weekday_of, Period};
use munimji::validation::parsed::{Intent, QueryMetric};

#[derive(Debug, Clone, PartialEq)]
pub struct ExpItem {
    pub name: String,
    pub quantity: Option<f64>,
    pub unit: Option<Unit>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExpCustomer {
    Known(String),
    New,
}

#[derive(Debug, Clone)]
pub struct Case {
    pub text: String,
    pub script: &'static str,
    pub pending_amount: Option<f64>,
    pub intent: Intent,
    pub amount: Option<f64>,
    pub method: Option<PaymentMethod>,
    pub items: Option<Vec<ExpItem>>, // None = don't check
    pub customer: Option<ExpCustomer>,
    pub date: Option<String>,
    pub metric: Option<QueryMetric>,
    pub period: Option<Period>,
    pub reminder_item: Option<String>,
    /// Rate updates: (item, rate).
    pub rates: Option<Vec<(String, f64)>>,
}

pub fn blank_case(text: String, script: &'static str, intent: Intent) -> Case {
    Case::new(text, script, intent)
}

impl Case {
    fn new(text: String, script: &'static str, intent: Intent) -> Self {
        Self { text, script, pending_amount: None, intent, amount: None, method: None, items: None, customer: None, date: None, metric: None, period: None, reminder_item: None, rates: None }
    }
}

struct Lang {
    script: &'static str,
    qty: Vec<(&'static str, f64, Option<Unit>)>,
    restock_qty: Vec<(&'static str, f64, Option<Unit>)>,
    amounts: Vec<(&'static str, f64)>,
    cash: Vec<&'static str>,
    upi: Vec<&'static str>,
    fillers: Vec<&'static str>,
    days: Vec<(&'static str, Option<u32>, Option<i64>)>, // (word, weekday, or relative days)
    periods: Vec<(&'static str, Period)>,
    expenses: Vec<&'static str>,
    suppliers: Vec<&'static str>,
    new_customers: Vec<&'static str>,
}

fn latin() -> Lang {
    Lang {
        script: "latin",
        qty: vec![("do kilo", 2.0, Some(Unit::Kg)), ("aadha kilo", 0.5, Some(Unit::Kg)), ("paav", 0.25, Some(Unit::Kg)), ("dhai kilo", 2.5, Some(Unit::Kg)),
            ("ek litre", 1.0, Some(Unit::L)), ("do litre", 2.0, Some(Unit::L)), ("teen packet", 3.0, Some(Unit::Pack)), ("ek darjan", 12.0, Some(Unit::Pcs)),
            ("5 kilo", 5.0, Some(Unit::Kg)), ("do", 2.0, None), ("teen", 3.0, None)],
        restock_qty: vec![("50 kilo", 50.0, Some(Unit::Kg)), ("20 litre", 20.0, Some(Unit::L)), ("10 packet", 10.0, Some(Unit::Pack)), ("25 kilo", 25.0, Some(Unit::Kg)), ("das packet", 10.0, Some(Unit::Pack))],
        amounts: vec![("240", 240.0), ("350", 350.0), ("1200", 1200.0), ("dhai sau", 250.0), ("do sau pachaas", 250.0), ("saadhe teen sau", 350.0), ("500", 500.0), ("80", 80.0), ("45", 45.0)],
        cash: vec!["cash", "nakad"],
        upi: vec!["upi", "online"],
        fillers: vec!["", "", "arre ", "suno ", "bhai "],
        days: vec![("shanivaar", Some(6), None), ("somvaar", Some(1), None), ("ravivaar", Some(0), None), ("kal", None, Some(1)), ("parso", None, Some(2))],
        periods: vec![("aaj", Period::Today), ("is hafte", Period::Week), ("is mahine", Period::Month)],
        expenses: vec!["bijli ka bill", "dukaan ka kiraya", "naukar ki salary", "petrol", "gas cylinder"],
        suppliers: vec!["Agarwal Traders", "Bansal", "Mehta Store"],
        new_customers: vec!["Mishra ji", "Singh sahab", "Kamla didi"],
    }
}

fn devanagari() -> Lang {
    Lang {
        script: "devanagari",
        qty: vec![("दो किलो", 2.0, Some(Unit::Kg)), ("आधा किलो", 0.5, Some(Unit::Kg)), ("पाव", 0.25, Some(Unit::Kg)), ("ढाई किलो", 2.5, Some(Unit::Kg)),
            ("एक लीटर", 1.0, Some(Unit::L)), ("तीन पैकेट", 3.0, Some(Unit::Pack)), ("एक दर्जन", 12.0, Some(Unit::Pcs)), ("5 किलो", 5.0, Some(Unit::Kg)), ("दो", 2.0, None)],
        restock_qty: vec![("50 किलो", 50.0, Some(Unit::Kg)), ("20 लीटर", 20.0, Some(Unit::L)), ("10 पैकेट", 10.0, Some(Unit::Pack)), ("25 किलो", 25.0, Some(Unit::Kg))],
        amounts: vec![("240", 240.0), ("ढाई सौ", 250.0), ("दो सौ पचास", 250.0), ("साढ़े तीन सौ", 350.0), ("1200", 1200.0), ("500", 500.0), ("80", 80.0)],
        cash: vec!["कैश", "नकद"],
        upi: vec!["यूपीआई", "ऑनलाइन"],
        fillers: vec!["", "", "अरे ", "सुनो "],
        days: vec![("शनिवार", Some(6), None), ("सोमवार", Some(1), None), ("रविवार", Some(0), None), ("कल", None, Some(1)), ("परसों", None, Some(2))],
        periods: vec![("आज", Period::Today), ("इस हफ्ते", Period::Week), ("इस महीने", Period::Month)],
        expenses: vec!["बिजली का बिल", "दुकान का किराया", "नौकर की तनख्वाह", "पेट्रोल", "गैस सिलेंडर"],
        suppliers: vec!["अग्रवाल ट्रेडर्स", "बंसल", "मेहता स्टोर"],
        new_customers: vec!["मिश्रा जी", "सिंह साहब", "कमला दीदी"],
    }
}

struct Gen<'a> {
    rng: SeededRng,
    lang: &'a Lang,
    today: &'a str,
}

impl Gen<'_> {
    fn pick<T: Clone>(&mut self, xs: &[T]) -> T {
        self.rng.pick(xs).clone()
    }
    fn chance(&mut self, p: f64) -> bool {
        self.rng.next_f64() < p
    }
    /// A random item: (surface word, canonical name).
    fn item(&mut self) -> (String, String) {
        let it = self.rng.pick(SEED_ITEMS);
        if self.lang.script == "devanagari" {
            return (it.name_hi.into(), it.item.into());
        }
        let mut forms: Vec<&str> = vec![it.item, it.item];
        forms.extend(it.aliases.iter().filter(|a| a.chars().all(|c| c.is_ascii_lowercase())).take(2));
        (self.pick(&forms).to_string(), it.item.into())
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
    /// (surface, expected): saved customers mostly, sometimes a new one.
    fn customer(&mut self) -> (String, ExpCustomer) {
        if self.chance(0.15) {
            return (self.pick(&self.lang.new_customers.clone()).into(), ExpCustomer::New);
        }
        let (id, name, hi, _) = self.rng.pick(SEED_CUSTOMERS);
        (if self.lang.script == "devanagari" { (*hi).into() } else { (*name).into() }, ExpCustomer::Known((*id).into()))
    }
    fn method(&mut self) -> (String, PaymentMethod) {
        if self.chance(0.5) { (self.pick(&self.lang.cash.clone()).into(), PaymentMethod::Cash) } else { (self.pick(&self.lang.upi.clone()).into(), PaymentMethod::Upi) }
    }
    fn day(&mut self) -> (String, String) {
        let (w, wd, rel) = self.pick(&self.lang.days.clone());
        let date = match (wd, rel) {
            (Some(wd), _) => {
                let diff = (wd + 7 - weekday_of(self.today)) % 7;
                add_days(self.today, if diff == 0 { 7 } else { diff as i64 })
            }
            (_, Some(r)) => add_days(self.today, r),
            _ => unreachable!(),
        };
        (w.into(), date)
    }
}

fn pick_rate(g: &mut Gen<'_>) -> f64 {
    *g.rng.pick(&[45.0, 60.0, 110.0, 165.0, 38.0, 15.0, 240.0])
}

fn exp(name: &str, q: Option<f64>, u: Option<Unit>) -> ExpItem {
    ExpItem { name: name.into(), quantity: q, unit: u }
}

fn one(g: &mut Gen<'_>, intent: Intent) -> Case {
    let dv = g.lang.script == "devanagari";
    let filler = g.pick(&g.lang.fillers.clone());
    let mut c = match intent {
        Intent::LogSale => {
            let (q, qv, qu) = g.pick(&g.lang.qty.clone());
            let ((iw, iname), (iw2, iname2)) = g.two_items();
            let (amt, av) = g.pick(&g.lang.amounts.clone());
            let (mw, m) = g.method();
            if g.chance(0.25) {
                // Tagging a waiting UPI payment: no amount or method spoken.
                let (cw, cexp) = g.customer();
                let text = if dv { format!("{q} {iw} और {iw2}, {cw} का") } else { format!("{q} {iw} aur {iw2}, {cw} ka") };
                let mut c = Case::new(text, g.lang.script, intent);
                c.pending_amount = Some(240.0);
                c.amount = Some(240.0);
                c.method = Some(PaymentMethod::Upi);
                c.items = Some(vec![exp(&iname, Some(qv), qu), exp(&iname2, None, None)]);
                c.customer = Some(cexp);
                return c;
            }
            let variant = g.rng.next_f64();
            let (text, items) = if variant < 0.3 {
                (if dv { format!("{q} {iw} {amt} रुपये {mw}") } else { format!("{q} {iw} {amt} rupaye {mw}") }, vec![exp(&iname, Some(qv), qu)])
            } else if variant < 0.55 {
                (if dv { format!("खाता लिख लो, {amt} का {iw}, {mw}") } else { format!("khata likh lo, {amt} ka {iw}, {mw}") }, vec![exp(&iname, None, None)])
            } else if variant < 0.8 {
                (if dv { format!("{q} {iw} और {iw2}, {amt} रुपये {mw}") } else { format!("{q} {iw} aur {iw2}, {amt} rupaye {mw}") }, vec![exp(&iname, Some(qv), qu), exp(&iname2, None, None)])
            } else {
                (if dv { format!("{iw} {q}, {amt} का, {mw}") } else { format!("{iw} {q}, {amt} ka, {mw}") }, vec![exp(&iname, Some(qv), qu)])
            };
            let mut c = Case::new(text, g.lang.script, intent);
            c.amount = Some(av);
            c.method = Some(m);
            c.items = Some(items);
            c
        }
        Intent::LogUdhaar => {
            let (cw, cexp) = g.customer();
            let (amt, av) = g.pick(&g.lang.amounts.clone());
            let text = match (dv, g.rng.next_f64() < 0.5) {
                (false, true) => format!("{cw} ko {amt} ka saaman udhaar"),
                (false, false) => format!("{cw} ke khate mein {amt} likh do"),
                (true, true) => format!("{cw} को {amt} का सामान उधार"),
                (true, false) => format!("{cw} के खाते में {amt} लिख दो"),
            };
            let mut c = Case::new(text, g.lang.script, intent);
            c.amount = Some(av);
            c.customer = Some(cexp);
            c
        }
        Intent::SettleUdhaar => {
            let (cw, cexp) = g.customer();
            let (amt, av) = g.pick(&g.lang.amounts.clone());
            let (mw, m) = g.method();
            let text = match (dv, g.rng.next_f64() < 0.5) {
                (false, true) => format!("{cw} ne {amt} {mw} diye"),
                (false, false) => format!("{cw} ne udhaar ke {amt} {mw} mein lautaye"),
                (true, true) => format!("{cw} ने {amt} {mw} दिए"),
                (true, false) => format!("{cw} ने उधार के {amt} {mw} में लौटाए"),
            };
            let mut c = Case::new(text, g.lang.script, intent);
            c.amount = Some(av);
            c.method = Some(m);
            c.customer = Some(cexp);
            c
        }
        Intent::LogExpense => {
            let e = g.pick(&g.lang.expenses.clone());
            let (amt, av) = g.pick(&g.lang.amounts.clone());
            let text = match (dv, g.rng.next_f64() < 0.5) {
                (false, true) => format!("{e} ka {amt} diya"),
                (false, false) => format!("{e} mein {amt} kharch hue"),
                (true, true) => format!("{e} का {amt} दिया"),
                (true, false) => format!("{e} में {amt} खर्च हुए"),
            };
            let mut c = Case::new(text, g.lang.script, intent);
            c.amount = Some(av);
            c
        }
        Intent::LogRestock => {
            let (q, qv, qu) = g.pick(&g.lang.restock_qty.clone());
            let (iw, iname) = g.item();
            let (amt, av) = g.pick(&[("2000", 2000.0), ("1100", 1100.0), ("3000", 3000.0), ("800", 800.0)]);
            let s = g.pick(&g.lang.suppliers.clone());
            let text = match (dv, g.rng.next_f64() < 0.5) {
                (false, true) => format!("{q} {iw} aaya {amt} rupaye"),
                (false, false) => format!("{s} se {q} {iw} aaya {amt} ka"),
                (true, true) => format!("{q} {iw} आया, {amt} रुपये"),
                (true, false) => format!("{s} से {q} {iw} आया {amt} का"),
            };
            let mut c = Case::new(text, g.lang.script, intent);
            c.amount = Some(av);
            c.items = Some(vec![exp(&iname, Some(qv), qu)]);
            c
        }
        Intent::SetStock => {
            let (q, qv, qu) = g.pick(&g.lang.restock_qty.clone());
            let (iw, iname) = g.item();
            let text = if dv { format!("{iw} का स्टॉक {q} है") } else { format!("{iw} ka stock {q} hai") };
            let mut c = Case::new(text, g.lang.script, intent);
            c.items = Some(vec![exp(&iname, Some(qv), qu)]);
            c
        }
        Intent::SetReminder => {
            if g.chance(0.5) {
                let (cw, cexp) = g.customer();
                let (amt, av) = g.pick(&g.lang.amounts.clone());
                let (dw, date) = g.day();
                let with_amount = g.chance(0.6);
                let text = match (dv, with_amount) {
                    (false, true) => format!("{cw} ka {amt} {dw} ko yaad dilana"),
                    (false, false) => format!("{cw} ka udhaar {dw} ko yaad dila dena"),
                    (true, true) => format!("{cw} का {amt} {dw} को याद दिलाना"),
                    (true, false) => format!("{cw} का उधार {dw} को याद दिला देना"),
                };
                let mut c = Case::new(text, g.lang.script, intent);
                c.amount = with_amount.then_some(av);
                c.customer = Some(cexp);
                c.date = Some(date);
                c
            } else {
                let (iw, iname) = g.item();
                let text = match (dv, g.rng.next_f64() < 0.5) {
                    (false, true) => format!("{iw} kam ho toh bata dena"),
                    (false, false) => format!("{iw} khatam hone wala ho toh batana"),
                    (true, true) => format!("{iw} कम हो तो बता देना"),
                    (true, false) => format!("{iw} खत्म होने वाला हो तो बताना"),
                };
                let mut c = Case::new(text, g.lang.script, intent);
                c.reminder_item = Some(iname);
                c
            }
        }
        Intent::Query => {
            let (pw, p) = g.pick(&g.lang.periods.clone());
            let r = g.rng.next_f64();
            let (text, metric, period) = if r < 0.3 {
                (if dv { format!("{pw} सबसे ज़्यादा क्या बिका") } else { format!("{pw} sabse zyada kya bika") }, QueryMetric::TopItems, Some(p))
            } else if r < 0.6 {
                (if dv { format!("{pw} कितनी बिक्री हुई") } else { format!("{pw} kitni bikri hui") }, QueryMetric::Sales, Some(p))
            } else if r < 0.8 {
                let (cw, _) = g.customer();
                (if dv { format!("{cw} का कितना बाकी है") } else { format!("{cw} ka kitna baaki hai") }, QueryMetric::UdhaarTotal, None)
            } else {
                let (iw, _) = g.item();
                (if dv { format!("{iw} कितना बचा है") } else { format!("{iw} kitna bacha hai") }, QueryMetric::Stock, None)
            };
            let mut c = Case::new(text, g.lang.script, intent);
            c.metric = Some(metric);
            c.period = period;
            c
        }
        Intent::CorrectLast => {
            let opts: &[&str] = if dv {
                &["पिछली एंट्री गलत है", "आखिरी वाली कैंसल करो", "अभी वाला मिटा दो", "गलती हो गई, पिछली हटा दो", "वो एंट्री गलत थी"]
            } else {
                &["pichli entry galat hai", "last wali cancel karo", "abhi wala mita do", "galti ho gayi pichli hata do", "woh entry galat thi"]
            };
            Case::new(g.pick(opts).into(), g.lang.script, intent)
        }
        Intent::SetRate => {
            let ((iw, iname), (iw2, iname2)) = g.two_items();
            let (r1, r2) = (pick_rate(g), pick_rate(g));
            let text = match (dv, g.rng.next_f64() < 0.5) {
                (false, true) => format!("{iw} ka rate {r1} rupaye kar do"),
                (false, false) => format!("{iw} {r1}, {iw2} {r2}"),
                (true, true) => format!("{iw} का रेट {r1} रुपये कर दो"),
                (true, false) => format!("{iw} {r1}, {iw2} {r2}"),
            };
            let two = !text.contains("rate") && !text.contains("रेट");
            let mut c = Case::new(text, g.lang.script, intent);
            c.rates = Some(if two { vec![(iname, r1), (iname2, r2)] } else { vec![(iname, r1)] });
            c
        }
        Intent::Unknown => unreachable!(),
    };
    c.text = format!("{filler}{}", c.text);
    c
}

/// At least `n` distinct sentences, none identical to a training example.
pub fn generate(n: usize, today: &str) -> Vec<Case> {
    generate_with_seed(n, today, 0)
}

/// Same templates, different random stream (`seed` 0 = the dev eval set; training uses others).
pub fn generate_with_seed(n: usize, today: &str, seed: u32) -> Vec<Case> {
    let training: HashSet<String> = intent_examples().iter().flat_map(|(_, xs)| xs.iter().map(|x| x.to_lowercase())).collect();
    let (l, d) = (latin(), devanagari());
    let weights: &[(Intent, usize)] = &[
        (Intent::LogSale, 30), (Intent::LogUdhaar, 10), (Intent::SettleUdhaar, 10), (Intent::LogExpense, 8), (Intent::LogRestock, 10),
        (Intent::SetStock, 6), (Intent::SetReminder, 10), (Intent::Query, 12), (Intent::CorrectLast, 4), (Intent::SetRate, 8),
    ];
    let bag: Vec<Intent> = weights.iter().flat_map(|(i, w)| std::iter::repeat_n(*i, *w)).collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut rng = SeededRng::new(7 + seed);
    let (mut gl, mut gd) = (Gen { rng: SeededRng::new(11 + seed), lang: &l, today }, Gen { rng: SeededRng::new(13 + seed), lang: &d, today });
    let mut attempts = 0;
    while out.len() < n && attempts < n * 50 {
        attempts += 1;
        let intent = *rng.pick(&bag);
        let g = if rng.next_f64() < 0.55 { &mut gd } else { &mut gl };
        let case = one(g, intent);
        let key = case.text.to_lowercase();
        if training.contains(&key) || !seen.insert(key) {
            continue;
        }
        out.push(case);
    }
    out
}
