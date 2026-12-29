//! Why the game closed on its own, in terms the player can act on.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

/// What to tell the player. Every case has a different solution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CrashCause {
    /// Java does not know an argument.
    BadArgument {
        argument: Option<String>,
    },
    /// `needed` is the major version, if known.
    WrongJava {
        needed: Option<u32>,
    },
    /// The game needed more memory than it was allowed to use.
    OutOfMemory,
    /// The computer could not give the game the memory it asked for.
    NotEnoughMemory,
    /// Mods that lack another one, or have the wrong version of it.
    Dependencies {
        problems: Vec<Dependency>,
    },
    DuplicateMod {
        id: String,
    },
    /// Files made for another loader, which were ignored.
    WrongLoader {
        files: Vec<String>,
    },
    Graphics,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Dependency {
    pub by: String,
    pub needs: String,
    /// Range of versions, as the loader writes it. `None` accepts any.
    pub version: Option<String>,
    /// It is not there. Otherwise it has another version.
    pub missing: bool,
}

fn pattern(regex: &str) -> Regex {
    #[allow(clippy::unwrap_used)] // Constant patterns, all of them used by the tests.
    Regex::new(regex).unwrap()
}

macro_rules! patterns {
    ($($name:ident = $regex:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| pattern($regex));)*
    };
}

patterns! {
    BAD_ARGUMENT = r"(?:Unrecognized VM option '|Unrecognized option: |Invalid (?:maximum|initial) heap size: )([^'\s]+)";
    CLASS_VERSION = r"class file version (\d+)";
    // Fabric translates its explanations to the language of the system, but not these codes.
    FABRIC = r"HARD_DEP(_\w+)? (\S+) \S+ \{depends (\S+) @ \[([^\]]*)\]";
    QUILT = r"(?m)^(.+) requires (?:version (.+?)|any version) of (.+), which is missing!";
    FORGE = r"Mod ID: '([^']+)', Requested by: '([^']+)', Expected range: '([^']*)', Actual version: '([^']*)'";
    DUPLICATE = r"(?:Found a duplicate mod (\S+) at|Mod ID: '([^']+)' from mod files:)";
    FABRIC_FOREIGN = r"Found \d+ non-fabric mods?:((?:\s+- .+)+)";
    FORGE_FOREIGN = r"File (?:.*[/\\])?(.+?) is a \w+ mod and cannot be loaded";
    GRAPHICS = r"GLFW error 6554[23]|Pixel format not accelerated|driver does not appear to support OpenGL|(?m)^# C  \[(?:ig|nvogl|atio|amdxx)\w*\.dll";
}

/// Finds the cause in the output of the game.
#[must_use]
pub fn explain(output: &str) -> CrashCause {
    if output.contains("insufficient memory for the Java Runtime")
        || output.contains("Could not reserve enough space")
    {
        return CrashCause::NotEnoughMemory;
    }
    if output.contains("Could not create the Java Virtual Machine") {
        let argument = BAD_ARGUMENT.captures(output).map(|c| c[1].to_owned());
        return CrashCause::BadArgument { argument };
    }
    if output.contains("java.lang.OutOfMemoryError") {
        return CrashCause::OutOfMemory;
    }
    if output.contains("UnsupportedClassVersionError") {
        // Class files of Java 1 were version 45.
        let needed = CLASS_VERSION
            .captures(output)
            .and_then(|c| c[1].parse::<u32>().ok())
            .and_then(|class| class.checked_sub(44));
        return CrashCause::WrongJava { needed };
    }
    if output.contains("AppClassLoader cannot be cast to class java.net.URLClassLoader") {
        return CrashCause::WrongJava { needed: Some(8) };
    }
    let problems = dependencies(output);
    if !problems.is_empty() {
        return CrashCause::Dependencies { problems };
    }
    if let Some(found) = DUPLICATE.captures(output) {
        let id = found.get(1).or_else(|| found.get(2));
        return CrashCause::DuplicateMod {
            id: id.map_or(String::new(), |m| m.as_str().into()),
        };
    }
    if GRAPHICS.is_match(output) {
        return CrashCause::Graphics;
    }
    // Last, because the loader goes on without them: it is only a hint.
    let files = foreign(output);
    if !files.is_empty() {
        return CrashCause::WrongLoader { files };
    }
    CrashCause::Unknown
}

