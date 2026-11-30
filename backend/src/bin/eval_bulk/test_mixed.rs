//! HELD-OUT "MIXED" TEST SET — code-mixed English + Hindi in every sentence, products the shop has never
//! seen (hair color, onion…), brands of known products (bourbon biscuit, lux soap…), new customers.
//! Written separately from the dev generator and never used for tuning. Demo shop catalogue.
use std::collections::HashSet;

use munimji::domain::{PaymentMethod, Unit};
use munimji::utils::random::SeededRng;
use munimji::utils::time::Period;
use munimji::validation::parsed::{Intent, QueryMetric};

use super::generator::{blank_case, Case, ExpCustomer, ExpItem};

/// A product as it can be spoken: (Latin, Devanagari-with-Hindi, Devanagari-as-Google-writes-English, expected name, unit, known?).
struct Product {
    latin: &'static str,
    #[allow(dead_code)] // kept for a future "Hindi words" style
    hindi: &'static str,
    dev_english: &'static str,
    name: &'static str,
    unit: Unit,
    known: bool,
}

const fn p(latin: &'static str, hindi: &'static str, dev_english: &'static str, name: &'static str, unit: Unit, known: bool) -> Product {
    Product { latin, hindi, dev_english, name, unit, known }
}

const PRODUCTS: &[Product] = &[
    // known products, said in English
    p("basmati rice", "बासमती चावल", "बासमती राइस", "basmati chawal", Unit::Kg, true),
    p("sugar", "चीनी", "शुगर", "cheeni", Unit::Kg, true),
    p("oil", "तेल", "ऑयल", "tel", Unit::L, true),
    p("milk", "दूध", "मिल्क", "doodh", Unit::L, true),
    p("maggi", "मैगी", "मैगी", "maggi", Unit::Pack, true),
    p("atta", "आटा", "आटा", "aata", Unit::Kg, true),
    p("soap", "साबुन", "सोप", "sabun", Unit::Pcs, true),
    // brands of known products → a new type of that product
    p("bourbon biscuit", "बॉर्बन बिस्कुट", "बॉर्बन बिस्किट", "bourbon biscuit", Unit::Pack, false),
    p("good day biscuit", "गुड डे बिस्कुट", "गुड डे बिस्किट", "good day biscuit", Unit::Pack, false),
    p("lux soap", "लक्स साबुन", "लक्स सोप", "lux sabun", Unit::Pcs, false),
    p("tata salt", "टाटा नमक", "टाटा सॉल्ट", "tata namak", Unit::Pack, false),
    p("fortune oil", "फॉर्च्यून तेल", "फॉर्च्यून ऑयल", "fortune tel", Unit::L, false),
    p("amul milk", "अमूल दूध", "अमूल मिल्क", "amul doodh", Unit::L, false),
    // products the shop has never seen
    p("hair color", "हेयर कलर", "हेयर कलर", "hair color", Unit::Pack, false),
    p("onion", "प्याज़", "अनियन", "onion", Unit::Kg, false),
    p("potato", "आलू", "पोटैटो", "potato", Unit::Kg, false),
    p("tomato", "टमाटर", "टोमैटो", "tomato", Unit::Kg, false),
    p("shampoo", "शैम्पू", "शैम्पू", "shampoo", Unit::Pack, false),
    p("bread", "ब्रेड", "ब्रेड", "bread", Unit::Pack, false),
    p("toothbrush", "टूथब्रश", "टूथब्रश", "toothbrush", Unit::Pcs, false),
    p("chips", "चिप्स", "चिप्स", "chips", Unit::Pack, false),
    p("agarbatti", "अगरबत्ती", "अगरबत्ती", "agarbatti", Unit::Pack, false),
    p("cold drink", "कोल्ड ड्रिंक", "कोल्ड ड्रिंक", "cold drink", Unit::L, false),
];

