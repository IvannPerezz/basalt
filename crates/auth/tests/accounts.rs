//! Complete sign-in against local servers, and every way it can fail.
#![allow(clippy::unwrap_used)] // The lint setting for tests skips helper functions.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use basalt_auth::{
    Account, AccountManager, AuthClient, Endpoints, KeyStore, LookChange, MicrosoftTokens,
    SkinVariant, default_face,
};
use basalt_core::{
    error::{AppError, AuthError, ErrorCode},
    paths::DataDirs,
};
use basalt_net::{Client, NetConfig, Url};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::Digest;
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;
use wiremock::{
    Mock, MockServer, ResponseTemplate, Times,
    matchers::{body_partial_json, body_string_contains, header, method, path},
};

const ID: &str = "069a79f444e94726a5befca90e38aaf5";
const OTHER_ID: &str = "853c80ef3c3749fdaa49938b674adae6";
const DAY: u64 = 86_400;

#[derive(Clone, Default)]
struct MemoryKeys(Arc<Mutex<Option<[u8; 32]>>>);

impl KeyStore for MemoryKeys {
    fn load(&self) -> Result<Option<[u8; 32]>, AppError> {
        Ok(*self.0.lock().unwrap())
    }
    fn save(&self, key: &[u8; 32]) -> Result<(), AppError> {
        *self.0.lock().unwrap() = Some(*key);
        Ok(())
    }
}

struct NoKeys;

impl KeyStore for NoKeys {
    fn load(&self) -> Result<Option<[u8; 32]>, AppError> {
        Err(AuthError::SecretStorage("locked".into()).into())
    }
    fn save(&self, _: &[u8; 32]) -> Result<(), AppError> {
        Err(AuthError::SecretStorage("locked".into()).into())
    }
}

struct World {
    server: MockServer,
    dir: TempDir,
    keys: MemoryKeys,
    cancel: CancellationToken,
}

fn json_answer(status: u16, body: &Value) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_json(body)
}

impl World {
    async fn new() -> Self {
        Self {
            server: MockServer::start().await,
            dir: tempfile::tempdir().unwrap(),
            keys: MemoryKeys::default(),
            cancel: CancellationToken::new(),
        }
    }

    /// Every service answers well. Mocks mounted before this one win.
    async fn healthy(self, expires_in: u64) -> Self {
        self.on("POST", "/token", 200, &tokens("ms-access", "ms-refresh"))
            .await;
        self.on("POST", "/user/authenticate", 200, &xbox("user-token"))
            .await;
        self.on("POST", "/xsts/authorize", 200, &xbox("xsts-token"))
            .await;
        self.on(
            "POST",
            "/authentication/login_with_xbox",
            200,
            &json!({ "access_token": "mc-token", "expires_in": expires_in }),
        )
        .await;
        self.on("GET", "/minecraft/profile", 200, &profile(ID, "Steve"))
            .await;
        self
    }

    async fn on(&self, verb: &str, route: &str, status: u16, body: &Value) {
        self.expect(verb, route, status, body, 0..).await;
    }

    async fn expect(
        &self,
        verb: &str,
        route: &str,
        status: u16,
        body: &Value,
        times: impl Into<Times>,
    ) {
        Mock::given(method(verb))
            .and(path(route))
            .respond_with(json_answer(status, body))
            .expect(times)
            .mount(&self.server)
            .await;
    }

    fn auth(&self) -> AuthClient {
        let net = Client::new(NetConfig {
            attempts: 2,
            backoff: Duration::from_millis(5),
            https_only: false,
            ..NetConfig::default()
        })
        .unwrap();
        let url = self.server.uri();
        AuthClient::with_endpoints(
            net,
            Endpoints {
                microsoft: url.clone(),
                xbox_user: url.clone(),
                xsts: url.clone(),
                minecraft: url.clone(),
                textures: url.clone(),
                names: url.clone(),
                sessions: url,
            },
        )
    }

