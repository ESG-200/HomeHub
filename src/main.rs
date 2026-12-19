use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::ImageEncoder;
use hickory_resolver::{config::{LookupIpStrategy, NameServerConfigGroup, ResolverConfig, ResolverOpts}, TokioAsyncResolver};
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post, put},
    Json, Router,
};
use rand::{distributions::Alphanumeric, Rng};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::Cursor,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use tokio::sync::RwLock;
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;
use tower_http::{services::ServeDir, trace::TraceLayer};
use uuid::Uuid;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_ICON: usize = 5 * 1024 * 1024;
const MAX_ICON_EDGE: u32 = 256;
const DEFAULT_TITLE: &str = "HomeHub";

#[derive(Clone, Serialize, Deserialize)]
struct Config {
    password_hash: Option<String>,
    apps: Vec<App>,
    background: Option<String>,
    #[serde(default = "default_title")]
    title: String,
    #[serde(default)]
    dns_primary: Option<IpAddr>,
    #[serde(default)]
    dns_fallback: Option<IpAddr>,
}

fn default_title() -> String {
    DEFAULT_TITLE.to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            password_hash: None,
            apps: Vec::new(),
            background: None,
            title: default_title(),
            dns_primary: None,
            dns_fallback: None,
        }
    }
}

fn optimized_icon(icon: &str) -> Option<String> {
    let (metadata, encoded) = icon.split_once(',')?;
    let mime_type = metadata
        .strip_prefix("data:")?
        .strip_suffix(";base64")?;
    if !mime_type.starts_with("image/") || mime_type == "image/svg+xml" {
        return None;
    }
    let bytes = STANDARD.decode(encoded).ok()?;
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let source_format = reader.format();
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().ok()?;
    if source_format == Some(image::ImageFormat::WebP)
        && decoded.width() <= MAX_ICON_EDGE
        && decoded.height() <= MAX_ICON_EDGE
    {
        return None;
    }
    let resized = decoded.thumbnail(MAX_ICON_EDGE, MAX_ICON_EDGE).into_rgba8();
    let mut webp = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut webp)
        .write_image(
            resized.as_raw(),
            resized.width(),
            resized.height(),
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(format!("data:image/webp;base64,{}", STANDARD.encode(webp)))
}

#[derive(Clone, Serialize, Deserialize)]
struct App {
    id: String,
    name: String,
    address: String,
    url: Option<String>,
    icon: Option<String>,
    #[serde(default)]
    icon_revision: String,
    public: bool,
    order: usize,
}

#[derive(Clone, Deserialize)]
struct PasswordInput {
    password: String,
    remember: bool,
    title: Option<String>,
}

#[derive(Clone, Deserialize)]
struct AppInput {
    name: String,
    address: String,
    url: Option<String>,
    icon: Option<String>,
    #[serde(default)]
    remove_icon: bool,
    public: bool,
    order: usize,
}

#[derive(Clone, Deserialize)]
struct SettingsInput {
    background: Option<String>,
    current_password: Option<String>,
    new_password: Option<String>,
    title: Option<String>,
    dns_primary: Option<String>,
    dns_fallback: Option<String>,
}

#[derive(Deserialize)]
struct BackgroundChunk {
    id: Option<String>,
    data: String,
}

#[derive(Deserialize)]
struct StateQuery {
    admin: Option<bool>,
}

#[derive(Deserialize)]
struct NavigateQuery {
    admin: Option<bool>,
}

#[derive(Deserialize)]
struct IconQuery {
    admin: Option<bool>,
    rev: Option<String>,
}

#[derive(Clone)]
struct AppState {
    config: Arc<RwLock<Config>>,
    file: Arc<PathBuf>,
    sessions: Arc<RwLock<HashMap<String, bool>>>,
}

async fn save(s: &AppState) {
    if let Ok(data) = serde_json::to_vec_pretty(&*s.config.read().await) {
        let _ = tokio::fs::write(&*s.file, data).await;
    }
}

fn session_token(headers: &HeaderMap) -> &str {
    headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|c| {
            c.split(';')
                .find_map(|p| p.trim().strip_prefix("homehub_session="))
        })
        .unwrap_or("")
}

async fn is_admin(headers: &HeaderMap, s: &AppState) -> bool {
    s.sessions.read().await.contains_key(session_token(headers))
}

