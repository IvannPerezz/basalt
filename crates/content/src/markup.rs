//! Descriptions and changes are written by strangers in Markdown with HTML.

use std::{borrow::Cow, sync::LazyLock};

use ammonia::{Builder, UrlRelative, UrlRelativeEvaluate};
use pulldown_cmark::{Options, Parser, html};

/// The only hosts the page may ask for pictures, one of each source. The security policy of the
/// window says the same.
const PICTURES: &[&str] = &["https://cdn.modrinth.com/", "https://media.forgecdn.net/"];

/// Completes the links to other places of the same site.
struct Site(&'static str);

impl UrlRelativeEvaluate<'_> for Site {
    fn evaluate<'a>(&self, url: &'a str) -> Option<Cow<'a, str>> {
        let own = url.starts_with('/') && !url.starts_with("//");
        own.then(|| Cow::Owned(format!("{}{url}", self.0)))
    }
}

static MODRINTH: LazyLock<Builder<'static>> = LazyLock::new(|| cleaner("https://modrinth.com"));
static CURSEFORGE: LazyLock<Builder<'static>> =
    LazyLock::new(|| cleaner("https://www.curseforge.com"));

fn cleaner(site: &'static str) -> Builder<'static> {
    let mut cleaner = Builder::default();
    // Many descriptions are centered.
    for element in ["p", "div", "h1", "h2", "h3", "h4", "h5", "h6"] {
        cleaner.add_tag_attribute_values(element, "align", ["left", "center", "right"]);
    }
    cleaner
        .url_schemes(["http", "https"].into())
        .url_relative(UrlRelative::Custom(Box::new(Site(site))))
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attribute, value| {
            // Other hosts would learn who looks at each project. The text of the picture stays.
            let hidden = element == "img" && attribute == "src" && !allowed_picture(value);
            (!hidden).then_some(Cow::Borrowed(value))
        });
    cleaner
}

/// Turns Markdown into HTML without scripts, styles, frames or pictures of other sites.
pub(crate) fn render(markdown: &str) -> String {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let mut page = String::new();
    html::push_html(&mut page, Parser::new_ext(markdown, options));
    MODRINTH.clean(&page).to_string()
}

/// The same for `CurseForge`, which writes HTML.
pub(crate) fn clean(page: &str) -> String {
    CURSEFORGE.clean(page).to_string()
}

/// Whether a picture can be shown.
pub(crate) fn allowed_picture(url: &str) -> bool {
    PICTURES.iter().any(|host| url.starts_with(host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_text_and_removes_what_can_do_harm() {
        let page = render(
            "# Title\n\n<script>alert(1)</script><iframe src=\"https://a.b\"></iframe>\n\n\
             <p style=\"position:fixed\" onclick=\"x()\">Hi</p>\n\n[bad](javascript:x()) \
             [good](https://example.com) [mod](/mod/sodium) [odd](//evil.com)\n\n|a|b|\n|-|-|\n|1|2|",
        );
        assert!(
            page.contains("<h1>Title</h1>") && page.contains("<td>1</td>"),
            "{page}"
        );
        for bad in [
            "script", "iframe", "style", "onclick", "alert(1)", "evil.com",
        ] {
            assert!(!page.contains(bad), "{bad}: {page}");
        }
        assert!(
            page.contains("href=\"https://modrinth.com/mod/sodium\""),
            "{page}"
        );
        assert!(page.contains("href=\"https://example.com\""), "{page}");
    }

    #[test]
    fn keeps_what_is_centered() {
        let page = render("<p align=\"center\">a</p>\n\n<p align=\"x\" class=\"y\">b</p>");
        assert!(page.contains("<p align=\"center\">a</p>"), "{page}");
        assert!(page.contains("<p>b</p>"), "{page}");
    }

    #[test]
    fn only_shows_pictures_of_the_source() {
        let page = render(
            "![a](https://cdn.modrinth.com/a.png) ![other](https://tracker.example/b.png) \
             ![c](https://cdn.modrinth.com.evil.com/c.png)",
        );
        assert!(page.contains("https://cdn.modrinth.com/a.png"));
        assert!(!page.contains("tracker.example") && !page.contains("evil"));
        assert!(page.contains("alt=\"other\""), "{page}");
    }
}
