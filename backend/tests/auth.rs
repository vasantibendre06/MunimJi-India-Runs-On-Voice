//! Sign in with OTP, one shop per number, profile, and shop isolation. Needs DynamoDB Local on :8000.
mod common;

use munimji::clients::sms::OtpSender;
use munimji::config::DynamoConfig;
use munimji::db::client::create_client;
use munimji::db::table::{create_table, delete_table};
use munimji::domain::ShopType;
use munimji::repositories::{AuthRepo, Repos};
use munimji::services::auth::AuthService;
use munimji::services::profile::ProfileInput;
use munimji::services::Services;

#[tokio::test]
async fn otp_sign_in_creates_one_shop_per_number_and_shops_are_isolated() {
    let table = "munimji_test_auth";
    let db = create_client(&DynamoConfig { endpoint: "http://localhost:8000".into(), region: "ap-south-1".into(), table: table.into() }).await;
    delete_table(&db, table).await.expect("DynamoDB Local must be running on :8000");
    create_table(&db, table).await.unwrap();
    let auth = AuthService::new(AuthRepo::new(db.clone(), table), OtpSender::demo(), "9999999999", "demo");

    // Bad number, wrong code, then the right code.
    assert!(auth.request_otp("12345").await.is_err());
    let sent = auth.request_otp("+91 98765 43210").await.unwrap();
    let code = sent.dev_code.clone().expect("demo mode shows the code");
    assert_eq!(sent.phone, "9876543210");
    assert!(auth.request_otp("9876543210").await.is_err(), "no new code within 30 s");
    let wrong = if code == "000000" { "111111" } else { "000000" };
    assert!(auth.verify("9876543210", wrong).await.is_err());
    let a = auth.verify("9876543210", &code).await.unwrap();
    assert!(a.new_shop && a.shop_id.starts_with("s_"));
    assert!(auth.verify("9876543210", &code).await.is_err(), "a code works once");
    assert!(auth.session(&a.token).await.unwrap().is_some());

    // Same number again → same shop; another number → another shop; demo number → demo shop.
    let again_code = auth.request_otp("9876543210").await.unwrap().dev_code.unwrap();
    let again = auth.verify("9876543210", &again_code).await.unwrap();
    assert!(!again.new_shop);
    assert_eq!(again.shop_id, a.shop_id);
    let b_code = auth.request_otp("9123456780").await.unwrap().dev_code.unwrap();
    let b = auth.verify("9123456780", &b_code).await.unwrap();
    assert_ne!(a.shop_id, b.shop_id);
    let d_code = auth.request_otp("9999999999").await.unwrap().dev_code.unwrap();
    assert_eq!(auth.verify("9999999999", &d_code).await.unwrap().shop_id, "demo");

    // Profile + isolation: shop A's item and profile are invisible to shop B.
    let (ra, rb) = (Repos::new(db.clone(), table, &a.shop_id), Repos::new(db.clone(), table, &b.shop_id));
    let (sa, sb) = (Services::new(ra.clone(), "A"), Services::new(rb.clone(), "B"));
    let input = ProfileInput { owner_name: "Ramesh".into(), shop_name: "Ramesh Kirana".into(), address: "12 MG Road".into(), locality: "Kothrud".into(), shop_type: ShopType::Kirana };
    sa.profile.save("9876543210", input).await.unwrap();
    ra.commit(vec![ra.stock.put_op(&munimji::domain::StockItem::new("pyaaz", munimji::domain::Unit::Kg)).unwrap()]).await.unwrap();
    assert_eq!(sa.profile.get().await.unwrap().unwrap().locality, "Kothrud");
    assert!(sb.profile.get().await.unwrap().is_none());
    assert!(rb.stock.by_item("pyaaz").await.unwrap().is_none(), "shop B must not see shop A's items");

    // Sign out ends the session.
    auth.sign_out(&a.token).await.unwrap();
    assert!(auth.session(&a.token).await.unwrap().is_none());
    let _ = delete_table(&db, table).await;
}
