//! What a filing command would transmit, for display in development builds. Sends nothing.
//!
//! Shares the rules and the encoder of [`prepare_wire_request`](super::prepare_wire_request), so the
//! two cannot disagree about a body. Only the outcome of a refusal differs: here it is reported next
//! to the encoded request instead of replacing it.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{FilingCommand, HttpMethod, WireRequest, admit_command, encode_wire_request};
use crate::error::{FplError, ValidationIssue};
use crate::identity::AuthSessionGate;
use crate::plan::{AtsFlightPlanMessage, IcaoFlightPlan};
use crate::policy::FilingPolicy;

/// Everything a filing command would put on the wire, and whether it could be sent now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransmissionPreview {
    /// True when nothing in [`Self::blocks`] stops the command from being sent.
    pub would_transmit: bool,
    /// Every reason the command would be refused right now.
    pub blocks: Vec<TransmissionBlock>,
    /// The relay request, or `None` when it cannot be addressed (an unfiled plan has no
    /// provider identifier to amend, cancel, or fetch).
    pub request: Option<PreviewRequest>,
    /// ICAO message text of the plan being filed or amended; `None` for the other commands.
    pub ats_message: Option<AtsFlightPlanMessage>,
}

/// HTTP request as the relay client would send it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRequest {
    /// HTTP method.
    pub method: HttpMethod,
    /// Path relative to the relay base URL.
    pub path: String,
    /// Header names the relay client sets. Values never enter a preview.
    pub headers: Vec<PreviewHeader>,
    /// Pretty-printed JSON body; `None` for `GET`.
    pub body_json: Option<String>,
}

/// One request header, by name only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewHeader {
    /// Header name.
    pub name: String,
    /// True when the value identifies or authenticates the pilot and must be shown as redacted.
    pub is_credential: bool,
}

/// Which gate refuses a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransmissionBlockKind {
    /// Signed out, or the session has expired.
    Authentication,
    /// The plan has blocking validation errors.
    Validation,
    /// The filing lifecycle does not allow the command in the plan's current state.
    Lifecycle,
}

/// One reason a command would be refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransmissionBlock {
    /// The gate that refuses it.
    pub kind: TransmissionBlockKind,
    /// Plain-language reason, as the real request would report it.
    pub message: String,
    /// Field diagnostics behind a [`TransmissionBlockKind::Validation`] refusal.
    pub issues: Vec<ValidationIssue>,
}

impl From<FplError> for TransmissionBlock {
    fn from(error: FplError) -> Self {
        let message = error.to_string();
        let (kind, issues) = match error {
            FplError::Auth(_) => (TransmissionBlockKind::Authentication, Vec::new()),
            FplError::Validation { issues, .. } => (TransmissionBlockKind::Validation, issues),
            _ => (TransmissionBlockKind::Lifecycle, Vec::new()),
        };
        Self {
            kind,
            message,
            issues,
        }
    }
}

/// Builds the preview of `cmd` for the session in `auth_gate`, signed in or not.
#[must_use]
pub fn preview_transmission(
    cmd: &FilingCommand,
    auth_gate: &AuthSessionGate,
    policy: &dyn FilingPolicy,
    now_unix: i64,
) -> TransmissionPreview {
    let mut blocks: Vec<TransmissionBlock> = auth_gate
        .require_authenticated(now_unix)
        .err()
        .map(|refusal| FplError::Auth(refusal).into())
        .into_iter()
        .collect();
    let plan = match admit_command(cmd, policy, now_unix) {
        Ok(admitted) => admitted,
        Err(refusal) => {
            blocks.push(refusal.into());
            plan_as_entered(cmd).clone()
        }
    };
    TransmissionPreview {
        would_transmit: blocks.is_empty(),
        blocks,
        // The only encoding failure is a missing provider identifier, which `admit_command`
        // checks as well, so the reason is already among the blocks.
        request: encode_wire_request(cmd, &plan, now_unix)
            .ok()
            .map(PreviewRequest::from),
        ats_message: matches!(
            cmd,
            FilingCommand::File { .. } | FilingCommand::Amend { .. }
        )
        .then(|| plan.to_ats_message(now_unix)),
    }
}

fn plan_as_entered(cmd: &FilingCommand) -> &IcaoFlightPlan {
    match cmd {
        FilingCommand::Amend { proposed_plan, .. } => proposed_plan,
        FilingCommand::File { record }
        | FilingCommand::Activate { record, .. }
        | FilingCommand::Cancel { record }
        | FilingCommand::Close { record, .. }
        | FilingCommand::Fetch { record } => &record.plan,
    }
}

impl From<WireRequest> for PreviewRequest {
    fn from(request: WireRequest) -> Self {
        let header = |name: &str, is_credential| PreviewHeader {
            name: name.to_owned(),
            is_credential,
        };
        let mut headers = Vec::new();
        if request.method == HttpMethod::Post {
            headers.push(header("Content-Type", false));
        }
        headers.push(header("X-Leidos-Web-User", true));
        headers.push(header("Authorization", true));
        Self {
            method: request.method,
            path: request.path,
            headers,
            body_json: request.body.map(|body| format!("{body:#}")),
        }
    }
}
