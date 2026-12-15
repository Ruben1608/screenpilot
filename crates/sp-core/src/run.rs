//! Runs: what happened in the browser, and the fixed rules that judge it.
//!
//! The worker reports events, which are plain facts. [`observe`] turns them into
//! observations. It is a pure function, so the same events always give the same
//! result, and no AI is involved.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Allowlist, redact_url};

/// Identifies a run. UUIDv7 values sort by creation time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunId(Uuid);

impl RunId {
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }
}

impl Default for RunId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for RunId {
    type Err = uuid::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(s).map(Self)
    }
}

/// One fact from the browser. `index` counts steps from 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RunEvent {
    StepStarted {
        index: u32,
    },
    StepPassed {
        index: u32,
    },
    StepFailed {
        index: u32,
        message: String,
    },
    /// The page asked for this URL. It may still be blocked.
    Request {
        url: String,
    },
    /// The worker stopped a request before it left the browser.
    RequestBlocked {
        url: String,
    },
    /// A server answered.
    Response {
        url: String,
        status: u16,
    },
}

impl RunEvent {
    /// The event as it may be stored: without secrets from URLs.
    pub fn redacted(self) -> Self {
        match self {
            Self::Request { url } => Self::Request {
                url: redact_url(&url),
            },
            Self::RequestBlocked { url } => Self::RequestBlocked {
                url: redact_url(&url),
            },
            Self::Response { url, status } => Self::Response {
                url: redact_url(&url),
                status,
            },
            other => other,
        }
    }
}

/// How a run stands. See the Stage 4 design for the full meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    Running,
    Passed,
    Failed,
    /// ScreenPilot could not finish or trust the run.
    Error,
    Cancelled,
    /// The app closed during the run.
    Interrupted,
}

impl RunStatus {
    pub const ALL: [Self; 6] = [
        Self::Running,
        Self::Passed,
        Self::Failed,
        Self::Error,
        Self::Cancelled,
        Self::Interrupted,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Error => "error",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }
}

/// A stored value that no version of this app writes.
#[derive(Debug, thiserror::Error)]
#[error("unknown value: {0}")]
pub struct UnknownValue(String);

impl FromStr for RunStatus {
    type Err = UnknownValue;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == s)
            .ok_or_else(|| UnknownValue(s.to_owned()))
    }
}

/// The fixed rules. The rest arrive in the next pull request of Stage 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    AssertionFailed,
    PolicyBlock,
}

impl Rule {
    pub const ALL: [Self; 2] = [Self::AssertionFailed, Self::PolicyBlock];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AssertionFailed => "assertion_failed",
            Self::PolicyBlock => "policy_block",
        }
    }

    /// Whether a match makes the run fail, or is only shown.
    pub fn fails_run(self) -> bool {
        match self {
            Self::AssertionFailed => true,
            Self::PolicyBlock => false,
        }
    }
}

impl FromStr for Rule {
    type Err = UnknownValue;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|rule| rule.as_str() == s)
            .ok_or_else(|| UnknownValue(s.to_owned()))
    }
}

/// Something a rule matched. Not yet a finding: findings need stored evidence,
/// which arrives in Stage 5.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub rule: Rule,
    pub message: String,
    /// The step that was running, counted from 0.
    pub step: Option<u32>,
}

/// Applies the rules. One cause gives one observation.
pub fn observe(events: &[RunEvent]) -> Vec<Observation> {
    let mut observations = Vec::new();
    let mut blocked = BTreeSet::new();
    let mut step = None;
    for event in events {
        match event {
            RunEvent::StepStarted { index } => step = Some(*index),
            RunEvent::StepFailed { index, message } => observations.push(Observation {
                rule: Rule::AssertionFailed,
                message: message.clone(),
                step: Some(*index),
            }),
            RunEvent::RequestBlocked { url } if blocked.insert(url) => {
                observations.push(Observation {
                    rule: Rule::PolicyBlock,
                    message: format!("Blocked a request outside the project: {url}"),
                    step,
                });
            }
            _ => {}
        }
    }
    observations
}

