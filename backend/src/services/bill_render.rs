//! Bill formats. Pure functions of (bill, shop name):
//! - `receipt_text`: 32 columns for 58 mm Bluetooth thermal printers (ESC/POS), also used for WhatsApp.
//! - `sms_text`: one short message for basic phones.
//! - `html`: printable/shareable page; the app turns it into a PDF.
use crate::domain::{Bill, BillStatus, EntryItem, Unit};
use crate::utils::format::{format_number, indian_grouping, item_text};
use crate::utils::units::to_stock_unit;

pub const RECEIPT_WIDTH: usize = 32;

fn center(s: &str) -> String {
    let len = s.chars().count();
    if len >= RECEIPT_WIDTH {
        return s.to_string();
    }
    format!("{}{s}", " ".repeat((RECEIPT_WIDTH - len) / 2))
}

/// "TOTAL" ............ "Rs 240" on one line.
fn row(left: &str, right: &str) -> String {
    let gap = RECEIPT_WIDTH.saturating_sub(left.chars().count() + right.chars().count()).max(1);
    format!("{left}{}{right}", " ".repeat(gap))
}

fn rs(n: f64) -> String {
    format!("Rs {}", indian_grouping(n))
}

/// "2026-11-29 18:30:05" → "29-11-2026 18:30"
fn display_time(ts: &str) -> String {
    if ts.len() < 16 {
        return ts.to_string();
    }
    format!("{}-{}-{} {}", &ts[8..10], &ts[5..7], &ts[0..4], &ts[11..16])
}

/// Short unit for bill columns.
fn unit_short(u: Unit) -> &'static str {
    match u {
        Unit::Kg => "kg",
        Unit::G => "g",
        Unit::L => "l",
        Unit::Ml => "ml",
        Unit::Pcs => "pc",
        Unit::Pack => "pkt",
        Unit::Dozen => "dozen",
    }
}

/// One bill line's columns: (rate "45/kg", qty "2 kg", amount "90"). A quantity is shown in the unit the
/// rate is per when that reads better (144 pcs priced per dozen → "12 dozen").
fn columns(it: &EntryItem) -> (String, String, String) {
    let rate = match it.rate {
        Some(r) => match it.rate_unit {
            Some(u) => format!("{}/{}", indian_grouping(r), unit_short(u)),
            None => indian_grouping(r),
        },
        None => "-".into(),
    };
    let qty = match (it.quantity, it.unit) {
        (Some(q), Some(u)) => match it.rate_unit.filter(|ru| *ru == Unit::Dozen && u != Unit::Dozen) {
            Some(ru) => to_stock_unit(Some(q), Some(u), ru).map(|d| format!("{} dozen", format_number(d))).unwrap_or_else(|| format!("{} {}", format_number(q), unit_short(u))),
            None => format!("{} {}", format_number(q), unit_short(u)),
        },
        (Some(q), None) => format_number(q),
        _ => "-".into(),
    };
    let amount = it.line_total.map(indian_grouping).unwrap_or_else(|| "-".into());
    (rate, qty, amount)
}

/// "   45/kg        2 kg         90" — rate | qty | amount in 32 columns.
fn column_row(rate: &str, qty: &str, amount: &str) -> String {
    format!("   {rate:<12}{qty:<9}{amount:>8}")
}

/// The discount (positive ₹), if the bill has one.
fn discount(b: &Bill) -> Option<f64> {
    b.adjustment.filter(|a| *a < 0.0).map(f64::abs)
}

pub fn status_line(status: BillStatus) -> &'static str {
    match status {
        BillStatus::PaidUpi => "PAID - UPI",
        BillStatus::PaidCash => "PAID - CASH",
        BillStatus::Udhaar => "*** UDHAAR - NOT PAID ***",
        BillStatus::Cancelled => "*** CANCELLED ***",
    }
}

