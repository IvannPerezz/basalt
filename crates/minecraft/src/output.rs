//! What the game prints: levels, times and nothing private.

use std::{path::Path, sync::LazyLock};

use regex::{Captures, Regex, RegexBuilder};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

/// One line on the screen. A message of several lines becomes several of these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Line {
    pub level: Level,
    /// Unix time in milliseconds. Only the first line of a message has it, and only if known.
    pub time: Option<u64>,
    pub text: String,
}

/// Splits what the game printed into lines and returns how many bytes were understood.
///
/// Mojang configures the game to print its messages as XML, mixed with plain text from Java and
/// from the mods. Unless `complete`, an unfinished message at the end is left for the next call.
#[must_use]
pub fn parse(bytes: &[u8], complete: bool) -> (Vec<Line>, usize) {
    const OPEN: &[u8] = b"<log4j:Event ";
    const CLOSE: &[u8] = b"</log4j:Event>";
    let mut lines = Vec::new();
    let mut at = 0;
    let mut plain = Level::Info;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let indent = rest.iter().take_while(|b| b.is_ascii_whitespace()).count();
        if rest[indent..].starts_with(OPEN) {
            if let Some(end) = find(rest, CLOSE) {
                event(&decode(&rest[indent..end]), &mut lines);
                at += end + CLOSE.len();
                // The line break belongs to the message.
                at += bytes[at..]
                    .iter()
                    .take_while(|b| b"\r\n".contains(b))
                    .count();
                continue;
            }
            if !complete {
                break;
            }
        }
        let Some(end) = rest.iter().position(|b| *b == b'\n') else {
            if complete {
                plain_line(&decode(rest), &mut plain, &mut lines);
                at = bytes.len();
            }
            break;
        };
        plain_line(&decode(&rest[..end]), &mut plain, &mut lines);
        at += end + 1;
    }
    (lines, at)
}

fn find(bytes: &[u8], what: &[u8]) -> Option<usize> {
    bytes.windows(what.len()).position(|w| w == what)
}

/// Messages are UTF-8, but Java prints its own errors with the code page of the system.
fn decode(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).map_or_else(
        |_| bytes.iter().copied().map(char::from).collect(),
        str::to_owned,
    )
}

fn pattern(regex: &str) -> Regex {
    #[allow(clippy::unwrap_used)] // Constant patterns, all of them used by the tests.
    RegexBuilder::new(regex).build().unwrap()
}

fn event(xml: &str, lines: &mut Vec<Line>) {
    static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(\w+)="([^"]*)""#));
    static CDATA: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)<!\[CDATA\[(.*?)\]\]>"));

    let head = xml.split_once('>').map_or(xml, |(head, _)| head);
    let (mut time, mut level) = (None, Level::Info);
    for attribute in ATTRIBUTE.captures_iter(head) {
        match &attribute[1] {
            "timestamp" => time = attribute[2].parse().ok(),
            "level" => level = named(&attribute[2]).unwrap_or(Level::Info),
            _ => {}
        }
    }
    // The message and, after it, the exception. A `]]>` inside a text splits it in two parts.
    for part in xml.split("<log4j:Throwable>") {
        let text: String = CDATA
            .captures_iter(&part.replace("]]>]]&gt;<![CDATA[", "]]\u{0}"))
            .map(|c| c[1].replace("]]\u{0}", "]]>"))
            .collect();
        for text in text.trim_end().lines() {
            lines.push(Line {
                level,
                time: time.take(),
                text: text.trim_end().into(),
            });
        }
    }
}

fn named(level: &str) -> Option<Level> {
    Some(match level {
        "TRACE" | "DEBUG" => Level::Debug,
        "INFO" => Level::Info,
        "WARN" => Level::Warn,
        "ERROR" | "FATAL" | "SEVERE" => Level::Error,
        _ => return None,
    })
}

/// Lines without a level take the one of the line before if they continue it.
fn plain_line(text: &str, last: &mut Level, lines: &mut Vec<Line>) {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^(?:\[[^\]]*\] ?)*\[(?:[^\]]*/)?([A-Z]+)\]"));
    let text = text.trim_end();
    if text.is_empty() {
        return;
    }
    let continues = text.starts_with(char::is_whitespace) || text.starts_with("Caused by:");
    *last = if let Some(level) = TAG.captures(text).and_then(|c| named(&c[1])) {
        level
    } else if continues {
        *last
    } else if text.starts_with("Exception in thread")
        || text.starts_with("Error: ")
        || text.starts_with("---- ")
    {
        Level::Error
    } else {
        Level::Info
    };
    lines.push(Line {
        level: *last,
        time: None,
        text: text.into(),
    });
}

/// Hides session tokens and the name of the user folder.
pub struct Redactor {
    secrets: Regex,
    home: Option<Regex>,
}

