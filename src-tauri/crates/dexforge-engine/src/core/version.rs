use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim().trim_start_matches(['v', 'V']);
        let numeric: String = trimmed
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let mut parts = numeric.split('.').filter(|part| !part.is_empty());
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let patch = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        Some(Self::new(major, minor, patch))
    }

    pub fn normalize_java(self) -> Self {
        if self.major == 1 && self.minor > 1 {
            Self::new(self.minor, self.patch, 0)
        } else {
            self
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_shapes() {
        assert_eq!(Version::parse("1.5.7"), Some(Version::new(1, 5, 7)));
        assert_eq!(Version::parse("v3.0.3"), Some(Version::new(3, 0, 3)));
        assert_eq!(Version::parse("36.0.0-rc1"), Some(Version::new(36, 0, 0)));
        assert_eq!(Version::parse("17"), Some(Version::new(17, 0, 0)));
        assert_eq!(Version::parse("0.9"), Some(Version::new(0, 9, 0)));
        assert_eq!(Version::parse("abc"), None);
    }

    #[test]
    fn normalizes_legacy_java_versions() {
        let legacy = Version::parse("1.8.0_392").unwrap().normalize_java();
        assert_eq!(legacy.major, 8);
        let modern = Version::parse("17.0.12").unwrap().normalize_java();
        assert_eq!(modern, Version::new(17, 0, 12));
    }

    #[test]
    fn orders_numerically() {
        assert!(Version::new(1, 10, 0) > Version::new(1, 9, 9));
        assert!(Version::new(36, 0, 0) > Version::new(34, 0, 0));
    }
}
