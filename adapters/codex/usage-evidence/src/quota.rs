use base64::Engine as _;
use serde_json::Value;

use super::token_count_payload;

/// Decoded native window fields. The consumer decides defaults and expiration.
#[derive(Debug, PartialEq)]
pub struct QuotaWindowEvidence {
    pub used_percent: f64,
    pub window_minutes: Option<u64>,
    pub resets_at_ms: Option<u64>,
}

/// A rate-limits object and its unparsed rollout timestamp.
#[derive(Debug, PartialEq)]
pub struct QuotaRecord {
    pub timestamp: Option<Value>,
    pub tier: Option<String>,
    pub exhausted_reason: Option<String>,
    pub primary: Option<QuotaWindowEvidence>,
    pub secondary: Option<QuotaWindowEvidence>,
}

/// Read matching rate-limit events in rollout order from the supplied JSONL.
pub fn quota_records(raw: &str) -> impl Iterator<Item = QuotaRecord> + '_ {
    raw.lines().filter_map(|line| {
        let trimmed = line.trim();
        if !trimmed.contains("\"token_count\"") || !trimmed.contains("rate_limits") {
            return None;
        }
        let mut row = serde_json::from_str::<Value>(trimmed).ok()?;
        if row.get("type").and_then(Value::as_str) != Some("event_msg") {
            return None;
        }
        let limits = token_count_payload(&row)?.get("rate_limits")?.as_object()?;
        let nonempty = |key| {
            limits
                .get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        };
        let tier = nonempty("plan_type").map(normalize_codex_plan);
        let exhausted_reason = nonempty("rate_limit_reached_type").map(str::to_owned);
        let primary = limits.get("primary").and_then(window);
        let secondary = limits.get("secondary").and_then(window);
        Some(QuotaRecord {
            timestamp: row.get_mut("timestamp").map(Value::take),
            tier,
            exhausted_reason,
            primary,
            secondary,
        })
    })
}

fn window(value: &Value) -> Option<QuotaWindowEvidence> {
    let used = value.get("used_percent")?;
    let used_percent = used
        .as_f64()
        .or_else(|| used.as_i64().map(|n| n as f64))
        .or_else(|| used.as_u64().map(|n| n as f64))?;
    let window_minutes = value
        .get("window_minutes")
        .and_then(Value::as_u64)
        .filter(|minutes| *minutes > 0);
    let resets_at_ms = value.get("resets_at").and_then(|raw| {
        raw.as_i64()
            .or_else(|| raw.as_u64().map(|n| n as i64))
            .or_else(|| raw.as_f64().map(|n| n as i64))
            .filter(|secs| *secs > 0)
            .map(|secs| (secs as u64).saturating_mul(1000))
    });
    Some(QuotaWindowEvidence {
        used_percent,
        window_minutes,
        resets_at_ms,
    })
}

/// Extract the display plan from a Codex auth document's unverified token payload.
pub fn account_plan_from_auth(bytes: &[u8]) -> Option<String> {
    let auth: Value = serde_json::from_slice(bytes).ok()?;
    let token = auth.pointer("/tokens/id_token")?.as_str()?;
    let mut segments = token.split('.');
    let _header = segments.next()?;
    let payload = segments.next()?;
    let _signature = segments.next()?;
    if segments.next().is_some() || payload.is_empty() {
        return None;
    }
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(payload))
        .ok()?;
    let claims: Value = serde_json::from_slice(&payload).ok()?;
    let plan = claims
        .get("https://api.openai.com/auth")?
        .get("chatgpt_plan_type")?
        .as_str()?
        .trim();
    if plan.is_empty()
        || plan.len() > 64
        || !plan
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return None;
    }
    Some(normalize_codex_plan(plan))
}

/// Normalize Codex's legacy plan spelling for display.
pub fn normalize_codex_plan(plan: &str) -> String {
    let key = plan.trim().to_ascii_lowercase();
    if matches!(key.as_str(), "prolite" | "pro_lite" | "pro-lite") {
        "pro".to_owned()
    } else {
        plan.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn quota_records_require_literal_prefilters_and_exact_event_and_object_gates() {
        let raw = r#"
{ broken "token_count" rate_limits
{"type":"event_msg","payload":{"type":"token_\u0063ount","rate_limits":{"plan_type":"ignored"}}}
{"type":"event_msg","payload":{"type":"token_count","rate_\u006cimits":{"plan_type":"ignored"}}}
{"type":"other","payload":{"type":"token_count","rate_limits":{"plan_type":"ignored"}}}
{"type":"event_msg","token_count":true,"payload":{"type":"other","rate_limits":{"plan_type":"ignored"}}}
{"type":"event_msg","payload":{"type":"token_count","rate_limits":[]}}
{"type":"event_msg","payload":{"type":"token_count","rate_limits":null}}
      {"type":"event_msg","payload":{"type":"token_count","rate_limits":{}}}
{"type":"event_msg","decoy":"token_count","other":"rate_limits","timestamp":[4,"raw"],"payload":{"type":"token_\u0063ount","rate_\u006cimits":{"plan_type":" ","rate_limit_reached_type":"  "}}}
        "#;
        let mut records = quota_records(raw);
        assert_eq!(
            records.next(),
            Some(QuotaRecord {
                timestamp: None,
                tier: None,
                exhausted_reason: None,
                primary: None,
                secondary: None,
            }),
        );
        assert_eq!(
            records.next(),
            Some(QuotaRecord {
                timestamp: Some(json!([4, "raw"])),
                tier: Some(" ".to_owned()),
                exhausted_reason: Some("  ".to_owned()),
                primary: None,
                secondary: None,
            }),
        );
        assert!(records.next().is_none());
    }

    #[test]
    fn quota_windows_preserve_numeric_types_and_reset_cast_precedence() {
        let raw = r#"
{"type":"event_msg","timestamp":null,"payload":{"type":"token_count","rate_limits":{"plan_type":"","rate_limit_reached_type":false,"primary":{"used_percent":0,"window_minutes":0,"resets_at":9223372036854775808},"secondary":{"used_percent":-2.5,"window_minutes":7,"resets_at":12.9}}}}
{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"plan_type":" PRO-LITE ","rate_limit_reached_type":"","primary":{"used_percent":"5","window_minutes":3,"resets_at":99},"secondary":{"used_percent":4,"window_minutes":5.0,"resets_at":1e30}}}}
        "#;
        let mut records = quota_records(raw);
        let record = records.next().unwrap();
        assert_eq!(record.timestamp, Some(Value::Null));
        assert_eq!(record.tier, None);
        assert_eq!(record.exhausted_reason, None);
        assert_eq!(
            record.primary,
            Some(QuotaWindowEvidence {
                used_percent: 0.0,
                window_minutes: None,
                resets_at_ms: None,
            }),
        );
        assert_eq!(
            record.secondary,
            Some(QuotaWindowEvidence {
                used_percent: -2.5,
                window_minutes: Some(7),
                resets_at_ms: Some(12_000),
            }),
        );
        let record = records.next().unwrap();
        assert_eq!(record.tier.as_deref(), Some("pro"));
        assert_eq!(record.exhausted_reason, None);
        assert_eq!(record.primary, None);
        assert_eq!(
            record.secondary,
            Some(QuotaWindowEvidence {
                used_percent: 4.0,
                window_minutes: None,
                resets_at_ms: Some(u64::MAX),
            }),
        );
        assert!(records.next().is_none());
    }
}
