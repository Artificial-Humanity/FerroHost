//! Antigravity language-server quota responses and quota override fields.

use serde_json::Value;

/// Plan and raw windows from an Antigravity compatibility quota override.
#[derive(Debug)]
pub struct OverrideAllowance<'a> {
    pub tier: Option<&'a str>,
    pub primary: Option<&'a Value>,
    pub weekly: Option<&'a Value>,
    pub primary_default_minutes: Option<u64>,
}

/// The first matching shape is authoritative, including null or malformed fields.
pub fn override_allowance(value: &Value) -> OverrideAllowance<'_> {
    let (root, primary_key, weekly_key, primary_default_minutes) =
        if let Some(allowance) = value.get("allowance") {
            (allowance, "window", "weekly", None)
        } else if value.get("window").is_some() || value.get("weekly").is_some() {
            (value, "window", "weekly", None)
        } else {
            (value, "primary_window", "secondary_window", Some(300))
        };
    OverrideAllowance {
        tier: root
            .get("tier")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty()),
        primary: root.get(primary_key),
        weekly: root.get(weekly_key),
        primary_default_minutes,
    }
}

/// One bucket from `RetrieveUserQuotaSummary`.
#[derive(Debug)]
pub struct QuotaBucket {
    pub id: String,
    pub window: String,
    pub used_percent: f64,
    pub reset_time: Option<String>,
}

/// One model's `quotaInfo` from `GetUserStatus`.
#[derive(Debug)]
pub struct ModelQuota {
    pub model_id: String,
    pub used_percent: f64,
    pub reset_time: Option<String>,
}

/// The plan tier and per-model quota evidence from `GetUserStatus`.
#[derive(Debug, Default)]
pub struct UserStatusQuota {
    pub tier: Option<String>,
    pub models: Vec<ModelQuota>,
}

/// Protobuf JSON omits zero. A present reset field supplies that default when
/// the remaining fraction is missing or is not a JSON number.
fn used_percent_of(entry: &Value) -> Option<f64> {
    let remaining = match entry.get("remainingFraction").and_then(Value::as_f64) {
        Some(fraction) => fraction,
        None if entry.get("resetTime").is_some() => 0.0,
        None => return None,
    };
    Some((1.0 - remaining).clamp(0.0, 1.0) * 100.0)
}

fn reset_time(entry: &Value) -> Option<String> {
    entry
        .get("resetTime")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

/// Decode a `RetrieveUserQuotaSummary` response in native group and bucket order.
pub fn parse_summary(body: &str) -> Option<Vec<QuotaBucket>> {
    let doc: Value = serde_json::from_str(body).ok()?;
    let root = doc.get("response").unwrap_or(&doc);
    let groups = root.get("groups")?.as_array()?;
    Some(
        groups
            .iter()
            .filter_map(|group| group.get("buckets").and_then(Value::as_array))
            .flatten()
            .filter_map(|bucket| {
                let id = bucket.get("bucketId").and_then(Value::as_str)?.to_string();
                let window = bucket
                    .get("window")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
                    .or_else(|| id.rsplit_once('-').map(|(_, tail)| tail.to_string()))?;
                Some(QuotaBucket {
                    used_percent: used_percent_of(bucket)?,
                    reset_time: reset_time(bucket),
                    id,
                    window,
                })
            })
            .collect(),
    )
}

/// Decode quota evidence from a `GetUserStatus` response.
pub fn parse_user_status(body: &str) -> Option<UserStatusQuota> {
    let doc: Value = serde_json::from_str(body).ok()?;
    let root = doc.get("response").unwrap_or(&doc);
    let status = root.get("userStatus").unwrap_or(root);
    Some(UserStatusQuota {
        tier: parse_tier(status),
        models: parse_model_quotas(status),
    })
}

fn parse_tier(status: &Value) -> Option<String> {
    let info = status.pointer("/planStatus/planInfo")?;
    let text = |key: &str| {
        info.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    text("planName").map(str::to_ascii_lowercase).or_else(|| {
        text("teamsTier").map(|tier| {
            tier.strip_prefix("TEAMS_TIER_")
                .unwrap_or(tier)
                .to_ascii_lowercase()
        })
    })
}

fn parse_model_quotas(status: &Value) -> Vec<ModelQuota> {
    let Some(configs) = status
        .pointer("/cascadeModelConfigData/clientModelConfigs")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    configs
        .iter()
        .filter_map(|entry| {
            let info = entry.get("quotaInfo")?;
            Some(ModelQuota {
                model_id: entry.get("modelId").and_then(Value::as_str)?.to_string(),
                used_percent: used_percent_of(info)?,
                reset_time: reset_time(info),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_reset_text_and_uses_field_presence_for_missing_fractions() {
        let summary = r#"{"response":{"groups":[{"buckets":[
            {"bucketId":" gemini-5h ","window":"","remainingFraction":0.25,"resetTime":" time. "},
            {"bucketId":"gemini-5h","remainingFraction":"0.25"},
            {"bucketId":"gemini-weekly","remainingFraction":"NaN","resetTime":null},
            {"bucketId":"gemini-5h","remainingFraction":true,"resetTime":9}
        ]}]}}"#;
        let buckets = parse_summary(summary).unwrap();
        assert_eq!(buckets.len(), 3);
        assert_eq!(buckets[0].id, " gemini-5h ");
        assert_eq!(buckets[0].window, "");
        assert_eq!(buckets[0].used_percent, 75.0);
        assert_eq!(buckets[0].reset_time.as_deref(), Some(" time. "));
        assert_eq!(buckets[1].window, "weekly");
        assert_eq!(buckets[2].window, "5h");
        for bucket in &buckets[1..] {
            assert_eq!(bucket.used_percent, 100.0);
            assert_eq!(bucket.reset_time, None);
        }

        let status = r#"{"response":{"userStatus":{"cascadeModelConfigData":{"clientModelConfigs":[
            {"modelId":" padded ","quotaInfo":{"remainingFraction":null,"resetTime":""}},
            {"modelId":"ignored","quotaInfo":{"remainingFraction":"NaN"}}
        ]}}}}"#;
        let models = parse_user_status(status).unwrap().models;
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].model_id, " padded ");
        assert_eq!(models[0].used_percent, 100.0);
        assert_eq!(models[0].reset_time.as_deref(), Some(""));
    }
}
