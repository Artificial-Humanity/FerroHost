/// A native Codex approval policy chosen by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalPolicy {
    Untrusted,
    OnRequest,
    Never,
}

impl ApprovalPolicy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Untrusted => "untrusted",
            Self::OnRequest => "on-request",
            Self::Never => "never",
        }
    }

    const fn args(self) -> [&'static str; 2] {
        ["-a", self.as_str()]
    }

    /// Render the native approval arguments as a single receipt entry.
    pub fn receipt(self) -> String {
        self.args().join(" ")
    }
}

/// A native Codex sandbox selected by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxMode {
    ReadOnly,
    WorkspaceWrite,
    DangerFullAccess,
}

impl SandboxMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnly => "read-only",
            Self::WorkspaceWrite => "workspace-write",
            Self::DangerFullAccess => "danger-full-access",
        }
    }

    /// Render the selected native setting for a rule receipt.
    pub fn receipt(self) -> String {
        format!("sandbox_mode={}", self.as_str())
    }
}

/// The caller's admitted reviewer choice, before Codex's native eligibility checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalReviewer {
    Inherit,
    Human,
    Vendor,
}

/// Native argument groups in launch order, kept separate for the caller's receipts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchAxes {
    ApproveForMe([&'static str; 1]),
    Explicit {
        approval: [&'static str; 2],
        sandbox: [&'static str; 2],
        reviewer: Option<[&'static str; 2]>,
    },
}

impl LaunchAxes {
    /// Render the final native axes. The combined flag implies both on-request approval and
    /// workspace-write. Preserve explicit axes when the caller has tightened either one.
    pub fn render(
        approval: ApprovalPolicy,
        sandbox: SandboxMode,
        reviewer: ApprovalReviewer,
    ) -> Self {
        if reviewer == ApprovalReviewer::Vendor
            && approval == ApprovalPolicy::OnRequest
            && sandbox == SandboxMode::WorkspaceWrite
        {
            return Self::ApproveForMe(["--approve-for-me"]);
        }

        Self::Explicit {
            approval: approval.args(),
            sandbox: ["-s", sandbox.as_str()],
            reviewer: (reviewer == ApprovalReviewer::Human
                && approval == ApprovalPolicy::OnRequest)
                .then_some(["-c", r#"approvals_reviewer="user""#]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_vendor_review_requires_both_eligible_axes() {
        assert_eq!(
            LaunchAxes::render(
                ApprovalPolicy::OnRequest,
                SandboxMode::WorkspaceWrite,
                ApprovalReviewer::Vendor,
            ),
            LaunchAxes::ApproveForMe(["--approve-for-me"]),
        );

        for (approval, sandbox, expected_sandbox) in [
            (
                ApprovalPolicy::Untrusted,
                SandboxMode::WorkspaceWrite,
                "workspace-write",
            ),
            (
                ApprovalPolicy::Never,
                SandboxMode::WorkspaceWrite,
                "workspace-write",
            ),
            (
                ApprovalPolicy::OnRequest,
                SandboxMode::ReadOnly,
                "read-only",
            ),
            (
                ApprovalPolicy::OnRequest,
                SandboxMode::DangerFullAccess,
                "danger-full-access",
            ),
        ] {
            assert_eq!(
                LaunchAxes::render(approval, sandbox, ApprovalReviewer::Vendor),
                LaunchAxes::Explicit {
                    approval: ["-a", approval.as_str()],
                    sandbox: ["-s", expected_sandbox],
                    reviewer: None,
                },
            );
        }
        assert_eq!(ApprovalPolicy::Untrusted.receipt(), "-a untrusted");
        assert_eq!(SandboxMode::ReadOnly.receipt(), "sandbox_mode=read-only");
    }

    #[test]
    fn native_human_reviewer_only_overrides_on_request_approval() {
        let explicit = |approval, reviewer| {
            LaunchAxes::render(approval, SandboxMode::WorkspaceWrite, reviewer)
        };
        assert_eq!(
            explicit(ApprovalPolicy::OnRequest, ApprovalReviewer::Human),
            LaunchAxes::Explicit {
                approval: ["-a", "on-request"],
                sandbox: ["-s", "workspace-write"],
                reviewer: Some(["-c", r#"approvals_reviewer="user""#]),
            },
        );
        assert_eq!(
            explicit(ApprovalPolicy::OnRequest, ApprovalReviewer::Inherit),
            LaunchAxes::Explicit {
                approval: ["-a", "on-request"],
                sandbox: ["-s", "workspace-write"],
                reviewer: None,
            },
        );
        assert_eq!(
            explicit(ApprovalPolicy::Untrusted, ApprovalReviewer::Human),
            LaunchAxes::Explicit {
                approval: ["-a", "untrusted"],
                sandbox: ["-s", "workspace-write"],
                reviewer: None,
            },
        );
    }
}