    fn manager(&self) -> AccountManager {
        let dirs = DataDirs::new(self.dir.path().into());
        AccountManager::open(self.auth(), dirs, Box::new(self.keys.clone())).unwrap()
    }

    async fn sign_in(&self, manager: &AccountManager) -> Result<Account, AppError> {
        let tokens = browser_sign_in(manager.auth(), "code=the-code", &self.cancel).await?;
        manager.add(tokens, &self.cancel).await
    }
}

fn tokens(access: &str, refresh: &str) -> Value {
    json!({ "access_token": access, "refresh_token": refresh, "expires_in": 3600 })
}

fn xbox(token: &str) -> Value {
    json!({ "Token": token, "DisplayClaims": { "xui": [{ "uhs": "hash" }] } })
}

fn profile(id: &str, name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "skins": [
            { "id": "1", "state": "INACTIVE", "url": "http://textures.minecraft.net/texture/old", "variant": "CLASSIC" },
            { "id": "2", "state": "ACTIVE", "url": "http://textures.minecraft.net/texture/new", "variant": "SLIM" },
        ],
        "capes": [],
    })
}

/// Does what the browser does: visits the redirect address with the answer of Microsoft.
async fn browser_sign_in(
    auth: &AuthClient,
    answer: &str,
    cancel: &CancellationToken,
) -> Result<MicrosoftTokens, AppError> {
    let login = auth.start_browser_login().await?;
    let url = Url::parse(&login.url).unwrap();
    let param = |name: &str| url.query_pairs().find(|(k, _)| k == name).unwrap().1;
    assert_eq!(param("code_challenge_method"), "S256");
    assert_eq!(param("scope"), "XboxLive.signin offline_access");
    let visit = format!(
        "{}/?{answer}&state={}",
        param("redirect_uri"),
        param("state")
    );
    let browser = async {
        let page = reqwest::get(visit).await.unwrap();
        assert_eq!(page.status(), 200);
    };
    tokio::join!(auth.finish_browser_login(login, cancel), browser).0
}

fn skin_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 64, 64);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[90; 64 * 64 * 3]).unwrap();
    writer.finish().unwrap();
    out
}

fn code(result: Result<impl Sized, AppError>) -> ErrorCode {
    match result {
        Ok(_) => panic!("it should have failed"),
        Err(error) => error.code(),
    }
}

#[tokio::test]
async fn signs_in_and_sends_what_each_service_expects() {
    let world = World::new().await;
    for (route, body) in [
        (
            "/user/authenticate",
            json!({ "Properties": { "RpsTicket": "d=ms-access" } }),
        ),
        (
            "/xsts/authorize",
            json!({ "Properties": { "UserTokens": ["user-token"], "SandboxId": "RETAIL" } }),
        ),
    ] {
        let token = if route.starts_with("/user") {
            "user-token"
        } else {
            "xsts-token"
        };
        Mock::given(path(route))
            .and(body_partial_json(body))
            .respond_with(json_answer(200, &xbox(token)))
            .expect(1)
            .mount(&world.server)
            .await;
    }
    Mock::given(path("/authentication/login_with_xbox"))
        .and(body_partial_json(
            json!({ "identityToken": "XBL3.0 x=hash;xsts-token" }),
        ))
        .respond_with(json_answer(
            200,
            &json!({ "access_token": "mc-token", "expires_in": DAY }),
        ))
        .expect(1)
        .mount(&world.server)
        .await;
    Mock::given(path("/minecraft/profile"))
        .and(header("authorization", "Bearer mc-token"))
        .respond_with(json_answer(200, &profile(ID, "Steve")))
        .expect(1)
        .mount(&world.server)
        .await;
    Mock::given(path("/token"))
        .and(body_string_contains("code=the-code"))
        .and(body_string_contains("code_verifier="))
        .respond_with(json_answer(200, &tokens("ms-access", "ms-refresh")))
        .expect(1)
        .mount(&world.server)
        .await;

    let manager = world.manager();
    let account = world.sign_in(&manager).await.unwrap();
    assert_eq!(account.name, "Steve");
    assert!(account.active);
    assert!(account.skin.unwrap().url.ends_with("/new"));

    // A new session starts the game without any request: the token is still good.
    let session = world
        .manager()
        .session(account.id, &world.cancel)
        .await
        .unwrap();
    assert_eq!(session.access_token.expose(), "mc-token");
    assert!(!session.offline);
}