impl Redactor {
    #[must_use]
    pub fn new(home: Option<&Path>) -> Self {
        let home = home.and_then(Path::to_str).filter(|h| h.len() > 3);
        Self {
            secrets: pattern(
                r"(?i)(--(?:accessToken|session|uuid)[,=\s]+|session id is |token:)[^\s,\])]+|\beyJ[\w-]{10,}\.[\w-]+\.[\w-]*",
            ),
            home: home.and_then(|home| {
                // As a path or as an address, with either separator.
                let mut any = String::new();
                for c in home.chars() {
                    if matches!(c, '/' | '\\') {
                        any.push_str(r"[/\\]+");
                    } else if c.is_ascii() {
                        any.push_str(&regex::escape(&c.to_string()));
                    } else {
                        let mut bytes = [0; 4];
                        let escaped: String = c
                            .encode_utf8(&mut bytes)
                            .bytes()
                            .map(|b| format!("%{b:02x}"))
                            .collect();
                        any.push_str(&format!("(?:{c}|{escaped})"));
                    }
                }
                RegexBuilder::new(&any).case_insensitive(true).build().ok()
            }),
        }
    }

    #[must_use]
    pub fn clean(&self, text: &str) -> String {
        let text = self.secrets.replace_all(text, |c: &Captures<'_>| {
            format!("{}<hidden>", c.get(1).map_or("", |m| m.as_str()))
        });
        match &self.home {
            Some(home) => home.replace_all(&text, "~").into_owned(),
            None => text.into_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FABRIC: &[u8] = include_bytes!("../../../fixtures/crashes/fabric_missing.log");

    #[test]
    fn reads_messages_and_exceptions() {
        let (lines, used) = parse(FABRIC, true);
        assert_eq!(used, FABRIC.len());
        assert_eq!(
            lines[0].text,
            "Loading Minecraft 26.1 with Fabric Loader 0.20.1"
        );
        assert_eq!(lines[0].time, Some(1_798_514_321_726));
        let at = lines
            .iter()
            .position(|l| l.text == "Incompatible mods found!")
            .unwrap();
        assert_eq!(lines[at].level, Level::Error);
        assert!(lines[at + 1].text.contains("FormattedException"));
        assert_eq!(lines[at + 1].time, None);
        assert!(lines.iter().all(|l| !l.text.contains("CDATA")));
    }

    #[test]
    fn an_unfinished_message_waits_for_the_rest() {
        // As if the file was read again after every few bytes.
        let whole = parse(FABRIC, true).0;
        let (mut lines, mut from) = (Vec::new(), 0);
        for end in (0..FABRIC.len()).step_by(97) {
            let (new, used) = parse(&FABRIC[from..end], false);
            lines.extend(new);
            from += used;
        }
        lines.extend(parse(&FABRIC[from..], true).0);
        assert_eq!(lines, whole);
    }

    #[test]
    fn reads_plain_text_in_the_code_page_of_the_system() {
        let text = b"[04:19:01] [Render thread/WARN]: careful\nException in thread \"main\" x\n\tat a.b(C.java:1)\nIv\xe1n\n";
        let (lines, _) = parse(text, true);
        let levels: Vec<Level> = lines.iter().map(|l| l.level).collect();
        assert_eq!(
            levels,
            [Level::Warn, Level::Error, Level::Error, Level::Info]
        );
        assert_eq!(lines[3].text, "Iván");
    }

    #[test]
    fn a_message_can_contain_the_end_mark() {
        let xml = b"<log4j:Event level=\"INFO\" timestamp=\"5\">\n<log4j:Message><![CDATA[a ]]>]]&gt;<![CDATA[ b]]></log4j:Message>\n</log4j:Event>\n";
        assert_eq!(parse(xml, false).0[0].text, "a ]]> b");
    }

    #[test]
    fn hides_tokens_and_the_user_folder() {
        let r = Redactor::new(Some(Path::new("C:\\Users\\José")));
        for (text, clean) in [
            ("(Session ID is token:abc:def)", "(Session ID is <hidden>)"),
            (
                "args [--accessToken, abc.def, --uuid, 123, --width, 5]",
                "args [--accessToken, <hidden>, --uuid, <hidden>, --width, 5]",
            ),
            ("Bearer eyJhbGciOiJIUzI1.eyJ4dWki.abc_1", "Bearer <hidden>"),
            ("in C:\\Users\\José\\x", "in ~\\x"),
            ("in file:/C:/Users/Jos%c3%a9/x", "in file:/~/x"),
            (
                "Reloading ResourceManager: vanilla",
                "Reloading ResourceManager: vanilla",
            ),
        ] {
            assert_eq!(r.clean(text), clean);
        }
    }
}
