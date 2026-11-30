//! Sign in with mobile number + OTP. One mobile number = one shop (created on first sign-in).
//! Codes: 6 digits, valid 5 minutes, 5 tries, a new code at most every 30 seconds; only a salted
//! hash is stored. Sessions are random 256-bit tokens.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use serde::Serialize;

use crate::clients::sms::OtpSender;
use crate::domain::{OtpChallenge, Session, Spoken, User};
use crate::error::{AppError, AppResult};
use crate::repositories::AuthRepo;
use crate::utils::ids::{new_shop_id, otp_code, session_token};
use crate::utils::time::ist_timestamp;

const VALID_SECS: i64 = 300;
const RESEND_AFTER_SECS: i64 = 30;
const MAX_ATTEMPTS: u32 = 5;

pub struct AuthService {
    repo: AuthRepo,
    sender: OtpSender,
    /// This number signs in to the existing demo shop (hackathon data).
    demo_phone: String,
    demo_shop: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpSent {
    pub phone: String,
    pub expires_in: i64,
    /// Demo mode only: the code, so the app can show it (no SMS yet).
    pub dev_code: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedIn {
    pub token: String,
    pub shop_id: String,
    pub phone: String,
    /// First sign-in of this number: a new, empty shop was created.
    pub new_shop: bool,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn hash(salt: &str, code: &str) -> String {
    let mut h = DefaultHasher::new();
    (salt, code).hash(&mut h);
    format!("{:016x}", h.finish())
}

fn bad(code: &'static str, show: &str, say: &str, en: &str) -> AppError {
    AppError::bad_request(code, show, Some(Spoken::new(show, say).en(en)))
}

/// "+91 98765-43210" → "9876543210". Indian mobiles: 10 digits starting 6–9.
pub fn normalize_phone(raw: &str) -> AppResult<String> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    let p = if digits.len() > 10 { digits[digits.len() - 10..].to_string() } else { digits };
    if p.len() == 10 && p.starts_with(['6', '7', '8', '9']) {
        Ok(p)
    } else {
        Err(bad("bad_phone", "Sahi 10 ankon ka mobile number daaliye.", "सही दस अंकों का मोबाइल नंबर डालिए।", "Please enter a valid 10-digit mobile number."))
    }
}

impl AuthService {
    pub fn new(repo: AuthRepo, sender: OtpSender, demo_phone: impl Into<String>, demo_shop: impl Into<String>) -> Self {
        Self { repo, sender, demo_phone: demo_phone.into(), demo_shop: demo_shop.into() }
    }

    pub async fn request_otp(&self, raw_phone: &str) -> AppResult<OtpSent> {
        let phone = normalize_phone(raw_phone)?;
        if let Some(prev) = self.repo.otp(&phone).await?
            && now() - prev.sent_at < RESEND_AFTER_SECS
        {
            return Err(bad("otp_wait", "Thoda ruk kar naya code maangiye (30 second).", "थोड़ा रुककर नया कोड माँगिए।", "Please wait 30 seconds before asking for a new code."));
        }
        let code = otp_code();
        let salt = session_token()[..16].to_string();
        let t = now();
        self.repo.put_otp(&OtpChallenge { phone: phone.clone(), code_hash: hash(&salt, &code), salt, sent_at: t, expires_at: t + VALID_SECS, attempts: 0 }).await?;
        self.sender.send(&phone, &code).await?;
        Ok(OtpSent { phone, expires_in: VALID_SECS, dev_code: self.sender.shows_code.then_some(code) })
    }

    pub async fn verify(&self, raw_phone: &str, code: &str) -> AppResult<SignedIn> {
        let phone = normalize_phone(raw_phone)?;
        let Some(mut otp) = self.repo.otp(&phone).await? else {
            return Err(bad("otp_missing", "Pehle code mangaiye.", "पहले कोड मँगाइए।", "Please request a code first."));
        };
        if now() > otp.expires_at || otp.attempts >= MAX_ATTEMPTS {
            self.repo.delete_otp(&phone).await?;
            return Err(bad("otp_expired", "Code purana ho gaya. Naya code mangaiye.", "कोड पुराना हो गया। नया कोड मँगाइए।", "The code has expired. Please request a new one."));
        }
        if hash(&otp.salt, code.trim()) != otp.code_hash {
            otp.attempts += 1;
            self.repo.put_otp(&otp).await?;
            return Err(bad("otp_wrong", "Code galat hai. Dobara daaliye.", "कोड गलत है। दोबारा डालिए।", "Wrong code. Please try again."));
        }
        self.repo.delete_otp(&phone).await?;
        let (user, new_shop) = match self.repo.user(&phone).await? {
            Some(u) => (u, false),
            None => {
                let shop_id = if phone == self.demo_phone { self.demo_shop.clone() } else { new_shop_id() };
                let u = User { phone: phone.clone(), shop_id, created_at: ist_timestamp() };
                self.repo.put_user(&u).await?;
                let fresh = u.shop_id != self.demo_shop;
                (u, fresh)
            }
        };
        let token = session_token();
        self.repo.put_session(&Session { token: token.clone(), phone: phone.clone(), shop_id: user.shop_id.clone(), created_at: ist_timestamp() }).await?;
        Ok(SignedIn { token, shop_id: user.shop_id, phone, new_shop })
    }

    pub async fn session(&self, token: &str) -> anyhow::Result<Option<Session>> {
        self.repo.session(token).await
    }

    pub async fn sign_out(&self, token: &str) -> anyhow::Result<()> {
        self.repo.delete_session(token).await
    }

    pub async fn all_shops(&self) -> anyhow::Result<Vec<String>> {
        let mut shops: Vec<String> = self.repo.all_users().await?.into_iter().map(|u| u.shop_id).collect();
        shops.sort();
        shops.dedup();
        Ok(shops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_are_normalised() {
        assert_eq!(normalize_phone("+91 98765-43210").unwrap(), "9876543210");
        assert_eq!(normalize_phone("09876543210").unwrap(), "9876543210");
        assert!(normalize_phone("12345").is_err());
        assert!(normalize_phone("1234567890").is_err(), "must start 6–9");
    }
}