#[tokio::test]
async fn tokens_are_never_stored_or_printed_in_clear() {
    let world = World::new().await.healthy(DAY).await;
    let manager = world.manager();
    let account = world.sign_in(&manager).await.unwrap();
    let session = manager.session(account.id, &world.cancel).await.unwrap();
    let key = basalt_core::secret::Secret::new("site-key");
    manager.set_secret("site", Some(&key)).unwrap();
    let printed = format!(
        "{key:?}{session:?}{}",
        serde_json::to_string(&account).unwrap()
    );
    drop(manager);
    assert_eq!(world.manager().secret("site").unwrap(), Some(key));
    for entry in std::fs::read_dir(world.dir.path()).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            let bytes = std::fs::read(&path).unwrap();
            for secret in ["mc-token", "ms-refresh", "site-key"] {
                let found = bytes.windows(secret.len()).any(|w| w == secret.as_bytes());
                assert!(!found, "{secret} in {}", path.display());
                assert!(!printed.contains(secret));
            }
        }
    }
}

#[tokio::test]
async fn each_xbox_problem_has_its_own_error() {
    for (xerr, expected) in [
        (2_148_916_227_u64, ErrorCode::XboxBanned),
        (2_148_916_233, ErrorCode::XboxNoProfile),
        (2_148_916_235, ErrorCode::XboxRegion),
        (2_148_916_236, ErrorCode::XboxAgeVerification),
        (2_148_916_237, ErrorCode::XboxAgeVerification),
        (2_148_916_238, ErrorCode::XboxChildAccount),
        (2_148_916_999, ErrorCode::XboxDenied),
    ] {
        let world = World::new().await;
        let body = json!({ "Identity": "0", "XErr": xerr, "Message": "", "Redirect": "" });
        world.on("POST", "/xsts/authorize", 401, &body).await;
        let world = world.healthy(DAY).await;
        let manager = world.manager();
        assert_eq!(code(world.sign_in(&manager).await), expected);
        assert!(manager.list().unwrap().is_empty());
    }
}

#[tokio::test]
async fn app_without_approval_and_accounts_without_the_game() {
    let world = World::new().await;
    let denied = json!({ "errorMessage": "Invalid app registration" });
    world
        .on("POST", "/authentication/login_with_xbox", 403, &denied)
        .await;
    let world = world.healthy(DAY).await;
    let result = world.sign_in(&world.manager()).await;
    assert_eq!(code(result), ErrorCode::AppNotApproved);

    for (items, expected) in [
        (json!([]), ErrorCode::GameNotOwned),
        (
            json!([{ "name": "game_minecraft" }]),
            ErrorCode::NoGameProfile,
        ),
    ] {
        let world = World::new().await;
        let missing = json!({ "error": "NOT_FOUND" });
        world.on("GET", "/minecraft/profile", 404, &missing).await;
        let owned = json!({ "items": items });
        world.on("GET", "/entitlements/mcstore", 200, &owned).await;
        let world = world.healthy(DAY).await;
        assert_eq!(code(world.sign_in(&world.manager()).await), expected);
    }
}

#[tokio::test]
async fn sign_in_cancelled_in_the_browser() {
    let world = World::new().await.healthy(DAY).await;
    let result = browser_sign_in(&world.auth(), "error=access_denied", &world.cancel).await;
    assert_eq!(code(result), ErrorCode::SignInDeclined);
}

#[tokio::test]
async fn rate_limits_are_retried_and_then_reported() {
    let world = World::new().await;
    world
        .expect("POST", "/user/authenticate", 429, &json!({}), 2)
        .await;
    let world = world.healthy(DAY).await;
    let result = world.sign_in(&world.manager()).await;
    assert_eq!(code(result), ErrorCode::RateLimited);
}