pub fn receipt_text(b: &Bill, shop: &str) -> String {
    let line = "-".repeat(RECEIPT_WIDTH);
    let mut out = vec![center(&shop.to_uppercase()), line.clone()];
    out.push(format!("Bill: {}", b.bill_no));
    out.push(format!("Date: {}", display_time(&b.created_at)));
    if let Some(c) = &b.customer_name {
        out.push(format!("Customer: {c}"));
    }
    out.push(line.clone());
    // Sr. No. | Item, then Rate | Qty | Amount under it (32 columns don't fit five side by side).
    out.push("#  Item".into());
    out.push(column_row("Rate (Rs)", "Qty", "Amount"));
    out.push(line.clone());
    if b.items.is_empty() {
        out.push("1  Saaman".into());
    }
    for (n, it) in b.items.iter().enumerate() {
        out.push(format!("{:<3}{}", n + 1, it.name));
        let (rate, qty, amount) = columns(it);
        out.push(column_row(&rate, &qty, &amount));
    }
    out.push(line.clone());
    if let Some(adj) = b.adjustment {
        out.push(row("Subtotal", &rs(b.subtotal.unwrap_or(b.total - adj))));
        match discount(b) {
            Some(d) => out.push(row("Discount", &format!("-{}", rs(d)))),
            None => out.push(row("Extra", &format!("+{}", rs(adj)))),
        }
    }
    match b.status {
        BillStatus::Udhaar => {
            out.push(row("Aaj ka", &rs(b.total)));
            if let Some(prev) = b.previous_balance {
                out.push(row("Pichla baaki", &rs(prev)));
            }
            if let Some(owed) = b.total_owed {
                out.push(row("KUL BAAKI", &rs(owed)));
            }
        }
        _ => out.push(row("TOTAL", &rs(b.total))),
    }
    out.push(center(status_line(b.status)));
    out.push(line);
    out.push(center("Dhanyavaad! Phir padhariye"));
    out.push(center("MunimJi"));
    out.join("\n")
}

