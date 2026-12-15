//! Scenarios: what a run does, as data. A scenario never contains code.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::Allowlist;

/// A list of steps to run in the browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scenario {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub steps: Vec<Step>,
}

/// One step. An unknown action or field is an error, never ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Step {
    /// Opens a page of the app under test.
    Goto { path: String },
    /// Clicks one element.
    Click { target: Target },
    /// Types into one field. Never put a secret here.
    Fill { target: Target, value: String },
    /// Passes when the element's text equals `text`.
    ExpectText { target: Target, text: String },
}

/// Finds an element the way assistive technology does: by role and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Target {
    /// For messages, such as `button "Submit"`.
    fn describe(&self) -> String {
        match &self.name {
            Some(name) => format!("{} \"{name}\"", self.role),
            None => self.role.clone(),
        }
    }
}

impl Step {
    /// A short sentence for the UI.
    pub fn describe(&self) -> String {
        match self {
            Step::Goto { path } => format!("Open {path}"),
            Step::Click { target } => format!("Click {}", target.describe()),
            Step::Fill { target, .. } => format!("Fill in {}", target.describe()),
            Step::ExpectText { target, text } => {
                format!("Expect {} to say \"{text}\"", target.describe())
            }
        }
    }
}

/// Why a scenario cannot run.
#[derive(Debug, thiserror::Error)]
pub enum ScenarioError {
    #[error("The scenario is not valid: {0}")]
    Invalid(#[from] serde_json::Error),
    #[error("The scenario uses format version {0}, but this app reads version 1.")]
    UnsupportedVersion(u32),
    #[error("The scenario has no steps.")]
    Empty,
    #[error("Step {step} leaves the project's address: {path}")]
    OutsideProject { step: usize, path: String },
}

impl Scenario {
    pub const SCHEMA_VERSION: u32 = 1;

    pub fn parse(json: &str) -> Result<Self, ScenarioError> {
        let scenario: Self = serde_json::from_str(json)?;
        if scenario.schema_version != Self::SCHEMA_VERSION {
            return Err(ScenarioError::UnsupportedVersion(scenario.schema_version));
        }
        if scenario.steps.is_empty() {
            return Err(ScenarioError::Empty);
        }
        Ok(scenario)
    }

    /// The first allowlist check, before any browser starts: every page the
    /// scenario opens must belong to the project.
    pub fn check_addresses(&self, base_url: &Url) -> Result<(), ScenarioError> {
        let allowlist = Allowlist::for_base_url(base_url);
        for (index, step) in self.steps.iter().enumerate() {
            let Step::Goto { path } = step else { continue };
            let inside = path.starts_with('/')
                && base_url
                    .join(path)
                    .is_ok_and(|url| allowlist.allows(url.as_str()));
            if !inside {
                return Err(ScenarioError::OutsideProject {
                    step: index + 1,
                    path: path.clone(),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_steps(steps: &str) -> String {
        format!(r#"{{"schemaVersion":1,"id":"a","name":"A","steps":{steps}}}"#)
    }

    #[test]
    fn reads_every_action() {
        let scenario = Scenario::parse(&with_steps(
            r#"[{"action":"goto","path":"/quiz"},
                {"action":"click","target":{"role":"button","name":"Submit"}},
                {"action":"fill","target":{"role":"textbox","name":"Note"},"value":"hi"},
                {"action":"expectText","target":{"role":"status"},"text":"3 / 3"}]"#,
        ))
        .unwrap();
        let described: Vec<String> = scenario.steps.iter().map(Step::describe).collect();
        assert_eq!(
            described,
            [
                "Open /quiz",
                "Click button \"Submit\"",
                "Fill in textbox \"Note\"",
                "Expect status to say \"3 / 3\""
            ]
        );
    }

    #[test]
    fn refuses_anything_it_does_not_know() {
        for steps in [
            r#"[{"action":"evaluate","code":"alert(1)"}]"#,
            r#"[{"action":"goto","path":"/","script":"x"}]"#,
            r#"[{"action":"click","target":{"role":"button","css":"b"}}]"#,
        ] {
            assert!(
                matches!(
                    Scenario::parse(&with_steps(steps)),
                    Err(ScenarioError::Invalid(_))
                ),
                "{steps}"
            );
        }
        assert!(matches!(
            Scenario::parse(&with_steps("[]")),
            Err(ScenarioError::Empty)
        ));
        let newer = with_steps(r#"[{"action":"goto","path":"/"}]"#)
            .replace("\"schemaVersion\":1", "\"schemaVersion\":2");
        assert!(matches!(
            Scenario::parse(&newer),
            Err(ScenarioError::UnsupportedVersion(2))
        ));
    }

    #[test]
    fn pages_must_stay_inside_the_project() {
        let base = Url::parse("http://localhost:5173/").unwrap();
        let check = |path: &str| {
            let steps = serde_json::json!([{ "action": "goto", "path": path }]).to_string();
            Scenario::parse(&with_steps(&steps))
                .unwrap()
                .check_addresses(&base)
        };
        assert!(check("/quiz?page=2").is_ok());
        for outside in [
            "//example.com/",
            "/\\example.com/",
            "http://example.com/",
            "http://localhost:5173/",
            "quiz",
            "javascript:alert(1)",
        ] {
            assert!(check(outside).is_err(), "{outside}");
        }
    }
}
