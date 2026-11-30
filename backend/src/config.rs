//! Single source of configuration. Read once at startup; nothing else reads env vars.
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct DynamoConfig {
    /// DynamoDB Local URL. Empty string = real AWS DynamoDB.
    pub endpoint: String,
    pub region: String,
    pub table: String,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub shop_id: String,
    pub shop_name: String,
    pub dynamo: DynamoConfig,
    /// Directory holding `model.onnx` and `tokenizer.json`.
    pub model_dir: PathBuf,
    /// Local transliteration service (backend/xlit) for spelling new item names.
    pub xlit_url: String,
    /// Signing in with this number opens the demo shop (`shop_id`) with the hackathon data.
    pub demo_phone: String,
}

fn var(name: &str, default: &str) -> String {
    std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string())
}

impl Config {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();
        Self {
            port: var("PORT", "4000").parse().unwrap_or(4000),
            shop_id: var("SHOP_ID", "demo"),
            shop_name: var("SHOP_NAME", "Shubh Kirana Store"),
            dynamo: DynamoConfig {
                // Unlike other vars, an explicitly empty DYNAMO_ENDPOINT means "use AWS".
                endpoint: std::env::var("DYNAMO_ENDPOINT").unwrap_or_else(|_| "http://localhost:8000".into()),
                region: var("AWS_REGION", "ap-south-1"),
                table: var("DYNAMO_TABLE", "munimji"),
            },
            model_dir: PathBuf::from(var(
                "MODEL_DIR",
                concat!(env!("CARGO_MANIFEST_DIR"), "/models/multilingual-e5-base"),
            )),
            xlit_url: var("XLIT_URL", "http://127.0.0.1:4100"),
            demo_phone: var("DEMO_PHONE", "9999999999"),
        }
    }
}
