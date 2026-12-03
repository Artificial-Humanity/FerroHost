//! Lexical paths and record fields for Grok account quota evidence.

use std::path::{Path, PathBuf};

use serde_json::Value;

const BILLING_EVENT: &str = "billing: fetched credits config";

pub fn billing_log_path(home: &Path) -> PathBuf {
    home.join(".grok").join("logs").join("unified.jsonl")
}

/// A matched billing event. The caller owns number and timestamp normalization.
pub struct BillingRecord(Value);

impl BillingRecord {
    pub fn observed_at(&self) -> Option<&Value> {
        self.0.get("time").or_else(|| self.0.get("timestamp"))
    }

    pub fn tier(&self) -> Option<&str> {
        self.0
            .pointer("/ctx/subscriptionTier")
            .and_then(Value::as_str)
            .filter(|tier| !tier.is_empty())
    }

    pub fn credit_usage_percent(&self) -> Option<&Value> {
        self.0.pointer("/ctx/config/creditUsagePercent")
    }

    pub fn reset_at(&self) -> Option<&str> {
        self.0
            .pointer("/ctx/config/currentPeriod/end")
            .and_then(Value::as_str)
            .or_else(|| {
                self.0
                    .pointer("/ctx/config/billingPeriodEnd")
                    .and_then(Value::as_str)
            })
    }
}

/// Read matching events in log order from the caller-supplied text.
pub fn billing_records(raw: &str) -> impl Iterator<Item = BillingRecord> + '_ {
    raw.lines().filter_map(|line| {
        let trimmed = line.trim();
        if !trimmed.contains(BILLING_EVENT) {
            return None;
        }
        let event = serde_json::from_str::<Value>(trimmed).ok()?;
        if event.get("msg").and_then(Value::as_str) != Some(BILLING_EVENT) {
            return None;
        }
        event.get("ctx")?;
        Some(BillingRecord(event))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn billing_log_path_preserves_the_supplied_home() {
        let home = Path::new("root").join("..").join("fixture");
        let expected = ["root", "..", "fixture", ".grok", "logs", "unified.jsonl"]
            .join(std::path::MAIN_SEPARATOR_STR);
        assert_eq!(
            billing_log_path(&home).as_os_str(),
            Path::new(&expected).as_os_str()
        );
    }

    #[test]
    fn billing_records_require_the_literal_prefilter_exact_message_and_context() {
        let raw = r#"
{ invalid billing: fetched credits config
{"msg":"other billing: fetched credits config","ctx":{"subscriptionTier":"ignored"}}
{"msg":"billing:\u0020fetched credits config","ctx":{"subscriptionTier":"ignored"}}
{"msg":"billing: fetched credits config"}
  {"msg":"billing: fetched credits config","ctx":{"subscriptionTier":"   "}}
{"msg":"billing: fetched credits config","ctx":{"subscriptionTier":""}}
{"msg":"billing: fetched credits config","ctx":null}
"#;
        let records: Vec<_> = billing_records(raw).collect();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].tier(), Some("   "));
        assert_eq!(records[1].tier(), None);
        assert_eq!(records[2].tier(), None);
    }

    #[test]
    fn billing_fields_keep_raw_presence_and_alias_precedence() {
        let raw = r#"
{"msg":"billing: fetched credits config","time":null,"timestamp":99,"ctx":{"config":{"currentPeriod":{"end":15},"billingPeriodEnd":"fallback","creditUsagePercent":"65"}}}
{"msg":"billing: fetched credits config","timestamp":99,"ctx":{"config":{"currentPeriod":{"end":"invalid"},"billingPeriodEnd":"fallback","creditUsagePercent":0}}}
"#;
        let mut records = billing_records(raw);
        let first = records.next().unwrap();
        assert_eq!(first.observed_at(), Some(&Value::Null));
        assert_eq!(first.reset_at(), Some("fallback"));
        assert_eq!(first.credit_usage_percent(), Some(&json!("65")));
        let second = records.next().unwrap();
        assert_eq!(second.observed_at(), Some(&json!(99)));
        assert_eq!(second.reset_at(), Some("invalid"));
        assert_eq!(second.credit_usage_percent(), Some(&json!(0)));
        assert!(records.next().is_none());
    }
}