/// (Latin, Devanagari, value, unit) — quantities with English or Hindi unit words.
const QTY: &[(&str, &str, f64, Unit)] = &[
    ("1 packet", "एक पैकेट", 1.0, Unit::Pack),
    ("2 packets", "दो पैकेट", 2.0, Unit::Pack),
    ("2 kg", "दो किलो", 2.0, Unit::Kg),
    ("half kg", "आधा किलो", 0.5, Unit::Kg),
    ("1 litre", "एक लीटर", 1.0, Unit::L),
    ("3 pieces", "तीन पीस", 3.0, Unit::Pcs),
    ("1 dozen", "एक दर्जन", 12.0, Unit::Pcs),
];

const AMOUNTS: &[(&str, &str, f64)] = &[
    ("180", "180", 180.0), ("250", "250", 250.0), ("two hundred", "दो सौ", 200.0), ("90", "90", 90.0), ("460", "460", 460.0), ("1200", "1200", 1200.0),
];

/// (Latin, Devanagari, expected): saved customers and new ones.
const CUSTOMERS: &[(&str, &str, Option<&str>)] = &[
    ("Sharma ji", "शर्मा जी", Some("c_sharma")),
    ("Gupta ji", "गुप्ता जी", Some("c_gupta")),
    ("Rekha didi", "रेखा दीदी", Some("c_rekha")),
    ("Ramesh", "रमेश", None),
    ("Kavita", "कविता", None),
    ("Salim bhai", "सलीम भाई", None),
];

#[derive(Clone, Copy)]
enum Style {
    /// Hinglish in Latin script.
    Latin,
    /// Hindi in Devanagari, English words left in Latin (common Google STT output).
    MixedScript,
    /// Everything in Devanagari, English words transliterated.
    Devanagari,
}

struct G {
    rng: SeededRng,
}

impl G {
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        *self.rng.pick(xs)
    }
    fn coin(&mut self) -> bool {
        self.rng.next_f64() < 0.5
    }
    fn product(&mut self) -> &'static Product {
        self.rng.pick(PRODUCTS)
    }
    fn two(&mut self) -> (&'static Product, &'static Product) {
        let a = self.product();
        loop {
            let b = self.product();
            if b.name != a.name {
                return (a, b);
            }
        }
    }
    /// A quantity whose unit fits the product.
    fn qty_for(&mut self, pr: &Product) -> (&'static str, &'static str, f64, Unit) {
        let fitting: Vec<_> = QTY.iter().filter(|q| q.3 == pr.unit).copied().collect();
        if fitting.is_empty() { self.pick(QTY) } else { *self.rng.pick(&fitting) }
    }
}

fn word(pr: &Product, s: Style) -> &'static str {
    match s {
        Style::Latin => pr.latin,
        Style::MixedScript => pr.latin,
        Style::Devanagari => pr.dev_english,
    }
}

fn q_word(q: (&'static str, &'static str, f64, Unit), s: Style) -> &'static str {
    match s {
        Style::Latin => q.0,
        _ => q.1,
    }
}

fn exp_item(pr: &Product, q: Option<(&str, &str, f64, Unit)>) -> ExpItem {
    ExpItem { name: pr.name.into(), quantity: q.map(|q| q.2), unit: q.map(|q| q.3) }
}

fn script(s: Style) -> &'static str {
    match s {
        Style::Latin => "mixed-latin",
        Style::MixedScript => "mixed-script",
        Style::Devanagari => "mixed-devanagari",
    }
}

