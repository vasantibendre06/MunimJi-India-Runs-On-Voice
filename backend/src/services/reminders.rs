//! Owner-set reminders. Udhaar reminders fire on their date with a polite Hindi draft; nothing is
//! sent until the owner approves ("bhej do"). WhatsApp delivery is mocked.
use serde::Serialize;

use super::udhaar::UdhaarService;
use crate::domain::{Reminder, ReminderKind, ReminderStatus, Spoken};
use crate::repositories::Repos;
use crate::utils::format::{indian_grouping, rupees, rupees_hi};
use crate::utils::time::ist_day;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerBrief {
    pub id: String,
    pub name: String,
    pub name_hi: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MessageDraft {
    pub hi: String,
    pub latin: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderView {
    #[serde(flatten)]
    pub reminder: Reminder,
    pub customer: Option<CustomerBrief>,
    pub balance: Option<f64>,
    pub prompt: Option<Spoken>,
    pub draft: Option<MessageDraft>,
}

#[derive(Debug, Serialize)]
pub struct Delivery {
    pub channel: &'static str,
    pub status: &'static str,
    pub to: Option<String>,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct SendResult {
    pub reminder: ReminderView,
    pub delivery: Delivery,
}

#[derive(Clone)]
pub struct RemindersService {
    repos: Repos,
    udhaar: UdhaarService,
    shop_name: String,
}

impl RemindersService {
    pub fn new(repos: Repos, udhaar: UdhaarService, shop_name: String) -> Self {
        Self { repos, udhaar, shop_name }
    }

    async fn decorate(&self, r: Reminder) -> anyhow::Result<ReminderView> {
        let (ReminderKind::Udhaar, Some(cid)) = (r.kind, r.customer_id.clone()) else {
            return Ok(ReminderView { reminder: r, customer: None, balance: None, prompt: None, draft: None });
        };
        let customer = self.repos.customers.by_id(&cid).await?;
        let balance = self.udhaar.balance(&cid).await?;
        let amount = r.amount.unwrap_or(balance);
        let name = customer.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| "Customer".into());
        let name_hi = customer.as_ref().and_then(|c| c.name_hi.clone()).unwrap_or_else(|| name.clone());
        let amt = indian_grouping(amount);
        let shop = &self.shop_name;
        Ok(ReminderView {
            prompt: Some(Spoken::new(
                format!("{name} ka {} aaj yaad dilana tha. Message bhejun?", rupees(amount)),
                format!("{name_hi} का {} आज याद दिलाना था। मैसेज भेजूँ?", rupees_hi(amount)),
            )
            .en(format!("Today is the day to remind {name} about {}. Send the message?", rupees(amount)))),
            draft: Some(MessageDraft {
                hi: format!("नमस्ते {name_hi}, {shop} की तरफ़ से याद दिला रहे हैं कि आपके ₹{amt} बाकी हैं। सुविधा हो तो चुका दीजिए। धन्यवाद 🙏"),
                latin: format!("Namaste {name}, {shop} ki taraf se yaad dila rahe hain ki aapke Rs {amt} baaki hain. Suvidha ho to chuka dijiye. Dhanyavaad 🙏"),
            }),
            customer: customer.map(|c| CustomerBrief { id: c.id, name: c.name, name_hi: c.name_hi, phone: c.phone }),
            balance: Some(balance),
            reminder: r,
        })
    }

    pub async fn list(&self) -> anyhow::Result<Vec<ReminderView>> {
        let mut all = self.repos.reminders.all().await?;
        let rank = |r: &Reminder| if r.status == ReminderStatus::Pending { 0 } else { 1 };
        all.sort_by(|a, b| {
            rank(a).cmp(&rank(b)).then_with(|| a.remind_on.as_deref().unwrap_or("9999").cmp(b.remind_on.as_deref().unwrap_or("9999")))
        });
        let mut out = Vec::with_capacity(all.len());
        for r in all {
            out.push(self.decorate(r).await?);
        }
        Ok(out)
    }

    /// Udhaar reminders whose day has come.
    pub async fn due(&self) -> anyhow::Result<Vec<ReminderView>> {
        let today = ist_day(0);
        let mut out = Vec::new();
        for r in self.repos.reminders.all().await? {
            let is_due = r.kind == ReminderKind::Udhaar && r.status == ReminderStatus::Pending && r.remind_on.as_deref().is_some_and(|d| d <= today.as_str());
            if is_due {
                out.push(self.decorate(r).await?);
            }
        }
        Ok(out)
    }

    /// Mock WhatsApp send: marks the reminder sent and returns what was "sent (mock)".
    pub async fn send(&self, id: &str) -> anyhow::Result<Option<SendResult>> {
        let Some(r) = self.repos.reminders.by_id(id).await? else { return Ok(None) };
        let mut view = self.decorate(r).await?;
        self.repos.reminders.set_status(id, ReminderStatus::Sent).await?;
        view.reminder.status = ReminderStatus::Sent;
        let delivery = Delivery {
            channel: "whatsapp",
            status: "sent (mock)",
            to: view.customer.as_ref().and_then(|c| c.phone.clone()),
            text: view.draft.as_ref().map(|d| d.hi.clone()).unwrap_or_default(),
        };
        Ok(Some(SendResult { reminder: view, delivery }))
    }

    pub async fn dismiss(&self, id: &str) -> anyhow::Result<bool> {
        if self.repos.reminders.by_id(id).await?.is_none() {
            return Ok(false);
        }
        self.repos.reminders.set_status(id, ReminderStatus::Dismissed).await?;
        Ok(true)
    }
}
