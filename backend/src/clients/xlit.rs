//! Client for the local transliteration service (backend/xlit, IndicXlit): Hindi-script word →
//! candidate Roman spellings. Used only to NAME new items. Cached; 300 ms timeout; if the service
//! is down the caller falls back to its own converter, so a sale is never blocked by it.
//! The service runs on this machine, so a plain HTTP/1.1 request over a TCP socket is enough.
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const TIMEOUT: Duration = Duration::from_millis(300);

pub struct XlitClient {
    /// "127.0.0.1:4100"
    addr: String,
    cache: Mutex<HashMap<String, Vec<String>>>,
}

#[derive(Deserialize)]
struct Response {
    results: HashMap<String, Vec<String>>,
}

impl XlitClient {
    /// `url` like "http://127.0.0.1:4100".
    pub fn new(url: &str) -> Self {
        let addr = url.trim_start_matches("http://").trim_end_matches('/').to_string();
        Self { addr, cache: Mutex::default() }
    }

    /// Candidates per word, best first. Words the service couldn't answer are simply missing.
    pub async fn romanize(&self, words: &[String]) -> HashMap<String, Vec<String>> {
        let mut out = HashMap::new();
        let mut ask = Vec::new();
        if let Ok(cache) = self.cache.lock() {
            for w in words {
                match cache.get(w) {
                    Some(c) => {
                        out.insert(w.clone(), c.clone());
                    }
                    None => ask.push(w.clone()),
                }
            }
        }
        if ask.is_empty() {
            return out;
        }
        match tokio::time::timeout(TIMEOUT, self.post(&ask)).await {
            Ok(Ok(results)) => {
                if let Ok(mut cache) = self.cache.lock() {
                    cache.extend(results.iter().map(|(w, c)| (w.clone(), c.clone())));
                }
                out.extend(results);
            }
            Ok(Err(e)) => tracing::debug!(error = %e, "xlit unavailable — using the built-in converter"),
            Err(_) => tracing::debug!("xlit timed out — using the built-in converter"),
        }
        out
    }

    async fn post(&self, words: &[String]) -> anyhow::Result<HashMap<String, Vec<String>>> {
        let body = serde_json::to_vec(&serde_json::json!({ "words": words }))?;
        let mut stream = TcpStream::connect(&self.addr).await?;
        let head = format!(
            "POST /romanize HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.addr,
            body.len()
        );
        stream.write_all(head.as_bytes()).await?;
        stream.write_all(&body).await?;
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await?;
        let text = String::from_utf8(raw)?;
        let (status, rest) = text.split_once("\r\n").ok_or_else(|| anyhow::anyhow!("no status line"))?;
        anyhow::ensure!(status.contains(" 200 "), "xlit: {status}");
        let json = rest.split_once("\r\n\r\n").map(|(_, b)| b).ok_or_else(|| anyhow::anyhow!("no body"))?;
        Ok(serde_json::from_str::<Response>(json)?.results)
    }
}