async fn public_config(
    State(s): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StateQuery>,
) -> Response {
    let c = s.config.read().await;
    let admin = query.admin.unwrap_or(false) && is_admin(&headers, &s).await;
    let apps: Vec<serde_json::Value> = c
        .apps
        .iter()
        .filter(|a| admin || a.public)
        .map(|app| {
            serde_json::json!({
                "id": app.id,
                "name": app.name,
                "address": app.address,
                "url": app.url,
                "icon_url": app.icon.as_ref().map(|_| format!("/api/apps/{}/icon?rev={}{}", app.id, app.icon_revision, if admin { "&admin=true" } else { "" })),
                "public": app.public,
                "order": app.order
            })
        })
        .collect();
    let mut response = Json(serde_json::json!({
        "setup": c.password_hash.is_none(),
        "admin": admin,
        "apps": apps,
        "background": c.background.as_ref().map(|_| "/api/background"),
        "title": c.title,
        "dns_primary": if admin { c.dns_primary } else { None },
        "dns_fallback": if admin { c.dns_fallback } else { None },
        "version": VERSION
    }))
    .into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn app_icon(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<IconQuery>,
) -> Response {
    let allow_private = query.admin.unwrap_or(false) && is_admin(&headers, &s).await;
    let config = s.config.read().await;
    let Some(app) = config.apps.iter().find(|app| app.id == id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !app.public && !allow_private {
        return StatusCode::NOT_FOUND.into_response();
    }
    if query.rev.as_deref() != Some(app.icon_revision.as_str()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(icon) = app.icon.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some((metadata, encoded)) = icon.split_once(',') else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(content_type) = metadata
        .strip_prefix("data:")
        .and_then(|value| value.strip_suffix(";base64"))
        .filter(|value| value.starts_with("image/"))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(content_type) = HeaderValue::from_str(content_type) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    response
        .headers_mut()
        .insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, max-age=31536000, immutable"),
        );
    response
}

fn background_path(file: &std::path::Path, id: Uuid) -> PathBuf {
    file.with_file_name(format!("homehub-background-{id}.bin"))
}

async fn background_chunk(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BackgroundChunk>,
) -> Response {
    if !is_admin(&headers, &s).await {
        return denied();
    }
    let bytes = match STANDARD.decode(body.data) {
        Ok(bytes) => bytes,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let (id, first) = match body.id {
        Some(id) => match Uuid::parse_str(&id) {
            Ok(id) => (id, false),
            Err(_) => return StatusCode::BAD_REQUEST.into_response(),
        },
        None => (Uuid::new_v4(), true),
    };
    let path = background_path(&s.file, id);
    let mut options = tokio::fs::OpenOptions::new();
    if first {
        options.write(true).create_new(true);
    } else {
        options.append(true);
    }
    let mut file = match options.open(path).await {
        Ok(file) => file,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if file.write_all(&bytes).await.is_err() || file.flush().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    Json(serde_json::json!({ "id": id.to_string() })).into_response()
}

async fn background_image(State(s): State<AppState>) -> Response {
    let background = s.config.read().await.background.clone();
    let Some(background) = background.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some((id, content_type)) = background.strip_prefix("file:").and_then(|v| v.split_once(':')) {
        let Ok(id) = Uuid::parse_str(id) else { return StatusCode::NOT_FOUND.into_response() };
        let Ok(content_type) = HeaderValue::from_str(content_type) else { return StatusCode::NOT_FOUND.into_response() };
        let Ok(file) = tokio::fs::File::open(background_path(&s.file, id)).await else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
        response.headers_mut().insert(header::CONTENT_TYPE, content_type);
        response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return response;
    }
    let Some((metadata, encoded)) = background.split_once(',') else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(content_type) = metadata
        .strip_prefix("data:")
        .and_then(|value| value.strip_suffix(";base64"))
        .filter(|value| value.starts_with("image/"))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(content_type) = HeaderValue::from_str(content_type) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn login(State(s): State<AppState>, Json(body): Json<PasswordInput>) -> Response {
    let mut c = s.config.write().await;
    if c.password_hash.is_none() {
        if body.password.trim().len() < 10 {
            return (
                StatusCode::BAD_REQUEST,
                "Das Passwort muss mindestens 10 Zeichen lang sein.",
            )
                .into_response();
        }
        c.password_hash = Some(
            Argon2::default()
                .hash_password(
                    body.password.as_bytes(),
                    &SaltString::generate(&mut OsRng),
                )
                .unwrap()
                .to_string(),
        );
        c.title = body
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .unwrap_or_else(default_title);
        if c.title.chars().count() > 80 {
            c.title = c.title.chars().take(80).collect();
        }
        drop(c);
        save(&s).await;
    } else {
        let hash = c.password_hash.as_ref().unwrap();
        if PasswordHash::new(hash)
            .ok()
            .and_then(|h| Argon2::default().verify_password(body.password.as_bytes(), &h).ok())
            .is_none()
        {
            return (StatusCode::UNAUTHORIZED, "Passwort stimmt nicht.").into_response();
        }
    }

    let token: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(48)
        .map(char::from)
        .collect();
    s.sessions.write().await.insert(token.clone(), true);
    let mut response = Json(serde_json::json!({ "ok": true })).into_response();
    let age = if body.remember {
        "; Max-Age=2592000"
    } else {
        ""
    };
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&format!(
            "homehub_session={token}; Path=/; HttpOnly; SameSite=Lax{age}"
        ))
        .unwrap(),
    );
    response
}

async fn logout(State(s): State<AppState>, headers: HeaderMap) -> Response {
    s.sessions.write().await.remove(session_token(&headers));
    let mut response = Json(serde_json::json!({ "ok": true })).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_static(
            "homehub_session=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax",
        ),
    );
    response
}

fn safe_http_url(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    (value.starts_with("http://") || value.starts_with("https://"))
        && !value.chars().any(char::is_whitespace)
}

fn denied() -> Response {
    (StatusCode::UNAUTHORIZED, "Admin-Anmeldung erforderlich.").into_response()
}

async fn add_app(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AppInput>,
) -> Response {
    if !is_admin(&headers, &s).await {
        return denied();
    }
    if body.name.trim().is_empty()
        || body.address.trim().is_empty()
        || !safe_http_url(&body.address)
        || body
            .url
            .as_deref()
            .is_some_and(|url| !url.trim().is_empty() && !safe_http_url(url))
    {
        return (
            StatusCode::BAD_REQUEST,
            "Name und gültige HTTP- oder HTTPS-Adressen sind erforderlich.",
        )
            .into_response();
    }
    if body
        .icon
        .as_ref()
        .is_some_and(|icon| icon.len() > (MAX_ICON * 4 / 3 + 1024))
    {
        return (StatusCode::PAYLOAD_TOO_LARGE, "Icon ist größer als 5 MB.").into_response();
    }
    let mut c = s.config.write().await;
    c.apps.push(App {
        id: Uuid::new_v4().to_string(),
        name: body.name.trim().to_string(),
        address: body.address.trim().to_string(),
        url: body.url.filter(|url| !url.trim().is_empty()),
        icon: body
            .icon
            .as_deref()
            .map(|icon| optimized_icon(icon).unwrap_or_else(|| icon.to_string())),
        icon_revision: if body.icon.is_some() {
            Uuid::new_v4().to_string()
        } else {
            String::new()
        },
        public: body.public,
        order: body.order,
    });
    drop(c);
    save(&s).await;
    (StatusCode::CREATED, Json(serde_json::json!({ "ok": true }))).into_response()
}

async fn edit_app(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<AppInput>,
) -> Response {
    if !is_admin(&headers, &s).await {
        return denied();
    }
    if body.name.trim().is_empty()
        || body.address.trim().is_empty()
        || !safe_http_url(&body.address)
        || body
            .url
            .as_deref()
            .is_some_and(|url| !url.trim().is_empty() && !safe_http_url(url))
    {
        return (
            StatusCode::BAD_REQUEST,
            "Name und gültige HTTP- oder HTTPS-Adressen sind erforderlich.",
        )
            .into_response();
    }
    if body
        .icon
        .as_ref()
        .is_some_and(|icon| icon.len() > (MAX_ICON * 4 / 3 + 1024))
    {
        return (StatusCode::PAYLOAD_TOO_LARGE, "Icon ist größer als 5 MB.").into_response();
    }
    let mut c = s.config.write().await;
    if let Some(app) = c.apps.iter_mut().find(|app| app.id == id) {
        app.name = body.name.trim().to_string();
        app.address = body.address.trim().to_string();
        app.url = body.url.filter(|url| !url.trim().is_empty());
        if body.icon.is_some() {
            app.icon = body
                .icon
                .as_deref()
                .map(|icon| optimized_icon(icon).unwrap_or_else(|| icon.to_string()));
            app.icon_revision = Uuid::new_v4().to_string();
        } else if body.remove_icon {
            app.icon = None;
            app.icon_revision = Uuid::new_v4().to_string();
        }
        app.public = body.public;
        app.order = body.order;
    } else {
        return StatusCode::NOT_FOUND.into_response();
    }
    drop(c);
    save(&s).await;
    StatusCode::NO_CONTENT.into_response()
}

async fn remove_app(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if !is_admin(&headers, &s).await {
        return denied();
    }
    s.config.write().await.apps.retain(|app| app.id != id);
    save(&s).await;
    StatusCode::NO_CONTENT.into_response()
}

async fn settings(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SettingsInput>,
) -> Response {
    if !is_admin(&headers, &s).await {
        return denied();
    }
    let mut c = s.config.write().await;
    let parse_dns = |value: &str| -> Result<Option<IpAddr>, std::net::AddrParseError> {
        let value = value.trim();
        if value.is_empty() { Ok(None) } else { value.parse().map(Some) }
    };
    let primary = match body.dns_primary.as_deref().map(parse_dns).transpose() {
        Ok(value) => value.unwrap_or(c.dns_primary),
        Err(_) => return (StatusCode::BAD_REQUEST, "Bitte eine gültige IP für den primären DNS-Server eingeben.").into_response(),
    };
    let fallback = match body.dns_fallback.as_deref().map(parse_dns).transpose() {
        Ok(value) => value.unwrap_or(c.dns_fallback),
        Err(_) => return (StatusCode::BAD_REQUEST, "Bitte eine gültige IP für den DNS-Fallback eingeben.").into_response(),
    };
    if primary.is_none() && fallback.is_some() {
        return (StatusCode::BAD_REQUEST, "Für den DNS-Fallback ist ein primärer DNS-Server erforderlich.").into_response();
    }
    if let Some(ref new_password) = body.new_password {
        if new_password.len() < 10 {
            return (
                StatusCode::BAD_REQUEST,
                "Neues Passwort muss mindestens 10 Zeichen lang sein.",
            )
                .into_response();
        }
        let old_hash = c.password_hash.as_ref().and_then(|hash| PasswordHash::new(hash).ok());
        if old_hash
            .as_ref()
            .and_then(|hash| {
                Argon2::default()
                    .verify_password(body.current_password.as_deref().unwrap_or("").as_bytes(), hash)
                    .ok()
            })
            .is_none()
        {
            return (StatusCode::UNAUTHORIZED, "Aktuelles Passwort stimmt nicht.").into_response();
        }
    }
    if let Some(background) = body.background {
        c.background = if background.is_empty() {
            None
        } else {
            Some(background)
        };
    }
    if let Some(title) = body.title {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 80 {
            return (
                StatusCode::BAD_REQUEST,
                "Der Titel muss zwischen 1 und 80 Zeichen lang sein.",
            )
                .into_response();
        }
        c.title = title.to_string();
    }
    if let Some(new_password) = body.new_password {
        c.password_hash = Some(
            Argon2::default()
                .hash_password(
                    new_password.as_bytes(),
                    &SaltString::generate(&mut OsRng),
                )
                .unwrap()
                .to_string(),
        );
    }
    c.dns_primary = primary;
    c.dns_fallback = fallback;
    drop(c);
    save(&s).await;
    StatusCode::NO_CONTENT.into_response()
}

async fn reorder(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(ids): Json<Vec<String>>,
) -> Response {
    if !is_admin(&headers, &s).await {
        return denied();
    }
    let mut c = s.config.write().await;
    for (index, id) in ids.iter().enumerate() {
        if let Some(app) = c.apps.iter_mut().find(|app| &app.id == id) {
            app.order = index;
        }
    }
    drop(c);
    save(&s).await;
    StatusCode::NO_CONTENT.into_response()
}

// Resolve each hostname with the configured server first, then the optional fallback.
struct HomeDns {
    servers: Vec<TokioAsyncResolver>,
}

impl HomeDns {
    fn new(servers: impl Iterator<Item = IpAddr>) -> Self {
        let servers = servers.map(|ip| {
            let nameservers = NameServerConfigGroup::from_ips_clear(&[ip], 53, true);
            let config = ResolverConfig::from_parts(None, vec![], nameservers);
            let mut options = ResolverOpts::default();
            options.timeout = Duration::from_secs(2);
            options.attempts = 1;
            options.ip_strategy = LookupIpStrategy::Ipv4AndIpv6;
            TokioAsyncResolver::tokio(config, options)
        }).collect();
        Self { servers }
    }
}

impl HomeDns {
    async fn resolves(&self, name: &str) -> bool {
        for server in &self.servers {
            if let Ok(ips) = server.lookup_ip(name).await {
                if ips.iter().next().is_some() {
                    return true;
                }
            }
        }
        false
    }
}

async fn navigate(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<NavigateQuery>,
) -> Response {
    let allow_private = query.admin.unwrap_or(false) && is_admin(&headers, &s).await;
    let app = {
        let config = s.config.read().await;
        let Some(app) = config.apps.iter().find(|app| app.id == id) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if !app.public && !allow_private {
            return StatusCode::NOT_FOUND.into_response();
        }
        (app.url.clone(), app.address.clone(), config.dns_primary, config.dns_fallback)
    };
    let (url, address, dns_primary, dns_fallback) = app;
    // Keep existing proxy URLs working until their links are edited.
    let destination = url.filter(|url| !url.trim().is_empty()).unwrap_or(address);
    if let Some(primary) = dns_primary {
        if let Ok(parsed) = reqwest::Url::parse(&destination) {
            if let Some(host) = parsed.host_str() {
                if host.parse::<IpAddr>().is_err() {
                    let dns = HomeDns::new(std::iter::once(primary).chain(dns_fallback));
                    if !dns.resolves(host).await {
                        return (StatusCode::BAD_GATEWAY, "Der Name dieser Adresse konnte über die eingestellten DNS-Server nicht aufgelöst werden.").into_response();
                    }
                }
            }
        }
    }
    Redirect::temporary(&destination).into_response()
}

async fn index() -> Html<String> {
    Html(include_str!("../public/index.html").replace("__VERSION__", VERSION))
}

#[tokio::main]
async fn main() {
    let file = PathBuf::from(
        std::env::var("HOMEHUB_DATA").unwrap_or_else(|_| "/data/homehub.json".into()),
    );
    if let Some(parent) = file.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }
    let mut config: Config = tokio::fs::read(&file)
        .await
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default();
    let mut migrated_icons = false;
    for app in &mut config.apps {
        if let Some(icon) = app.icon.clone() {
            if let Some(optimized) = optimized_icon(&icon) {
                if optimized != icon {
                    app.icon = Some(optimized);
                    app.icon_revision = Uuid::new_v4().to_string();
                    migrated_icons = true;
                }
            }
            if app.icon_revision.is_empty() {
                app.icon_revision = Uuid::new_v4().to_string();
                migrated_icons = true;
            }
        }
    }
    if migrated_icons {
        if let Ok(data) = serde_json::to_vec_pretty(&config) {
            let _ = tokio::fs::write(&file, data).await;
        }
    }
    let state = AppState {
        config: Arc::new(RwLock::new(config)),
        file: Arc::new(file),
        sessions: Arc::new(RwLock::new(HashMap::new())),
    };
    let app = Router::new()
        .route("/", get(index))
        .route("/admin", get(index))
        .route("/admin/", get(index))
        .route("/api/state", get(public_config))
        .route("/api/background", get(background_image))
        .route("/api/background/chunks", post(background_chunk))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/apps", post(add_app))
        .route("/api/apps/reorder", put(reorder))
        .route("/api/apps/:id", put(edit_app).delete(remove_app))
        .route("/api/apps/:id/icon", get(app_icon))
        .route("/api/settings", put(settings))
        .route("/go/:id", get(navigate))
        .fallback_service(ServeDir::new("/app/public").append_index_html_on_directories(true))
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(state);
    let address: SocketAddr = std::env::var("BIND_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:8080".into())
        .parse()
        .unwrap();
    println!("HomeHub {VERSION} listening on {address}");
    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