#[tokio::test]
async fn device_code_waits_until_the_user_finishes() {
    let world = World::new().await;
    let device = json!({
        "user_code": "ABC123",
        "device_code": "device",
        "verification_uri": "https://www.microsoft.com/link",
        "expires_in": 900,
        "interval": 0,
    });
    world.on("POST", "/devicecode", 200, &device).await;
    Mock::given(path("/token"))
        .respond_with(json_answer(
            400,
            &json!({ "error": "authorization_pending" }),
        ))
        .up_to_n_times(2)
        .expect(2)
        .mount(&world.server)
        .await;
    let world = world.healthy(DAY).await;
    let auth = world.auth();
    let login = auth.start_device_login(&world.cancel).await.unwrap();
    assert_eq!(login.user_code, "ABC123");
    assert!(!format!("{login:?}").contains("\"device\""));
    let tokens = auth.finish_device_login(login, &world.cancel).await;
    assert!(tokens.is_ok());

    for (error, expected) in [
        ("authorization_declined", ErrorCode::SignInDeclined),
        ("expired_token", ErrorCode::SignInTimeout),
        ("invalid_client", ErrorCode::SignInFailed),
    ] {
        let world = World::new().await;
        world.on("POST", "/devicecode", 200, &device).await;
        world
            .on("POST", "/token", 400, &json!({ "error": error }))
            .await;
        let auth = world.auth();
        let login = auth.start_device_login(&world.cancel).await.unwrap();
        let result = auth.finish_device_login(login, &world.cancel).await;
        assert_eq!(code(result), expected, "{error}");
    }
}

#[tokio::test]
async fn simultaneous_launches_renew_the_session_once() {
    let world = World::new().await.healthy(0).await;
    let manager = world.manager();
    let id = world.sign_in(&manager).await.unwrap().id;
    world.server.reset().await;

    Mock::given(path("/token"))
        .and(body_string_contains("refresh_token=ms-refresh"))
        .respond_with(json_answer(200, &tokens("ms-access-2", "ms-refresh-2")))
        .expect(1)
        .mount(&world.server)
        .await;
    let world = world.healthy(DAY).await;
    let (a, b) = tokio::join!(
        manager.session(id, &world.cancel),
        manager.session(id, &world.cancel)
    );
    assert_eq!(a.unwrap().access_token, b.unwrap().access_token);
}

#[tokio::test]
async fn the_new_refresh_token_survives_a_failure_later_in_the_chain() {
    let world = World::new().await.healthy(0).await;
    let manager = world.manager();
    let id = world.sign_in(&manager).await.unwrap().id;
    world.server.reset().await;
    world
        .on(
            "POST",
            "/token",
            200,
            &tokens("ms-access-2", "ms-refresh-2"),
        )
        .await;
    world
        .on("POST", "/user/authenticate", 503, &json!({}))
        .await;
    assert!(manager.session(id, &world.cancel).await.unwrap().offline);
    world.server.reset().await;

    Mock::given(path("/token"))
        .and(body_string_contains("refresh_token=ms-refresh-2"))
        .respond_with(json_answer(200, &tokens("ms-access-3", "ms-refresh-3")))
        .expect(1)
        .mount(&world.server)
        .await;
    let world = world.healthy(DAY).await;
    assert!(!manager.session(id, &world.cancel).await.unwrap().offline);
}

#[tokio::test]
async fn only_connection_problems_allow_playing_offline() {
    let world = World::new().await.healthy(0).await;
    let manager = world.manager();
    let id = world.sign_in(&manager).await.unwrap().id;

    world.server.reset().await;
    world.on("POST", "/token", 503, &json!({})).await;
    let session = manager.session(id, &world.cancel).await.unwrap();
    assert!(session.offline);
    assert_eq!(session.name, "Steve");

    world.server.reset().await;
    let revoked = json!({ "error": "invalid_grant" });
    world.on("POST", "/token", 400, &revoked).await;
    let result = manager.session(id, &world.cancel).await;
    assert_eq!(code(result), ErrorCode::SignInExpired);

    manager.remove(id).await.unwrap();
    let result = manager.session(id, &world.cancel).await;
    assert_eq!(code(result), ErrorCode::NotFound);
}