fn one(g: &mut G, intent: Intent, s: Style) -> Case {
    let dv = !matches!(s, Style::Latin);
    match intent {
        Intent::LogSale => {
            let (a, b) = g.two();
            let (qa, qb) = (g.qty_for(a), g.qty_for(b));
            let (amt_l, amt_d, amt) = g.pick(AMOUNTS);
            let (wa, wb, qwa, qwb) = (word(a, s), word(b, s), q_word(qa, s), q_word(qb, s));
            let r = g.rng.next_f64();
            let (text, method) = if r < 0.35 {
                (if dv { format!("{qwa} {wa} और {qwb} {wb}, टोटल {amt_d} कैश") } else { format!("{qwa} {wa} aur {qwb} {wb}, total {amt_l} cash") }, PaymentMethod::Cash)
            } else if r < 0.7 {
                (if dv { format!("{qwa} {wa}, {qwb} {wb} दे दो, {amt_d} रुपये ऑनलाइन") } else { format!("{qwa} {wa}, {qwb} {wb} de do, {amt_l} rupees upi se") }, PaymentMethod::Upi)
            } else {
                (if dv { format!("customer ने लिया {qwa} {wa} और {qwb} {wb}, payment कैश {amt_d}") } else { format!("customer ne liya {qwa} {wa} and {qwb} {wb}, payment cash {amt_l}") }, PaymentMethod::Cash)
            };
            let mut c = blank_case(text, script(s), intent);
            c.amount = Some(amt);
            c.method = Some(method);
            c.items = Some(vec![exp_item(a, Some(qa)), exp_item(b, Some(qb))]);
            c
        }
        Intent::LogUdhaar => {
            let (cl, cd, cid) = g.pick(CUSTOMERS);
            let pr = g.product();
            let q = g.qty_for(pr);
            let (amt_l, amt_d, amt) = g.pick(AMOUNTS);
            let cw = if dv { cd } else { cl };
            let text = match (dv, g.coin()) {
                (false, true) => format!("{cw} ko {} {} diya, {amt_l} udhaar mein likho", q.0, pr.latin),
                (false, false) => format!("give {cw} {} {} on credit, {amt_l} rupees", q.0, pr.latin),
                (true, true) => format!("{cw} को {} {} दिया, {amt_d} उधार में लिखो", q.1, word(pr, s)),
                (true, false) => format!("{cw} के खाते में {amt_d} लिखो, {} {} credit पे", q.1, word(pr, s)),
            };
            let mut c = blank_case(text, script(s), intent);
            c.amount = Some(amt);
            c.customer = Some(cid.map(|id| ExpCustomer::Known(id.into())).unwrap_or(ExpCustomer::New));
            c.items = Some(vec![exp_item(pr, Some(q))]);
            c
        }
        Intent::SettleUdhaar => {
            let (cl, cd, cid) = g.pick(CUSTOMERS);
            let (amt_l, amt_d, amt) = g.pick(AMOUNTS);
            let cw = if dv { cd } else { cl };
            let online = g.coin();
            let text = match (dv, online) {
                (false, false) => format!("{cw} ne udhaar ke {amt_l} cash mein return kiye"),
                (false, true) => format!("{cw} paid {amt_l} online for his udhaar"),
                (true, false) => format!("{cw} ने उधार के {amt_d} कैश में जमा किए"),
                (true, true) => format!("{cw} ने {amt_d} ऑनलाइन pay किए उधार के"),
            };
            let mut c = blank_case(text, script(s), intent);
            c.amount = Some(amt);
            c.method = Some(if online { PaymentMethod::Upi } else { PaymentMethod::Cash });
            c.customer = Some(cid.map(|id| ExpCustomer::Known(id.into())).unwrap_or(ExpCustomer::New));
            c
        }
        Intent::LogRestock => {
            let pr = g.product();
            // a bulk quantity in the product's own unit
            let (bl, bd, bv) = match pr.unit {
                Unit::Kg => g.pick(&[("20 kg", "बीस किलो", 20.0), ("25 kg", "पच्चीस किलो", 25.0)][..]),
                Unit::L => g.pick(&[("12 litre", "बारह लीटर", 12.0), ("20 litre", "बीस लीटर", 20.0)][..]),
                Unit::Pcs => g.pick(&[("50 pieces", "पचास पीस", 50.0), ("24 pieces", "चौबीस पीस", 24.0)][..]),
                _ => g.pick(&[("10 packets", "दस पैकेट", 10.0), ("24 packets", "चौबीस पैकेट", 24.0)][..]),
            };
            let unit = pr.unit;
            let (amt_l, amt_d, amt) = g.pick(&[("2000", "2000", 2000.0), ("1500", "1500", 1500.0), ("3400", "3400", 3400.0)][..]);
            let text = match (dv, g.coin()) {
                (false, true) => format!("{bl} {} ka stock aaya, bill {amt_l}", pr.latin),
                (false, false) => format!("supplier ne bheja {bl} {}, {amt_l} rupees", pr.latin),
                (true, true) => format!("{bd} {} का stock आया, बिल {amt_d}", word(pr, s)),
                (true, false) => format!("supplier ने भेजा {bd} {}, {amt_d} रुपये", word(pr, s)),
            };
            let mut c = blank_case(text, script(s), intent);
            c.amount = Some(amt);
            c.items = Some(vec![ExpItem { name: pr.name.into(), quantity: Some(bv), unit: Some(unit) }]);
            c
        }
        Intent::LogExpense => {
            let (amt_l, amt_d, amt) = g.pick(&[("1500", "1500", 1500.0), ("4000", "4000", 4000.0), ("650", "650", 650.0)][..]);
            let text = match (dv, g.rng.next_f64()) {
                (false, r) if r < 0.5 => format!("electricity bill {amt_l} paid kiya"),
                (false, _) => format!("staff salary {amt_l} di cash mein"),
                (true, r) if r < 0.5 => format!("बिजली का bill {amt_d} भरा"),
                (true, _) => format!("दुकान का rent {amt_d} दिया"),
            };
            let mut c = blank_case(text, script(s), intent);
            c.amount = Some(amt);
            c
        }
        Intent::Query => {
            let r = g.rng.next_f64();
            let (text, metric, period) = if r < 0.35 {
                (if dv { "आज की total sale कितनी है".to_string() } else { "aaj ka total sale kitna hai".to_string() }, QueryMetric::Sales, Some(Period::Today))
            } else if r < 0.7 {
                (if dv { "this week सबसे ज़्यादा क्या बिका".to_string() } else { "this week sabse zyada kya bika".to_string() }, QueryMetric::TopItems, Some(Period::Week))
            } else {
                let (cl, cd, _) = g.pick(CUSTOMERS);
                (if dv { format!("{cd} का balance कितना है") } else { format!("{cl} ka balance kitna hai") }, QueryMetric::UdhaarTotal, None)
            };
            let mut c = blank_case(text, script(s), intent);
            c.metric = Some(metric);
            c.period = period;
            c
        }
        Intent::SetRate => {
            let known: Vec<&Product> = PRODUCTS.iter().filter(|p| p.known).collect();
            let pr = *g.rng.pick(&known);
            let rate = g.pick(&[55.0, 120.0, 48.0, 15.0][..]);
            let text = match (dv, g.coin()) {
                (false, true) => format!("{} ka new rate {rate} per kg kar do", pr.latin),
                (false, false) => format!("{} rate {rate} rupees update karo", pr.latin),
                (true, true) => format!("{} का new rate {rate} कर दो", word(pr, s)),
                (true, false) => format!("{} का रेट {rate} update करो", word(pr, s)),
            };
            let mut c = blank_case(text, script(s), intent);
            c.rates = Some(vec![(pr.name.into(), rate)]);
            c
        }
        _ => unreachable!(),
    }
}

pub fn generate(n: usize, _today: &str) -> Vec<Case> {
    let weights: &[(Intent, usize)] = &[
        (Intent::LogSale, 35), (Intent::LogUdhaar, 15), (Intent::SettleUdhaar, 12), (Intent::LogRestock, 12),
        (Intent::LogExpense, 8), (Intent::Query, 10), (Intent::SetRate, 8),
    ];
    let bag: Vec<Intent> = weights.iter().flat_map(|(i, w)| std::iter::repeat_n(*i, *w)).collect();
    let styles = [Style::Latin, Style::MixedScript, Style::Devanagari];
    let mut g = G { rng: SeededRng::new(31337) };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut attempts = 0;
    while out.len() < n && attempts < n * 60 {
        attempts += 1;
        let intent = *g.rng.pick(&bag);
        let s = *g.rng.pick(&styles);
        let c = one(&mut g, intent, s);
        if seen.insert(c.text.to_lowercase()) {
            out.push(c);
        }
    }
    out
}
