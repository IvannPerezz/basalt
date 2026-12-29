//! `rules` blocks: which libraries and arguments apply to this system.

use std::cmp::Ordering;

use regex::Regex;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
    Macos,
}

impl Os {
    /// Name used by Mojang.
    #[must_use]
    pub fn mojang(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Macos => "osx",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X64,
    Arm64,
}

impl Arch {
    fn mojang(self) -> &'static str {
        match self {
            Self::X64 => "x86_64",
            Self::Arm64 => "arm64",
        }
    }
}

/// System the game will run on.
#[derive(Debug, Clone)]
pub struct Platform {
    pub os: Os,
    pub arch: Arch,
    /// For example `10.0.26200`.
    pub os_version: String,
}

impl Platform {
    #[must_use]
    pub fn current() -> Self {
        let os = if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        };
        let os_version = match os {
            // Windows 11 still identifies itself as 10.0; only the build number tells them apart.
            Os::Windows => sysinfo::System::kernel_version().map(|build| format!("10.0.{build}")),
            Os::Macos | Os::Linux => sysinfo::System::os_version(),
        };
        Self {
            os,
            arch: if cfg!(target_arch = "aarch64") {
                Arch::Arm64
            } else {
                Arch::X64
            },
            os_version: os_version.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Features {
    pub custom_resolution: bool,
    pub quick_play_singleplayer: bool,
    pub quick_play_multiplayer: bool,
}

impl Features {
    /// Unknown features are off, so new optional arguments are left out.
    fn get(self, name: &str) -> bool {
        match name {
            "has_custom_resolution" => self.custom_resolution,
            "is_quick_play_singleplayer" => self.quick_play_singleplayer,
            "is_quick_play_multiplayer" => self.quick_play_multiplayer,
            "has_quick_plays_support" => {
                self.quick_play_singleplayer || self.quick_play_multiplayer
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    action: Action,
    #[serde(default)]
    os: Option<OsRule>,
    #[serde(default)]
    features: Option<std::collections::HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OsRule {
    name: Option<String>,
    arch: Option<String>,
    /// Regular expression.
    version: Option<String>,
    version_range: Option<VersionRange>,
}

/// `min` is inclusive and `max` exclusive: Mojang uses the same number in both to split a range.
#[derive(Debug, Clone, Deserialize)]
struct VersionRange {
    min: Option<String>,
    max: Option<String>,
}

/// The last matching rule wins. Without rules everything is allowed.
#[must_use]
pub fn allowed(rules: &[Rule], platform: &Platform, features: Features) -> bool {
    rules.is_empty()
        || rules
            .iter()
            .rev()
            .find(|rule| rule.matches(platform, features))
            .is_some_and(|rule| rule.action == Action::Allow)
}

impl Rule {
    fn matches(&self, platform: &Platform, features: Features) -> bool {
        self.os.as_ref().is_none_or(|os| os.matches(platform))
            && self.features.as_ref().is_none_or(|wanted| {
                wanted
                    .iter()
                    .all(|(name, value)| features.get(name) == *value)
            })
    }
}

impl OsRule {
    fn matches(&self, platform: &Platform) -> bool {
        self.name
            .as_deref()
            .is_none_or(|n| n == platform.os.mojang())
            && self
                .arch
                .as_deref()
                .is_none_or(|a| a == platform.arch.mojang())
            && self.version.as_deref().is_none_or(|pattern| {
                Regex::new(pattern).is_ok_and(|r| r.is_match(&platform.os_version))
            })
            && self
                .version_range
                .as_ref()
                .is_none_or(|range| range.contains(&platform.os_version))
    }
}

impl VersionRange {
    fn contains(&self, version: &str) -> bool {
        self.min
            .as_deref()
            .is_none_or(|min| compare(version, min) != Ordering::Less)
            && self
                .max
                .as_deref()
                .is_none_or(|max| compare(version, max) == Ordering::Less)
    }
}

/// Compares operating system versions number by number. Not meant for game versions.
fn compare(a: &str, b: &str) -> Ordering {
    let parts = |v: &str| -> Vec<u64> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    let (mut a, mut b) = (parts(a), parts(b));
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a.cmp(&b)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn platform(os: Os, arch: Arch, version: &str) -> Platform {
        Platform {
            os,
            arch,
            os_version: version.into(),
        }
    }

    fn check(json: &str, platform: &Platform) -> bool {
        let rules: Vec<Rule> = serde_json::from_str(json).unwrap();
        allowed(&rules, platform, Features::default())
    }

    #[test]
    fn last_matching_rule_wins() {
        let rules = r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#;
        assert!(check(rules, &platform(Os::Windows, Arch::X64, "10.0.1")));
        assert!(!check(rules, &platform(Os::Macos, Arch::X64, "15.0")));
        assert!(check("[]", &platform(Os::Linux, Arch::X64, "")));
        // Rules that never match mean "not allowed".
        let only_mac = r#"[{"action":"allow","os":{"name":"osx"}}]"#;
        assert!(!check(only_mac, &platform(Os::Linux, Arch::X64, "")));
    }

    #[test]
    fn version_ranges_do_not_overlap() {
        let min =
            r#"[{"action":"allow","os":{"name":"windows","versionRange":{"min":"10.0.17134"}}}]"#;
        let max =
            r#"[{"action":"allow","os":{"name":"windows","versionRange":{"max":"10.0.17134"}}}]"#;
        for (version, modern) in [
            ("10.0.26200", true),
            ("10.0.17134", true),
            ("10.0.9200", false),
        ] {
            let p = platform(Os::Windows, Arch::X64, version);
            assert_eq!(
                (check(min, &p), check(max, &p)),
                (modern, !modern),
                "{version}"
            );
        }
    }

    #[test]
    fn version_patterns_are_regular_expressions() {
        let rule = r#"[{"action":"allow","os":{"name":"windows","version":"^10\\."}}]"#;
        assert!(check(rule, &platform(Os::Windows, Arch::X64, "10.0.26200")));
        assert!(!check(rule, &platform(Os::Windows, Arch::X64, "6.1.7601")));
    }

    #[test]
    fn features_are_opt_in() {
        let rules: Vec<Rule> = serde_json::from_str(
            r#"[{"action":"allow","features":{"has_custom_resolution":true}}]"#,
        )
        .unwrap();
        let p = platform(Os::Linux, Arch::X64, "");
        assert!(!allowed(&rules, &p, Features::default()));
        let on = Features {
            custom_resolution: true,
            ..Features::default()
        };
        assert!(allowed(&rules, &p, on));
    }
}