#[tokio::test]
async fn several_accounts_with_one_active() {
    let world = World::new().await.healthy(DAY).await;
    let manager = world.manager();
    let steve = world.sign_in(&manager).await.unwrap().id;
    world.server.reset().await;
    world
        .on("GET", "/minecraft/profile", 200, &profile(OTHER_ID, "Alex"))
        .await;
    let world = world.healthy(DAY).await;
    let alex = world.sign_in(&manager).await.unwrap().id;

    let active = |m: &AccountManager| m.active().unwrap().map(|a| a.name);
    assert_eq!(active(&manager).as_deref(), Some("Alex"));
    manager.set_active(steve).unwrap();
    assert_eq!(active(&manager).as_deref(), Some("Steve"));
    // Signing in again replaces the account instead of repeating it.
    world.sign_in(&manager).await.unwrap();
    assert_eq!(manager.list().unwrap().len(), 2);
    manager.remove(alex).await.unwrap();
    assert_eq!(active(&manager).as_deref(), Some("Steve"));
    assert_eq!(code(manager.set_active(alex)), ErrorCode::NotFound);
    manager.remove(steve).await.unwrap();
    assert_eq!(active(&manager), None);
}

#[tokio::test]
async fn a_lost_key_asks_to_sign_in_again() {
    let world = World::new().await.healthy(DAY).await;
    let id = world.sign_in(&world.manager()).await.unwrap().id;
    *world.keys.0.lock().unwrap() = Some([7; 32]);
    let result = world.manager().session(id, &world.cancel).await;
    assert_eq!(code(result), ErrorCode::SignInExpired);
}

#[tokio::test]
async fn without_a_credential_store_nothing_is_saved() {
    let world = World::new().await.healthy(DAY).await;
    let dirs = DataDirs::new(world.dir.path().into());
    let manager = AccountManager::open(world.auth(), dirs, Box::new(NoKeys)).unwrap();
    let result = world.sign_in(&manager).await;
    assert_eq!(code(result), ErrorCode::SecretStorage);
    assert!(manager.list().unwrap().is_empty());
}

#[tokio::test]
async fn an_unreadable_skin_shows_the_neutral_face() {
    let world = World::new().await.healthy(DAY).await;
    let manager = world.manager();
    let account = world.sign_in(&manager).await.unwrap();
    assert_eq!(manager.face(&account, &world.cancel).await, default_face());
}

