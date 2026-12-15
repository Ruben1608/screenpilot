//! Projects: the apps ScreenPilot is allowed to test.

use std::fmt;
use std::str::FromStr;

use url::{Host, Url};
use uuid::Uuid;

/// Identifies a project.
///
/// A newtype around a UUID, so a project id can never be mixed up with another
/// kind of id. UUIDv7 values sort by creation time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectId(Uuid);

impl ProjectId {
    /// Creates a fresh, time-ordered id.
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }
}

impl Default for ProjectId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for ProjectId {
    type Err = uuid::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(s).map(Self)
    }
}

/// A stored project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub base_url: Url,
    /// When the project was created, in milliseconds since the Unix epoch.
    pub created_at_ms: i64,
}

/// A project that has passed validation and is ready to be stored.
///
/// The fields are private, so the only way to get a `NewProject` is
/// [`NewProject::parse`]. Code that receives one never has to check it again:
/// invalid input cannot be represented ("parse, don't validate").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProject {
    name: String,
    base_url: Url,
}

impl NewProject {
    /// Longest allowed project name, in characters.
    pub const MAX_NAME_CHARS: usize = 80;

    /// Validates user input and returns a project ready to store.
    pub fn parse(name: &str, base_url: &str) -> Result<Self, ValidationError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ValidationError::EmptyName);
        }
        if name.chars().count() > Self::MAX_NAME_CHARS {
            return Err(ValidationError::NameTooLong {
                max: Self::MAX_NAME_CHARS,
            });
        }

        let base_url = base_url.trim();
        // Without "://", the url crate reads "localhost:5173" as a URL whose
        // scheme is "localhost". Ask for the full form instead.
        if !base_url.contains("://") {
            return Err(ValidationError::InvalidUrl);
        }
        let url = Url::parse(base_url).map_err(|_| ValidationError::InvalidUrl)?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(ValidationError::UnsupportedScheme(url.scheme().to_owned()));
        }
        if !is_this_computer(&url) {
            return Err(ValidationError::NotLocal);
        }

        Ok(Self {
            name: name.to_owned(),
            base_url: url,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn base_url(&self) -> &Url {
        &self.base_url
    }
}

/// Milestone 1 tests only apps running on this computer. Other origins arrive
/// in Milestone 2, together with explicit authorization records.
fn is_this_computer(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Why a project could not be created. The messages are written for the UI.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    #[error("Give the project a name.")]
    EmptyName,
    #[error("Use at most {max} characters for the name.")]
    NameTooLong { max: usize },
    #[error("Enter a full URL, such as http://localhost:5173.")]
    InvalidUrl,
    #[error("Only http and https URLs can be tested, not {0}.")]
    UnsupportedScheme(String),
    #[error("For now, ScreenPilot only tests apps on this computer (localhost or 127.0.0.1).")]
    NotLocal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_local_app_and_trims_input() {
        let project = NewProject::parse("  Fixture LMS ", " http://localhost:5173 ").unwrap();
        assert_eq!(project.name(), "Fixture LMS");
        assert_eq!(project.base_url().as_str(), "http://localhost:5173/");
    }

    #[test]
    fn accepts_loopback_addresses() {
        assert!(NewProject::parse("a", "http://127.0.0.1:8080").is_ok());
        assert!(NewProject::parse("a", "https://[::1]:8443").is_ok());
    }

    #[test]
    fn rejects_a_missing_name() {
        assert_eq!(
            NewProject::parse("   ", "http://localhost"),
            Err(ValidationError::EmptyName)
        );
    }

    #[test]
    fn rejects_a_name_that_is_too_long() {
        let long = "x".repeat(NewProject::MAX_NAME_CHARS + 1);
        assert_eq!(
            NewProject::parse(&long, "http://localhost"),
            Err(ValidationError::NameTooLong {
                max: NewProject::MAX_NAME_CHARS
            })
        );
    }

    #[test]
    fn rejects_urls_without_a_scheme() {
        assert_eq!(
            NewProject::parse("a", "localhost:5173"),
            Err(ValidationError::InvalidUrl)
        );
    }

    #[test]
    fn rejects_other_schemes() {
        assert_eq!(
            NewProject::parse("a", "ftp://localhost"),
            Err(ValidationError::UnsupportedScheme("ftp".into()))
        );
    }

    #[test]
    fn rejects_apps_on_other_computers() {
        assert_eq!(
            NewProject::parse("a", "https://example.com"),
            Err(ValidationError::NotLocal)
        );
        assert_eq!(
            NewProject::parse("a", "http://localhost.example.com"),
            Err(ValidationError::NotLocal)
        );
    }

    #[test]
    fn project_ids_round_trip_and_sort_by_time() {
        let first = ProjectId::new();
        std::thread::sleep(std::time::Duration::from_millis(2));
        let second = ProjectId::new();
        assert!(first < second);
        assert_eq!(first.to_string().parse::<ProjectId>().unwrap(), first);
    }
}