/// The last allowlist check: did anything leave the project's address? It
/// returns the first URL that was requested and never blocked.
pub fn find_escape<'a>(events: &'a [RunEvent], allowlist: &Allowlist) -> Option<&'a str> {
    let mut blocked: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            RunEvent::RequestBlocked { url } => Some(url.as_str()),
            _ => None,
        })
        .collect();
    events.iter().find_map(|event| match event {
        RunEvent::Response { url, .. } if !allowlist.allows(url) => Some(url.as_str()),
        RunEvent::Request { url } if !allowlist.allows(url) => {
            match blocked.iter().position(|candidate| candidate == url) {
                // Each block accounts for one request.
                Some(position) => {
                    blocked.swap_remove(position);
                    None
                }
                None => Some(url.as_str()),
            }
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    const OUTSIDE: &str = "http://localhost:5174/widget.js";

    fn request(url: &str) -> RunEvent {
        RunEvent::Request { url: url.into() }
    }

    fn blocked(url: &str) -> RunEvent {
        RunEvent::RequestBlocked { url: url.into() }
    }

    fn allowlist() -> Allowlist {
        Allowlist::for_base_url(&Url::parse("http://localhost:5173").unwrap())
    }

    #[test]
    fn a_failed_step_is_an_assertion_failure() {
        let events = [
            RunEvent::StepStarted { index: 0 },
            RunEvent::StepPassed { index: 0 },
            RunEvent::StepStarted { index: 1 },
            RunEvent::StepFailed {
                index: 1,
                message: "Expected 3, found 2".into(),
            },
        ];
        assert_eq!(
            observe(&events),
            [Observation {
                rule: Rule::AssertionFailed,
                message: "Expected 3, found 2".into(),
                step: Some(1)
            }]
        );
    }

    #[test]
    fn a_blocked_address_is_reported_once() {
        let events = [
            RunEvent::StepStarted { index: 0 },
            blocked(OUTSIDE),
            blocked(OUTSIDE),
        ];
        let observations = observe(&events);
        assert_eq!(observations.len(), 1);
        assert_eq!(observations[0].rule, Rule::PolicyBlock);
        assert!(!observations[0].rule.fails_run());
    }

    #[test]
    fn a_healthy_run_has_no_observations() {
        let events = [
            RunEvent::StepStarted { index: 0 },
            request("http://localhost:5173/"),
            RunEvent::Response {
                url: "http://localhost:5173/".into(),
                status: 200,
            },
            RunEvent::StepPassed { index: 0 },
        ];
        assert!(observe(&events).is_empty());
        assert_eq!(find_escape(&events, &allowlist()), None);
    }

    #[test]
    fn the_audit_finds_requests_that_were_not_blocked() {
        let list = allowlist();
        assert_eq!(
            find_escape(&[request(OUTSIDE), blocked(OUTSIDE)], &list),
            None
        );
        assert_eq!(find_escape(&[request(OUTSIDE)], &list), Some(OUTSIDE));
        // Two requests, one block: the other one got out.
        assert_eq!(
            find_escape(
                &[request(OUTSIDE), request(OUTSIDE), blocked(OUTSIDE)],
                &list
            ),
            Some(OUTSIDE)
        );
        let answered = RunEvent::Response {
            url: OUTSIDE.into(),
            status: 200,
        };
        assert_eq!(
            find_escape(&[request(OUTSIDE), blocked(OUTSIDE), answered], &list),
            Some(OUTSIDE)
        );
    }

    #[test]
    fn stored_names_round_trip() {
        for status in RunStatus::ALL {
            assert_eq!(status.as_str().parse::<RunStatus>().unwrap(), status);
        }
        for rule in Rule::ALL {
            assert_eq!(rule.as_str().parse::<Rule>().unwrap(), rule);
        }
        assert!("great".parse::<RunStatus>().is_err());
    }
}