#[tokio::test]
async fn the_look_is_read_and_changed_only_once() {
    let world = World::new().await;
    let cape = "11111111-2222-3333-4444-555555555555";
    let id_of_other = "66666666-2222-3333-4444-555555555555";
    let mut answer = profile(ID, "Steve");
    answer["skins"] = json!([]);
    answer["capes"] = json!([
        { "id": cape, "state": "ACTIVE", "url": "http://elsewhere.example/x", "alias": "Migrator" },
        { "id": id_of_other, "state": "INACTIVE", "url": "http://textures.minecraft.net/texture/abc", "alias": "Old" },
    ]);
    // Its name is not the hash of its file, as in some official ones.
    Mock::given(path("/texture/abc"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(skin_png()))
        .mount(&world.server)
        .await;
    // The variant and the file travel in a form, and the cape in JSON.
    Mock::given(method("POST"))
        .and(path("/minecraft/profile/skins"))
        .and(header("authorization", "Bearer mc-token"))
        .and(body_string_contains("name=\"variant\"\r\n\r\nslim"))
        .and(body_string_contains(
            "Content-Type: image/png\r\n\r\nthe-png",
        ))
        .respond_with(json_answer(200, &answer))
        .expect(1)
        .mount(&world.server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/minecraft/profile/capes/active"))
        .and(body_partial_json(json!({ "capeId": cape })))
        .respond_with(json_answer(200, &answer))
        .expect(1)
        .mount(&world.server)
        .await;
    world
        .expect("DELETE", "/minecraft/profile/skins/active", 200, &answer, 1)
        .await;
    // Insisting could suspend the account.
    world
        .expect(
            "DELETE",
            "/minecraft/profile/capes/active",
            429,
            &json!({}),
            1,
        )
        .await;
    let world = world.healthy(DAY).await;
    let manager = world.manager();
    let id = world.sign_in(&manager).await.unwrap().id;
    let change = |change| manager.look(id, Some(change), &world.cancel);

    let look = change(LookChange::Skin(b"the-png".into(), SkinVariant::Slim))
        .await
        .unwrap();
    assert!(look.skin.is_none());
    let [one, other] = &look.capes[..] else {
        panic!("{look:?}")
    };
    // Its address is not one of Minecraft, so it is not even asked for.
    assert!(one.active && one.name == "Migrator" && one.texture.is_none());
    assert!(!other.active && other.texture.is_some());
    assert!(manager.active().unwrap().unwrap().skin.is_none());

    change(LookChange::Cape(Some(one.id))).await.unwrap();
    change(LookChange::DefaultSkin).await.unwrap();
    let limited = change(LookChange::Cape(None)).await;
    assert_eq!(code(limited), ErrorCode::RateLimited);
}

#[tokio::test]
async fn a_refused_skin_says_so() {
    let world = World::new().await;
    world
        .on("POST", "/minecraft/profile/skins", 400, &json!({}))
        .await;
    let world = world.healthy(DAY).await;
    let manager = world.manager();
    let id = world.sign_in(&manager).await.unwrap().id;
    let skin = LookChange::Skin(vec![1], SkinVariant::Classic);
    let refused = manager.look(id, Some(skin), &world.cancel).await;
    assert_eq!(code(refused), ErrorCode::InvalidInput);
}

#[tokio::test]
async fn the_skin_of_another_player_is_found_by_name() {
    let world = World::new().await;
    let dirs = DataDirs::new(world.dir.path().into());
    let id = "853c80ef3c3749fdaa49938b674adae6";
    let png = skin_png();
    let hash = hex::encode(sha2::Sha256::digest(&png));
    let textures = json!({ "textures": { "SKIN": {
        "url": format!("http://textures.minecraft.net/texture/{hash}"),
        "metadata": { "model": "slim" },
    } } });
    let answers = [
        (
            "/users/profiles/minecraft/some_one",
            json!({ "id": id, "name": "Some_One" }),
        ),
        (
            "/session/minecraft/profile/853c80ef3c3749fdaa49938b674adae6",
            json!({ "id": id, "name": "Some_One", "properties": [
                { "name": "textures", "value": STANDARD.encode(textures.to_string()) },
            ] }),
        ),
    ];
    for (place, body) in answers {
        Mock::given(method("GET"))
            .and(path(place))
            .respond_with(json_answer(200, &body))
            .mount(&world.server)
            .await;
    }
    Mock::given(method("GET"))
        .and(path(format!("/texture/{hash}")))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(png))
        .mount(&world.server)
        .await;
    let auth = world.auth();
    let (name, skin) = auth
        .player_skin(" some_one ", &dirs, &world.cancel)
        .await
        .unwrap();
    assert_eq!((&*name, skin.variant), ("Some_One", SkinVariant::Slim));
    let nobody = auth.player_skin("nobody", &dirs, &world.cancel).await;
    assert_eq!(code(nobody), ErrorCode::NotFound);
    for bad in ["", "a/b", "a?b", "ñ"] {
        let refused = auth.player_skin(bad, &dirs, &world.cancel).await;
        assert_eq!(code(refused), ErrorCode::InvalidInput, "{bad}");
    }
}
