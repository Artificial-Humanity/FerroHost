use std::fmt;

use serde::{Deserialize, Serialize};

/// Adapter-owned route data. Debug output redacts binding details and credentials.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteEnvelope<P> {
    /// Canonical identifier of the adapter that owns the payload.
    pub vendor: String,
    /// Native session identifier, when it has been assigned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_id: Option<String>,
    /// Data understood by the owning adapter.
    pub payload: P,
}

impl<P> fmt::Debug for RouteEnvelope<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RouteEnvelope(<redacted>)")
    }
}
