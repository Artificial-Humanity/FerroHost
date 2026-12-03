//! Native Antigravity language-server request syntax and loopback transport.

use std::borrow::Cow;

pub mod transport;

/// ConnectRPC service for Antigravity language-server procedures.
pub const LANGUAGE_SERVER_SERVICE: &str = "/exa.language_server_pb.LanguageServerService";

/// Read-only requests for model configuration or conversation evidence.
pub enum ModelObservationRequest<'a> {
    Config,
    Trajectory {
        conversation_id: &'a str,
    },
    TrajectorySteps {
        conversation_id: &'a str,
        step_offset: u64,
    },
}

impl ModelObservationRequest<'_> {
    /// Return the native procedure name and its serialized JSON request body.
    pub fn request(self) -> (&'static str, Cow<'static, str>) {
        match self {
            Self::Config => ("GetCascadeModelConfigData", Cow::Borrowed("{}")),
            Self::Trajectory { conversation_id } => (
                "GetCascadeTrajectory",
                serde_json::json!({ "cascadeId": conversation_id })
                    .to_string()
                    .into(),
            ),
            Self::TrajectorySteps {
                conversation_id,
                step_offset,
            } => (
                "GetCascadeTrajectorySteps",
                serde_json::json!({ "cascadeId": conversation_id, "stepOffset": step_offset })
                    .to_string()
                    .into(),
            ),
        }
    }
}