fn dependencies(output: &str) -> Vec<Dependency> {
    let range = |text: &str| (!text.is_empty() && text != "*").then(|| text.to_owned());
    let fabric = FABRIC.captures_iter(output).map(|c| Dependency {
        by: c[2].into(),
        needs: c[3].into(),
        version: range(&c[4]),
        missing: c
            .get(1)
            .is_some_and(|kind| kind.as_str() == "_NO_CANDIDATE"),
    });
    let quilt = QUILT.captures_iter(output).map(|c| Dependency {
        by: c[1].trim().into(),
        needs: c[3].into(),
        version: c.get(2).and_then(|v| range(v.as_str())),
        missing: true,
    });
    let forge = FORGE.captures_iter(output).map(|c| Dependency {
        by: c[2].into(),
        needs: c[1].into(),
        version: range(&c[3]),
        missing: &c[4] == "[MISSING]",
    });
    let mut found: Vec<Dependency> = Vec::new();
    for problem in fabric.chain(quilt).chain(forge) {
        // The first mention is the most detailed one.
        let known = |d: &Dependency| d.by == problem.by && d.needs == problem.needs;
        if !found.iter().any(known) {
            found.push(problem);
        }
    }
    found
}

fn foreign(output: &str) -> Vec<String> {
    let fabric = FABRIC_FOREIGN.captures_iter(output).flat_map(|c| {
        c[1].lines()
            .filter_map(|line| Some(line.trim().strip_prefix("- ")?.to_owned()))
            .collect::<Vec<_>>()
    });
    let forge = FORGE_FOREIGN.captures_iter(output).map(|c| c[1].to_owned());
    fabric.chain(forge).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real(bytes: &[u8]) -> CrashCause {
        let lines = crate::output::parse(bytes, true).0;
        let text: Vec<String> = lines.into_iter().map(|l| l.text).collect();
        explain(&text.join("\n"))
    }

    fn dependency(by: &str, needs: &str, version: &str, missing: bool) -> CrashCause {
        CrashCause::Dependencies {
            problems: vec![Dependency {
                by: by.into(),
                needs: needs.into(),
                version: Some(version.into()),
                missing,
            }],
        }
    }

    #[test]
    fn explains_the_real_failures() {
        assert_eq!(
            // Captured on a computer in Spanish.
            real(include_bytes!(
                "../../../fixtures/crashes/fabric_missing.log"
            )),
            dependency("testmod", "sodium", ">=0.6.0", true)
        );
        assert_eq!(
            real(include_bytes!(
                "../../../fixtures/crashes/fabric_wrong_game.log"
            )),
            dependency("oldmod", "minecraft", "1.20.1", false)
        );
        assert_eq!(
            real(include_bytes!(
                "../../../fixtures/crashes/quilt_missing.log"
            )),
            dependency("Test Mod", "sodium", "[0.6.0, ∞)", true)
        );
        assert_eq!(
            real(include_bytes!(
                "../../../fixtures/crashes/neoforge_missing.log"
            )),
            dependency("testmod", "othermod", "[2,)", true)
        );
        assert_eq!(
            real(include_bytes!(
                "../../../fixtures/crashes/fabric_wrong_loader.log"
            )),
            CrashCause::WrongLoader {
                files: vec!["forge-missing.jar".into()]
            }
        );
        assert_eq!(
            real(include_bytes!(
                "../../../fixtures/crashes/old_java_option.log"
            )),
            CrashCause::BadArgument {
                argument: Some("UseCompactObjectHeaders".into())
            }
        );
    }

    #[test]
    fn explains_known_messages() {
        let java = "java.lang.UnsupportedClassVersionError: a/B has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version";
        for (text, cause) in [
            (java, CrashCause::WrongJava { needed: Some(21) }),
            (
                "java.lang.OutOfMemoryError: Java heap space",
                CrashCause::OutOfMemory,
            ),
            (
                "# There is insufficient memory for the Java Runtime Environment to continue.",
                CrashCause::NotEnoughMemory,
            ),
            (
                "Found a duplicate mod jei at [a.jar, b.jar]",
                CrashCause::DuplicateMod { id: "jei".into() },
            ),
            (
                "Skipping jar. File mods\\a b.jar is a Fabric mod and cannot be loaded",
                CrashCause::WrongLoader {
                    files: vec!["a b.jar".into()],
                },
            ),
            (
                "GLFW error 65542: WGL: The driver does not appear to support OpenGL",
                CrashCause::Graphics,
            ),
            ("java.lang.NullPointerException: x", CrashCause::Unknown),
        ] {
            assert_eq!(explain(text), cause, "{text}");
        }
    }
}