pub fn sms_text(b: &Bill, shop: &str) -> String {
    let items: Vec<String> = b.items.iter().map(|i| item_text(&i.name, i.quantity, i.unit)).collect();
    let items = if items.is_empty() { String::new() } else { format!(" {}.", items.join(", ")) };
    let money = match b.status {
        BillStatus::Udhaar => format!("{} UDHAAR - NOT PAID. Kul baaki {}", rs(b.total), rs(b.total_owed.unwrap_or(b.total))),
        BillStatus::Cancelled => format!("{} CANCELLED", rs(b.total)),
        BillStatus::PaidUpi => format!("{} PAID (UPI)", rs(b.total)),
        BillStatus::PaidCash => format!("{} PAID (Cash)", rs(b.total)),
    };
    let disc = discount(b).map(|d| format!(" Discount {}.", rs(d))).unwrap_or_default();
    format!("{shop}: Bill {}.{items}{disc} {money}. {}", b.bill_no, display_time(&b.created_at))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn html(b: &Bill, shop: &str) -> String {
    let items: String = b
        .items
        .iter()
        .enumerate()
        .map(|(n, i)| {
            let (rate, qty, amount) = columns(i);
            let rate = if rate == "-" { rate } else { format!("₹{rate}") };
            let amount = if amount == "-" { amount } else { format!("₹{amount}") };
            format!("<tr><td>{}</td><td>{}</td><td class=num>{}</td><td class=num>{}</td><td class=num>{}</td></tr>", n + 1, esc(&i.name), esc(&rate), esc(&qty), esc(&amount))
        })
        .collect();
    let adjustment = b
        .adjustment
        .map(|a| {
            let sub = b.subtotal.unwrap_or(b.total - a);
            let (label, sign) = if a < 0.0 { ("Discount", "−") } else { ("Extra", "+") };
            format!("<div class=row><span>Subtotal</span><span>{}</span></div><div class='row disc'><span>{label}</span><span>{sign}{}</span></div>", rs(sub), rs(a.abs()))
        })
        .unwrap_or_default();
    let customer = b.customer_name.as_deref().map(|c| format!("<div>Customer: <b>{}</b></div>", esc(c))).unwrap_or_default();
    let money = match b.status {
        BillStatus::Udhaar => format!(
            "<div class=row><span>Aaj ka</span><span>{}</span></div>{}{}",
            rs(b.total),
            b.previous_balance.map(|p| format!("<div class=row><span>Pichla baaki</span><span>{}</span></div>", rs(p))).unwrap_or_default(),
            b.total_owed.map(|o| format!("<div class='row total'><span>Kul baaki</span><span>{}</span></div>", rs(o))).unwrap_or_default(),
        ),
        _ => format!("<div class='row total'><span>Total</span><span>{}</span></div>", rs(b.total)),
    };
    let status_class = match b.status {
        BillStatus::Udhaar => "due",
        BillStatus::Cancelled => "cancelled",
        _ => "paid",
    };
    format!(
        r#"<!doctype html><html lang="hi"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{bill_no}</title>
<style>
body{{font-family:"Noto Sans Devanagari","Noto Sans",system-ui,sans-serif;max-width:360px;margin:16px auto;padding:16px;color:#111;background:#fff}}
h1{{font-size:20px;text-align:center;margin:0 0 4px}} .meta{{font-size:13px;color:#444;border-bottom:1px dashed #999;padding-bottom:8px;margin-bottom:8px}}
table{{width:100%;border-collapse:collapse;font-size:13px;margin:8px 0}} th,td{{padding:4px 3px;border-bottom:1px solid #eee;text-align:left;vertical-align:top}} th{{background:#eef5ff;font-weight:700}} .num{{text-align:right;white-space:nowrap}} .row{{display:flex;justify-content:space-between;font-size:15px;margin:4px 0}} .disc{{color:#137333}}
.total{{font-weight:700;font-size:18px;border-top:1px dashed #999;padding-top:6px}}
.status{{text-align:center;font-weight:700;margin:12px 0;padding:6px;border-radius:6px}}
.paid{{background:#e6f4ea;color:#137333}} .due{{background:#fce8e6;color:#a50e0e}} .cancelled{{background:#eee;color:#555;text-decoration:line-through}}
.foot{{text-align:center;font-size:12px;color:#666;margin-top:12px}}
</style></head><body>
<h1>{shop}</h1>
<div class=meta><div>Bill: <b>{bill_no}</b></div><div>Date: {date}</div>{customer}</div>
<table><thead><tr><th>Sr.</th><th>Item</th><th class=num>Rate</th><th class=num>Qty</th><th class=num>Total</th></tr></thead><tbody>{items}</tbody></table>
{adjustment}
{money}
<div class="status {status_class}">{status}</div>
<div class=foot>Dhanyavaad! Phir padhariye · MunimJi</div>
</body></html>"#,
        bill_no = esc(&b.bill_no),
        shop = esc(shop),
        date = display_time(&b.created_at),
        status = status_line(b.status),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{EntryItem, Unit};

    fn bill(status: BillStatus) -> Bill {
        Bill {
            bill_no: "MJ-000042".into(),
            entry_id: "e1".into(),
            status,
            customer_id: Some("c_sharma".into()),
            customer_name: Some("Sharma ji".into()),
            customer_phone: None,
            items: vec![EntryItem::new("chawal", Some(2.0), Some(Unit::Kg)), EntryItem::new("tel", None, None)],
            subtotal: None,
            adjustment: None,
            total: 350.0,
            previous_balance: Some(500.0),
            total_owed: Some(850.0),
            created_at: "2026-11-29 18:30:05".into(),
            cancelled_by: None,
            deliveries: vec![],
        }
    }

    #[test]
    fn receipt_fits_58mm_and_shows_udhaar() {
        let t = receipt_text(&bill(BillStatus::Udhaar), "Shubh Kirana Store");
        assert!(t.lines().all(|l| l.chars().count() <= RECEIPT_WIDTH), "{t}");
        assert!(t.contains("1  chawal") && t.contains("2 kg") && t.contains("KUL BAAKI") && t.contains("Rs 850") && t.contains("NOT PAID"), "{t}");
        assert!(sms_text(&bill(BillStatus::Udhaar), "Shubh").contains("UDHAAR - NOT PAID. Kul baaki Rs 850"));
    }

    #[test]
    fn priced_lines_and_discount() {
        let mut b = bill(BillStatus::PaidCash);
        b.items = vec![
            EntryItem { rate: Some(100.0), line_total: Some(200.0), rate_unit: Some(Unit::Kg), ..EntryItem::new("basmati chawal", Some(2.0), Some(Unit::Kg)) },
            EntryItem { rate: Some(120.0), line_total: Some(1440.0), rate_unit: Some(Unit::Dozen), ..EntryItem::new("aam", Some(144.0), Some(Unit::Pcs)) },
        ];
        b.total = 1610.0;
        b.subtotal = Some(1640.0);
        b.adjustment = Some(-30.0);
        let t = receipt_text(&b, "Shop");
        println!("{t}");
        assert!(t.lines().all(|l| l.chars().count() <= RECEIPT_WIDTH), "{t}");
        assert!(t.contains("1  basmati chawal") && t.contains("100/kg") && t.contains("2 kg") && t.contains("200"), "{t}");
        assert!(t.contains("2  aam") && t.contains("120/dozen") && t.contains("12 dozen") && t.contains("1,440"), "{t}");
        assert!(t.contains("Subtotal") && t.contains("Discount") && t.contains("-Rs 30") && t.contains("Rs 1,610"), "{t}");
        let h = html(&b, "Shop");
        assert!(h.contains("<th>Sr.</th>") && h.contains("₹120/dozen") && h.contains("Discount"), "html");
    }

    #[test]
    fn paid_bill_has_total_not_balance() {
        let t = receipt_text(&bill(BillStatus::PaidUpi), "Shop");
        assert!(t.contains("TOTAL") && t.contains("PAID - UPI") && !t.contains("KUL BAAKI"), "{t}");
    }
}
