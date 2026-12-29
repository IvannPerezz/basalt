//! App identity. Edit `identity.json` at the repository root, never this file.

pub const NAME: &str = env!("APP_NAME");
pub const IDENTIFIER: &str = env!("APP_IDENTIFIER");
pub const DEEP_LINK_SCHEME: &str = env!("APP_DEEP_LINK_SCHEME");
/// Microsoft Entra application used to sign in. It is public, not a secret.
pub const MSA_CLIENT_ID: &str = env!("APP_MSA_CLIENT_ID");
/// Application of Discord that shows what is being played. Public too, and empty if there is none.
pub const DISCORD_APP_ID: &str = env!("APP_DISCORD_APP_ID");
/// Public half of the key that signs the new versions. Without it there are no updates.
pub const UPDATER_KEY: &str = env!("APP_UPDATER_KEY");
pub const REPOSITORY: &str = env!("APP_REPOSITORY");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `User-Agent` sent with every HTTP request.
#[must_use]
pub fn user_agent() -> String {
    format!("{NAME}/{VERSION} (+{REPOSITORY})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_identifies_the_app_and_its_version() {
        let ua = user_agent();
        assert!(ua.starts_with(&format!("{NAME}/{VERSION} ")));
        assert!(ua.contains(REPOSITORY));
        assert!(ua.is_ascii());
    }

    #[test]
    fn deep_link_scheme_is_a_valid_url_scheme() {
        assert!(DEEP_LINK_SCHEME.starts_with(|c: char| c.is_ascii_lowercase()));
        assert!(
            DEEP_LINK_SCHEME
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
        );
    }
}
