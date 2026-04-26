use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// A user-friendly rate response that includes currency codes instead of IDs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateResponse {
    pub date: NaiveDate,
    pub from: String,
    pub to: String,
    pub rate: f64,
}
