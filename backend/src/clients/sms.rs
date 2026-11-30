//! Sending the login code. For now: DEMO — the code is logged and returned to the app so it can be
//! shown on screen. Real SMS (MSG91 / AWS SNS) replaces `send` here and sets `shows_code` to false;
//! nothing else changes.
pub struct OtpSender {
    /// Demo mode: the app may show the code (no SMS is sent).
    pub shows_code: bool,
}

impl OtpSender {
    pub fn demo() -> Self {
        Self { shows_code: true }
    }

    pub async fn send(&self, phone: &str, code: &str) -> anyhow::Result<()> {
        tracing::info!(phone = %mask(phone), code, "login OTP (demo mode — no SMS sent)");
        Ok(())
    }
}

/// "98xxxxxx21" for logs.
fn mask(phone: &str) -> String {
    if phone.len() < 6 {
        return "x".repeat(phone.len());
    }
    format!("{}{}{}", &phone[..2], "x".repeat(phone.len() - 4), &phone[phone.len() - 2..])
}
