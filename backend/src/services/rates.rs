//! Selling rates: today's rate card (daily reminder), confirming unchanged rates, rate history.
//! Rates are changed through the ledger (spoken "basmati 110" → SetRate) so every change is logged.
use serde::Serialize;

use crate::domain::{RateChange, Spoken, Unit};
use crate::repositories::Repos;
use crate::utils::format::rupees;
use crate::utils::time::ist_day;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateRow {
    pub item: String,
    pub name_hi: Option<String>,
    pub family: Option<String>,
    pub variant: Option<String>,
    pub unit: Unit,
    pub rate: Option<f64>,
    pub rate_on: Option<String>,
    pub checked_today: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateCard {
    pub today: String,
    /// True when any rate hasn't been set or confirmed today → show the card and ask.
    pub needs_check: bool,
    pub items: Vec<RateRow>,
    pub prompt: Spoken,
}

#[derive(Clone)]
pub struct RatesService {
    repos: Repos,
}

impl RatesService {
    pub fn new(repos: Repos) -> Self {
        Self { repos }
    }

    pub async fn card(&self) -> anyhow::Result<RateCard> {
        let today = ist_day(0);
        let mut items: Vec<RateRow> = self
            .repos
            .stock
            .all()
            .await?
            .into_iter()
            .map(|s| RateRow {
                checked_today: s.rate_on.as_deref() == Some(today.as_str()),
                item: s.item,
                name_hi: s.name_hi,
                family: s.family,
                variant: s.variant,
                unit: s.unit,
                rate: s.rate,
                rate_on: s.rate_on,
            })
            .collect();
        items.sort_by(|a, b| a.family.clone().unwrap_or_else(|| a.item.clone()).cmp(&b.family.clone().unwrap_or_else(|| b.item.clone())).then(a.item.cmp(&b.item)));
        let needs_check = items.iter().any(|r| !r.checked_today);
        let missing = items.iter().filter(|r| r.rate.is_none()).count();
        let sample: Vec<String> = items.iter().filter_map(|r| r.rate.map(|v| format!("{} {}/{}", r.item, rupees(v), r.unit.as_str()))).take(3).collect();
        let prompt = Spoken::new(
            format!(
                "Aaj ke rate dekh lijiye ({}…){}. Koi badla ho to boliye, jaise \"basmati 110\". Nahi to \"sab theek\".",
                sample.join(", "),
                if missing > 0 { format!(" {missing} cheezon ka rate nahi hai") } else { String::new() }
            ),
            "आज के रेट देख लीजिए। कोई बदला हो तो बोलिए, जैसे बासमती एक सौ दस। नहीं तो बोलिए सब ठीक।",
        )
        .en("Please check today's rates. If any changed, say it, like \"basmati 110\". Otherwise say \"all fine\".");
        Ok(RateCard { today, needs_check, items, prompt })
    }

    /// "Sab theek": every current rate counts as checked today.
    pub async fn confirm_all(&self) -> anyhow::Result<usize> {
        let today = ist_day(0);
        let mut ops = Vec::new();
        for s in self.repos.stock.all().await?.into_iter().filter(|s| s.rate.is_some() && s.rate_on.as_deref() != Some(today.as_str())) {
            ops.push(self.repos.stock.confirm_rate_op(&s.item, &today)?);
        }
        let n = ops.len();
        for chunk in ops.chunks(25) {
            self.repos.commit(chunk.to_vec()).await.map_err(|e| anyhow::anyhow!("{e}"))?;
        }
        Ok(n)
    }

    /// Morning rate screen: save every changed price (stock rate + history row), then confirm the
    /// unchanged ones for today. Returns (changed, confirmed).
    pub async fn save_today(&self, rates: &[(String, f64)]) -> anyhow::Result<(usize, usize)> {
        let today = ist_day(0);
        let now = crate::utils::time::ist_timestamp();
        let mut changed = 0;
        for (item, rate) in rates {
            let Some(stock) = self.repos.stock.by_item(item).await? else { continue };
            if *rate <= 0.0 || stock.rate == Some(*rate) {
                continue;
            }
            let ops = vec![
                self.repos.stock.set_rate_op(item, *rate, &today)?,
                self.repos.rates.put_op(&RateChange { item: item.clone(), rate: *rate, unit: stock.unit, previous: stock.rate, on: today.clone(), at: now.clone() })?,
            ];
            self.repos.commit(ops).await.map_err(|e| anyhow::anyhow!("{e}"))?;
            changed += 1;
        }
        Ok((changed, self.confirm_all().await?))
    }

    pub async fn history(&self, item: Option<&str>) -> anyhow::Result<Vec<RateChange>> {
        match item {
            Some(i) => self.repos.rates.history(i).await,
            None => self.repos.rates.all().await,
        }
    }
}
