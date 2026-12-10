use actix_files::{Files, NamedFile};
use actix_session::{
    config::PersistentSession, storage::CookieSessionStore, Session, SessionMiddleware,
};
use actix_web::{
    cookie::{time::Duration as CookieDuration, Key, SameSite},
    delete, get,
    http::header,
    middleware, post, put,
    web::{Data, Json, Path, Query},
    App, HttpRequest, HttpResponse, HttpServer, Responder,
};
use anyhow::{Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use rand::{rngs::OsRng, RngCore};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};
use std::{env, fs, io::ErrorKind, net::SocketAddr, str::FromStr, time::Duration};
use subtle::ConstantTimeEq;
use tokio::{sync::RwLock, time::Instant};
use url::Url;

const SESSION_USER_ID: &str = "discord_user_id";
const SESSION_OAUTH_STATE: &str = "discord_oauth_state";
const OAUTH_STATE_TTL_SECONDS: i64 = 600;
const MAX_PENDING_OAUTH_STATES: usize = 5;
const TWITCH_STREAMS_PER_PAGE: usize = 100;
const MAX_TWITCH_STREAM_PAGES: usize = 5;
const DISCORD_MEMBERS_PER_PAGE: usize = 1_000;
const MAX_DISCORD_MEMBER_PAGES: usize = 10;
const DISCORD_MEMBERS_CACHE_SECONDS: u64 = 300;
const DISCORD_LEADER_ROLE_ID: &str = "1577100415651029213";

#[derive(Clone, Copy)]
struct SiteCopyDefinition {
    key: &'static str,
    label: &'static str,
    default_value: &'static str,
    multiline: bool,
}

const SITE_COPY: &[SiteCopyDefinition] = &[
    SiteCopyDefinition { key: "site.title", label: "Título del sitio", default_value: "King of the Kings — Clan de Lineage II", multiline: false },
    SiteCopyDefinition { key: "site.description", label: "Descripción SEO", default_value: "King of the Kings, clan de Lineage II: asedios, raids y PvP en equipo. Forja tu leyenda junto a nosotros.", multiline: true },
    SiteCopyDefinition { key: "announcement.brand", label: "Marca de la franja", default_value: "KING OF THE KINGS", multiline: false },
    SiteCopyDefinition { key: "announcement.game", label: "Juego de la franja", default_value: "/ LINEAGE II", multiline: false },
    SiteCopyDefinition { key: "announcement.status", label: "Estado de reclutamiento", default_value: "Reclutamiento abierto", multiline: false },
    SiteCopyDefinition { key: "announcement.link", label: "Enlace de la franja", default_value: "Forja tu leyenda", multiline: false },
    SiteCopyDefinition { key: "nav.brand", label: "Marca del menú", default_value: "KING OF THE KINGS", multiline: false },
    SiteCopyDefinition { key: "nav.suffix", label: "Sufijo de la marca", default_value: "/ CLAN", multiline: false },
    SiteCopyDefinition { key: "nav.home", label: "Navegación: inicio", default_value: "Inicio", multiline: false },
    SiteCopyDefinition { key: "nav.clan", label: "Navegación: clan", default_value: "El clan", multiline: false },
    SiteCopyDefinition { key: "nav.members", label: "Navegación: miembros", default_value: "Miembros", multiline: false },
    SiteCopyDefinition { key: "nav.streamers", label: "Navegación: streamers", default_value: "Streamers", multiline: false },
    SiteCopyDefinition { key: "nav.join", label: "Navegación: unirse", default_value: "Unirme", multiline: false },
    SiteCopyDefinition { key: "nav.login", label: "Navegación: login Discord", default_value: "Discord", multiline: false },
    SiteCopyDefinition { key: "nav.logout", label: "Navegación: cerrar sesión", default_value: "Salir", multiline: false },
    SiteCopyDefinition { key: "hero.eyebrow", label: "Hero: línea superior", default_value: "Lineage II · [Nombre del servidor] · Reclutando", multiline: false },
    SiteCopyDefinition { key: "hero.title_1", label: "Hero: título línea 1", default_value: "Forja tu", multiline: false },
    SiteCopyDefinition { key: "hero.title_2", label: "Hero: título línea 2", default_value: "leyenda", multiline: false },
    SiteCopyDefinition { key: "hero.title_3", label: "Hero: título línea 3", default_value: "King of the", multiline: false },
    SiteCopyDefinition { key: "hero.title_4", label: "Hero: título línea 4", default_value: "Kings.", multiline: false },
    SiteCopyDefinition { key: "hero.description", label: "Hero: descripción", default_value: "En King of the Kings nadie conquista solo. Súmate a un clan que vive por los asedios, las raids y las victorias que se ganan en equipo.", multiline: true },
    SiteCopyDefinition { key: "hero.cta", label: "Hero: botón", default_value: "Busca tu lugar", multiline: false },
    SiteCopyDefinition { key: "hero.art_label", label: "Hero: etiqueta de arte", default_value: "King of the Kings · Unidos vencemos", multiline: false },
    SiteCopyDefinition { key: "ticker.sieges", label: "Cinta: asedios", default_value: "Asedios", multiline: false },
    SiteCopyDefinition { key: "ticker.raids", label: "Cinta: raids", default_value: "Raids épicas", multiline: false },
    SiteCopyDefinition { key: "ticker.pvp", label: "Cinta: PvP", default_value: "PvP en equipo", multiline: false },
    SiteCopyDefinition { key: "clan.kicker", label: "Clan: etiqueta", default_value: "01 / Espíritu de clan", multiline: false },
    SiteCopyDefinition { key: "clan.title_1", label: "Clan: título línea 1", default_value: "No luchamos por el drop.", multiline: false },
    SiteCopyDefinition { key: "clan.title_2", label: "Clan: título línea 2", default_value: "Luchamos juntos.", multiline: false },
    SiteCopyDefinition { key: "activities.title_1", label: "Actividades: título línea 1", default_value: "En el", multiline: false },
    SiteCopyDefinition { key: "activities.title_2", label: "Actividades: título línea 2", default_value: "campo", multiline: false },
    SiteCopyDefinition { key: "activities.description", label: "Actividades: introducción", default_value: "Entra por la aventura. Quédate por el equipo. Estas son las batallas que nos reúnen.", multiline: true },
    SiteCopyDefinition { key: "activity.siege.title_1", label: "Asedios: título línea 1", default_value: "Asedios", multiline: false },
    SiteCopyDefinition { key: "activity.siege.title_2", label: "Asedios: título línea 2", default_value: "sin miedo", multiline: false },
    SiteCopyDefinition { key: "activity.siege.description", label: "Asedios: descripción", default_value: "Organización, estrategia y coordinación para pelear cada castillo como un solo clan.", multiline: true },
    SiteCopyDefinition { key: "activity.raid.title_1", label: "Raids: título línea 1", default_value: "Raids", multiline: false },
    SiteCopyDefinition { key: "activity.raid.title_2", label: "Raids: título línea 2", default_value: "épicas", multiline: false },
    SiteCopyDefinition { key: "activity.raid.description", label: "Raids: descripción", default_value: "Preparamos el grupo, estudiamos al boss y vamos por ese loot que se recuerda.", multiline: true },
    SiteCopyDefinition { key: "activity.pvp.title_1", label: "PvP: título línea 1", default_value: "PvP", multiline: false },
    SiteCopyDefinition { key: "activity.pvp.title_2", label: "PvP: título línea 2", default_value: "en equipo", multiline: false },
    SiteCopyDefinition { key: "activity.pvp.description", label: "PvP: descripción", default_value: "Duelo, open world o batalla masiva: nos cubrimos la espalda dentro y fuera del campo.", multiline: true },
    SiteCopyDefinition { key: "members.kicker", label: "Miembros: etiqueta", default_value: "03 / Fuerza del clan", multiline: false },
    SiteCopyDefinition { key: "members.title", label: "Miembros: título", default_value: "La hermandad del reino.", multiline: false },
    SiteCopyDefinition { key: "members.description", label: "Miembros: introducción", default_value: "El roster activo mostrará a quienes llevan el rol Lineage2 en nuestro Discord.", multiline: true },
    SiteCopyDefinition { key: "members.empty_title", label: "Miembros: título de estado vacío", default_value: "La lista de miembros estará disponible pronto.", multiline: false },
    SiteCopyDefinition { key: "members.empty", label: "Miembros: estado vacío", default_value: "La sincronización con el rol Lineage2 todavía no está conectada.", multiline: false },
    SiteCopyDefinition { key: "members.none_title", label: "Miembros: título sin integrantes", default_value: "No hay integrantes para mostrar.", multiline: false },
    SiteCopyDefinition { key: "members.none", label: "Miembros: sin integrantes", default_value: "No se encontraron usuarios con el rol Lineage2 en el servidor.", multiline: false },
    SiteCopyDefinition { key: "official_streamers.kicker", label: "Streamers: etiqueta", default_value: "Voces del clan", multiline: false },
    SiteCopyDefinition { key: "official_streamers.title", label: "Streamers: título", default_value: "En vivo. En equipo.", multiline: false },
    SiteCopyDefinition { key: "official_streamers.empty", label: "Streamers: estado vacío", default_value: "Pronto presentaremos a los streamers oficiales del clan.", multiline: false },
    SiteCopyDefinition { key: "streamers.title", label: "Directos: título", default_value: "En directo", multiline: false },
    SiteCopyDefinition { key: "streamers.description", label: "Directos: introducción", default_value: "Canales en vivo de Twitch que coinciden con las etiquetas o palabras clave configuradas para el clan.", multiline: true },
    SiteCopyDefinition { key: "streamers.empty", label: "Directos: estado vacío", default_value: "No hay directos que coincidan con los filtros de Twitch configurados.", multiline: false },
    SiteCopyDefinition { key: "recruitment.kicker", label: "Reclutamiento: etiqueta", default_value: "02 / Reclutamiento abierto", multiline: false },
    SiteCopyDefinition { key: "recruitment.title_1", label: "Reclutamiento: título línea 1", default_value: "Tu próxima", multiline: false },
    SiteCopyDefinition { key: "recruitment.title_2", label: "Reclutamiento: título línea 2", default_value: "gran", multiline: false },
    SiteCopyDefinition { key: "recruitment.highlight", label: "Reclutamiento: palabra destacada", default_value: "victoria", multiline: false },
    SiteCopyDefinition { key: "recruitment.title_3", label: "Reclutamiento: título línea 3", default_value: "empieza aquí.", multiline: false },
    SiteCopyDefinition { key: "recruitment.description", label: "Reclutamiento: descripción", default_value: "¿Listo para luchar en equipo? Escríbenos por Discord: [enlace de invitación]", multiline: true },
    SiteCopyDefinition { key: "recruitment.cta", label: "Reclutamiento: botón", default_value: "Solicitar ingreso", multiline: false },
    SiteCopyDefinition { key: "footer.copyright", label: "Pie: copyright", default_value: "© 2026 KING OF THE KINGS — Lineage II.", multiline: false },
    SiteCopyDefinition { key: "footer.tagline", label: "Pie: lema", default_value: "Enemigos enfrente. Hermanos al lado.", multiline: false },
];

#[derive(Clone)]
struct Config {
    host: String,
    port: u16,
    site_origin: String,
    database_url: String,
    session_key: String,
    discord_client_id: Option<String>,
    discord_client_secret: Option<String>,
    discord_redirect_uri: String,
    discord_bot_token: Option<String>,
    discord_guild_id: Option<String>,
    discord_member_role_id: Option<String>,
    twitch_client_id: Option<String>,
    twitch_client_secret: Option<String>,
    twitch_channels: Vec<String>,
    admin_discord_ids: Vec<String>,
}

impl Config {
    fn from_env() -> Result<Self> {
        let site_origin = env::var("SITE_ORIGIN")
            .unwrap_or_else(|_| "http://localhost:8080".to_owned())
            .trim_end_matches('/')
            .to_owned();
        let parsed_origin = Url::parse(&site_origin).context("SITE_ORIGIN no es una URL válida")?;
        anyhow::ensure!(
            matches!(parsed_origin.scheme(), "http" | "https")
                && parsed_origin.host_str().is_some(),
            "SITE_ORIGIN debe usar http o https y tener un host"
        );

        let discord_redirect_uri = env::var("DISCORD_REDIRECT_URI")
            .unwrap_or_else(|_| format!("{site_origin}/auth/discord/callback"));
        let parsed_redirect = Url::parse(&discord_redirect_uri)
            .context("DISCORD_REDIRECT_URI no es una URL válida")?;
        anyhow::ensure!(
            matches!(parsed_redirect.scheme(), "http" | "https"),
            "DISCORD_REDIRECT_URI debe usar http o https"
        );

        let twitch_channels = env::var("TWITCH_CHANNELS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|channel| !channel.is_empty())
            .map(str::to_ascii_lowercase)
            .collect::<Vec<_>>();
        let admin_discord_ids = env::var("ADMIN_DISCORD_IDS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();

        anyhow::ensure!(
            twitch_channels.len() <= 100
                && twitch_channels
                    .iter()
                    .all(|channel| is_valid_twitch_login(channel)),
            "TWITCH_CHANNELS debe contener hasta 100 nombres de canal válidos"
        );
        anyhow::ensure!(
            admin_discord_ids.len() <= 50
                && admin_discord_ids.iter().all(|id| is_valid_discord_id(id)),
            "ADMIN_DISCORD_IDS debe contener hasta 50 IDs de usuario Discord válidos"
        );
        let discord_guild_id = non_empty_env("DISCORD_GUILD_ID");
        let discord_member_role_id = non_empty_env("DISCORD_MEMBER_ROLE_ID");
        let discord_bot_token =
            non_empty_env("DISCORD_BOT_TOKEN").map(|token| token.trim().to_owned());
        anyhow::ensure!(
            discord_bot_token.as_deref().map_or(true, |token| {
                token.len() <= 512
                    && token
                        .bytes()
                        .all(|byte| byte.is_ascii_graphic() && byte != b'"')
            }),
            "DISCORD_BOT_TOKEN no tiene un formato válido"
        );
        anyhow::ensure!(
            discord_guild_id
                .as_deref()
                .map_or(true, is_valid_discord_id),
            "DISCORD_GUILD_ID debe ser un ID numérico válido de Discord"
        );
        anyhow::ensure!(
            discord_member_role_id
                .as_deref()
                .map_or(true, is_valid_discord_id),
            "DISCORD_MEMBER_ROLE_ID debe ser un ID numérico válido de Discord"
        );

        Ok(Self {
            host: env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_owned()),
            port: env::var("PORT")
                .unwrap_or_else(|_| "8080".to_owned())
                .parse()
                .context("PORT debe ser un número válido")?,
            site_origin,
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite://data/king-of-the-kings.db?mode=rwc".to_owned()),
            session_key: env::var("SESSION_KEY").context("Falta SESSION_KEY en el entorno")?,
            discord_client_id: non_empty_env("DISCORD_CLIENT_ID"),
            discord_client_secret: non_empty_env("DISCORD_CLIENT_SECRET"),
            discord_redirect_uri,
            discord_bot_token,
            discord_guild_id,
            discord_member_role_id,
            twitch_client_id: non_empty_env("TWITCH_CLIENT_ID"),
            twitch_client_secret: non_empty_env("TWITCH_CLIENT_SECRET"),
            twitch_channels,
            admin_discord_ids,
        })
    }

    fn discord_is_configured(&self) -> bool {
        self.discord_client_id.is_some() && self.discord_client_secret.is_some()
    }

    fn discord_members_are_configured(&self) -> bool {
        self.discord_bot_token.is_some()
            && self.discord_guild_id.is_some()
            && self.discord_member_role_id.is_some()
    }

    fn twitch_is_configured(&self) -> bool {
        self.twitch_client_id.is_some() && self.twitch_client_secret.is_some()
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn is_valid_twitch_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 25
        && login
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn is_valid_discord_id(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

struct AppState {
    config: Config,
    database: SqlitePool,
    http: Client,
    twitch_token: RwLock<Option<CachedToken>>,
    streamers: RwLock<Option<CachedStreamers>>,
    discord_members: RwLock<Option<CachedDiscordMembers>>,
}

struct CachedToken {
    value: String,
    expires_at: Instant,
}

#[derive(Clone, Serialize)]
struct StreamerResponse {
    updated_at: String,
    category: Option<String>,
    scanned_count: usize,
    filters_configured: bool,
    channels: Vec<Streamer>,
}

struct CachedStreamers {
    response: StreamerResponse,
    expires_at: Instant,
}

#[derive(Clone, Serialize)]
struct DiscordMembersResponse {
    updated_at: String,
    members: Vec<PublicDiscordMember>,
}

struct CachedDiscordMembers {
    response: DiscordMembersResponse,
    expires_at: Instant,
}

#[derive(Clone, Serialize)]
struct PublicDiscordMember {
    display_name: String,
    avatar_url: Option<String>,
    roles: Vec<PublicDiscordRole>,
}

#[derive(Clone, Serialize)]
struct PublicDiscordRole {
    id: String,
    name: String,
    color: String,
    is_leader: bool,
}

#[derive(Deserialize)]
struct DiscordGuildRole {
    id: String,
    name: String,
    position: i64,
    color: u32,
}

#[derive(Deserialize)]
struct DiscordGuildMember {
    user: DiscordGuildMemberUser,
    #[serde(default)]
    roles: Vec<String>,
    nick: Option<String>,
}

#[derive(Deserialize)]
struct DiscordGuildMemberUser {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
    #[serde(default)]
    bot: bool,
}

#[derive(Clone, Serialize)]
struct Streamer {
    id: String,
    login: String,
    display_name: String,
    avatar_url: Option<String>,
    tagline: String,
    is_live: bool,
    viewer_count: u64,
    title: String,
    game_name: String,
    tags: Vec<String>,
    not_found: bool,
}

#[derive(Clone, Serialize, sqlx::FromRow)]
struct OfficialStreamer {
    id: i64,
    login: String,
    display_name: String,
    tagline: String,
    sort_order: i64,
}

#[derive(Deserialize)]
struct StreamerInput {
    login: String,
    display_name: String,
    tagline: String,
}

#[derive(Clone, Deserialize)]
struct CurrentServerInput {
    name: String,
    url: String,
}

#[derive(Clone, Serialize, sqlx::FromRow)]
struct CurrentServer {
    name: String,
    url: String,
    started_at: String,
}

#[derive(Clone, Serialize, sqlx::FromRow)]
struct ServerHistoryEntry {
    id: i64,
    name: String,
    url: String,
    started_at: String,
    ended_at: String,
}

#[derive(Serialize)]
struct PublicServerState {
    current: Option<CurrentServer>,
    history: Vec<ServerHistoryEntry>,
}

#[derive(Serialize)]
struct AdminServerState {
    current: Option<CurrentServer>,
    history_count: i64,
}

#[derive(Deserialize)]
struct SiteCopyInput {
    value: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct TwitchSearchSettings {
    category: String,
    title_terms: Vec<String>,
    tag_terms: Vec<String>,
}

#[derive(Deserialize)]
struct TwitchSearchSettingsInput {
    category: String,
    title_terms: String,
    tag_terms: String,
}

#[derive(Serialize)]
struct AdminSiteCopyField {
    key: &'static str,
    label: &'static str,
    value: String,
    multiline: bool,
}

#[derive(Deserialize)]
struct HelixResponse<T> {
    data: Vec<T>,
    #[serde(default)]
    pagination: Option<HelixPagination>,
}

#[derive(Deserialize)]
struct HelixPagination {
    cursor: Option<String>,
}

#[derive(Deserialize)]
struct TwitchTokenResponse {
    access_token: String,
    expires_in: u64,
}

#[derive(Deserialize)]
struct TwitchStream {
    id: String,
    user_id: String,
    user_login: String,
    user_name: String,
    viewer_count: u64,
    title: String,
    game_name: String,
    tags: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct TwitchCategory {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct TwitchUser {
    id: String,
    profile_image_url: Option<String>,
}

#[derive(Deserialize)]
struct DiscordTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
}

#[derive(Serialize)]
struct PublicUser {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Serialize)]
struct AuthResponse {
    authenticated: bool,
    is_admin: bool,
    user: Option<PublicUser>,
}

#[derive(Deserialize)]
struct DiscordCallback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

#[derive(Serialize)]
struct ApiError {
    error: &'static str,
}

#[get("/")]
async fn index() -> actix_web::Result<NamedFile> {
    Ok(NamedFile::open_async("./index.html").await?)
}

#[get("/health")]
async fn health() -> impl Responder {
    HttpResponse::Ok().json(serde_json::json!({ "status": "ok" }))
}

#[get("/auth/discord")]
async fn discord_login(state: Data<AppState>, session: Session) -> HttpResponse {
    let Some(client_id) = state.config.discord_client_id.as_deref() else {
        return HttpResponse::ServiceUnavailable().body("Discord OAuth no está configurado.");
    };

    let mut random_state = [0_u8; 32];
    OsRng.fill_bytes(&mut random_state);
    let oauth_state = URL_SAFE_NO_PAD.encode(random_state);
    let existing_states = match session.get::<String>(SESSION_OAUTH_STATE) {
        Ok(existing_states) => existing_states,
        Err(error) => {
            log::error!("No se pudieron leer los estados de Discord OAuth: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };
    let pending_states = store_pending_oauth_state(
        existing_states.as_deref(),
        &oauth_state,
        Utc::now().timestamp(),
    );
    if let Err(error) = session.insert(SESSION_OAUTH_STATE, pending_states) {
        log::error!("No se pudo guardar el estado de Discord OAuth: {error}");
        return HttpResponse::InternalServerError().finish();
    }

    let mut authorization_url = match Url::parse("https://discord.com/oauth2/authorize") {
        Ok(url) => url,
        Err(error) => {
            log::error!("No se pudo crear la URL de autorización de Discord: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };
    authorization_url
        .query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", &state.config.discord_redirect_uri)
        .append_pair("scope", "identify")
        .append_pair("state", &oauth_state);

    HttpResponse::Found()
        .append_header(("Location", authorization_url.to_string()))
        .finish()
}

fn store_pending_oauth_state(existing: Option<&str>, state: &str, now: i64) -> String {
    let mut pending = existing
        .unwrap_or_default()
        .split(',')
        .filter_map(|entry| {
            let (value, created_at) = entry.rsplit_once(':')?;
            let created_at = created_at.parse::<i64>().ok()?;
            let age = now.saturating_sub(created_at);
            (age <= OAUTH_STATE_TTL_SECONDS && age >= 0).then(|| (value.to_owned(), created_at))
        })
        .collect::<Vec<_>>();

    while pending.len() >= MAX_PENDING_OAUTH_STATES {
        pending.remove(0);
    }
    pending.push((state.to_owned(), now));
    pending
        .into_iter()
        .map(|(value, created_at)| format!("{value}:{created_at}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn consume_pending_oauth_state(pending: &str, candidate: &str, now: i64) -> (bool, String) {
    let mut matched = false;
    let mut remaining = Vec::new();

    for entry in pending.split(',') {
        let Some((state, created_at)) = entry.rsplit_once(':') else {
            continue;
        };
        let Ok(created_at) = created_at.parse::<i64>() else {
            continue;
        };
        let age = now.saturating_sub(created_at);
        if !(0..=OAUTH_STATE_TTL_SECONDS).contains(&age) {
            continue;
        }

        if bool::from(state.as_bytes().ct_eq(candidate.as_bytes())) {
            matched = true;
        } else {
            remaining.push(entry);
        }
    }

    (matched, remaining.join(","))
}

#[get("/auth/discord/callback")]
async fn discord_callback(
    query: Query<DiscordCallback>,
    state: Data<AppState>,
    session: Session,
) -> HttpResponse {
    if query.error.is_some() {
        return HttpResponse::BadRequest().body("Se canceló el inicio de sesión con Discord.");
    }

    let expected_state = match session.remove_as::<String>(SESSION_OAUTH_STATE) {
        Some(Ok(expected_state)) => expected_state,
        Some(Err(_)) => {
            return HttpResponse::BadRequest()
                .body("La sesión de Discord contiene un estado OAuth inválido.");
        }
        None => {
            return HttpResponse::BadRequest()
                .body("La sesión de Discord expiró. Inténtalo otra vez.")
        }
    };
    let Some(received_state) = query.state.as_deref() else {
        return HttpResponse::BadRequest().body("Falta el estado de Discord OAuth.");
    };
    let (state_matches, remaining_states) =
        consume_pending_oauth_state(&expected_state, received_state, Utc::now().timestamp());
    if !state_matches {
        return HttpResponse::BadRequest().body(
            "El estado de Discord OAuth no coincide o expiró. Inicia sesión otra vez desde la misma ventana.",
        );
    }
    if !remaining_states.is_empty() {
        if let Err(error) = session.insert(SESSION_OAUTH_STATE, remaining_states) {
            log::error!("No se pudieron conservar otros estados de Discord OAuth: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    }
    let Some(code) = query.code.as_deref() else {
        return HttpResponse::BadRequest().body("Discord no devolvió un código de autorización.");
    };
    let (Some(client_id), Some(client_secret)) = (
        state.config.discord_client_id.as_deref(),
        state.config.discord_client_secret.as_deref(),
    ) else {
        return HttpResponse::ServiceUnavailable().body("Discord OAuth no está configurado.");
    };

    let token_response = state
        .http
        .post("https://discord.com/api/oauth2/token")
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", state.config.discord_redirect_uri.as_str()),
        ])
        .send()
        .await;
    let token = match token_response {
        Ok(response) => match response.error_for_status() {
            Ok(response) => match response.json::<DiscordTokenResponse>().await {
                Ok(token) => token.access_token,
                Err(error) => {
                    log::error!("Respuesta de token de Discord inválida: {error}");
                    return HttpResponse::BadGateway()
                        .body("Discord no pudo completar el inicio de sesión.");
                }
            },
            Err(error) => {
                log::error!("Discord rechazó el código OAuth: {error}");
                return HttpResponse::BadGateway()
                    .body("Discord no pudo completar el inicio de sesión.");
            }
        },
        Err(error) => {
            log::error!("Falló la solicitud de token OAuth a Discord: {error}");
            return HttpResponse::BadGateway().body("No se pudo conectar con Discord.");
        }
    };

    let discord_user = match state
        .http
        .get("https://discord.com/api/users/@me")
        .bearer_auth(token)
        .send()
        .await
    {
        Ok(response) => match response.error_for_status() {
            Ok(response) => match response.json::<DiscordUser>().await {
                Ok(user) => user,
                Err(error) => {
                    log::error!("Respuesta de perfil de Discord inválida: {error}");
                    return HttpResponse::BadGateway()
                        .body("No se pudo obtener el perfil de Discord.");
                }
            },
            Err(error) => {
                log::error!("Discord rechazó la consulta del perfil: {error}");
                return HttpResponse::BadGateway().body("No se pudo obtener el perfil de Discord.");
            }
        },
        Err(error) => {
            log::error!("Falló la consulta del perfil de Discord: {error}");
            return HttpResponse::BadGateway().body("No se pudo conectar con Discord.");
        }
    };

    let avatar_url = discord_user.avatar.as_ref().map(|avatar| {
        format!(
            "https://cdn.discordapp.com/avatars/{}/{}.png",
            discord_user.id, avatar
        )
    });
    let updated_at = Utc::now().to_rfc3339();
    if let Err(error) = sqlx::query(
        "INSERT INTO discord_users (id, username, global_name, avatar_url, updated_at)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET
           username = excluded.username,
           global_name = excluded.global_name,
           avatar_url = excluded.avatar_url,
           updated_at = excluded.updated_at",
    )
    .bind(&discord_user.id)
    .bind(&discord_user.username)
    .bind(&discord_user.global_name)
    .bind(&avatar_url)
    .bind(updated_at)
    .execute(&state.database)
    .await
    {
        log::error!("No se pudo guardar el perfil de Discord: {error}");
        return HttpResponse::InternalServerError().body("No se pudo guardar el perfil.");
    }

    session.renew();
    if let Err(error) = session.insert(SESSION_USER_ID, &discord_user.id) {
        log::error!("No se pudo crear la sesión de Discord: {error}");
        return HttpResponse::InternalServerError().finish();
    }

    HttpResponse::Found()
        .append_header(("Location", state.config.site_origin.as_str()))
        .finish()
}

#[get("/auth/me")]
async fn auth_me(state: Data<AppState>, session: Session) -> HttpResponse {
    let user_id = match session.get::<String>(SESSION_USER_ID) {
        Ok(Some(user_id)) => user_id,
        Ok(None) => return auth_response(None, false),
        Err(error) => {
            log::error!("No se pudo leer la sesión de usuario: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };

    let user = match sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        "SELECT id, username, global_name, avatar_url FROM discord_users WHERE id = ?",
    )
    .bind(user_id)
    .fetch_optional(&state.database)
    .await
    {
        Ok(user) => user,
        Err(error) => {
            log::error!("No se pudo consultar el usuario autenticado: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };

    match user {
        Some((id, username, global_name, avatar_url)) => {
            let is_admin = state.config.admin_discord_ids.contains(&id);
            auth_response(
                Some(PublicUser {
                    id,
                    username,
                    global_name,
                    avatar_url,
                }),
                is_admin,
            )
        }
        None => {
            session.purge();
            auth_response(None, false)
        }
    }
}

fn auth_response(user: Option<PublicUser>, is_admin: bool) -> HttpResponse {
    HttpResponse::Ok()
        .insert_header(("Cache-Control", "no-store"))
        .json(AuthResponse {
            authenticated: user.is_some(),
            is_admin,
            user,
        })
}

#[post("/auth/logout")]
async fn discord_logout(session: Session) -> HttpResponse {
    session.purge();
    HttpResponse::NoContent().finish()
}

fn require_admin(session: &Session, config: &Config) -> Result<String, HttpResponse> {
    if config.admin_discord_ids.is_empty() {
        return Err(HttpResponse::ServiceUnavailable().json(ApiError {
            error: "Configura ADMIN_DISCORD_IDS para habilitar el panel admin.",
        }));
    }

    let user_id = match session.get::<String>(SESSION_USER_ID) {
        Ok(Some(user_id)) => user_id,
        Ok(None) => {
            return Err(HttpResponse::Unauthorized().json(ApiError {
                error: "Inicia sesión con Discord para continuar.",
            }))
        }
        Err(error) => {
            log::error!("No se pudo leer la sesión para el panel admin: {error}");
            return Err(HttpResponse::InternalServerError().finish());
        }
    };

    if config.admin_discord_ids.contains(&user_id) {
        Ok(user_id)
    } else {
        Err(HttpResponse::Forbidden().json(ApiError {
            error: "Tu cuenta de Discord no tiene acceso al panel admin.",
        }))
    }
}

fn require_same_origin(request: &HttpRequest, config: &Config) -> Result<(), HttpResponse> {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    if origin == Some(config.site_origin.as_str()) {
        Ok(())
    } else {
        Err(HttpResponse::Forbidden().json(ApiError {
            error: "Origen no autorizado.",
        }))
    }
}

#[get("/admin")]
async fn admin_page(request: HttpRequest, state: Data<AppState>, session: Session) -> HttpResponse {
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    match NamedFile::open_async("./admin.html").await {
        Ok(file) => file.into_response(&request),
        Err(error) => {
            log::error!("No se pudo abrir la página admin: {error}");
            HttpResponse::InternalServerError().finish()
        }
    }
}

async fn load_site_copy(
    database: &SqlitePool,
) -> Result<std::collections::HashMap<String, String>> {
    let rows = sqlx::query_as::<_, (String, String)>("SELECT key, value FROM site_content")
        .fetch_all(database)
        .await?;
    Ok(rows.into_iter().collect())
}

#[get("/api/content")]
async fn public_site_content(state: Data<AppState>) -> HttpResponse {
    match load_site_copy(&state.database).await {
        Ok(values) => HttpResponse::Ok()
            .insert_header(("Cache-Control", "no-store"))
            .json(values),
        Err(error) => {
            log::error!("No se pudo leer el contenido público del sitio: {error}");
            HttpResponse::InternalServerError().json(ApiError {
                error: "No se pudo cargar el contenido del sitio.",
            })
        }
    }
}

#[get("/api/admin/content")]
async fn admin_site_content(state: Data<AppState>, session: Session) -> HttpResponse {
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    let values = match load_site_copy(&state.database).await {
        Ok(values) => values,
        Err(error) => {
            log::error!("No se pudo cargar contenido para el panel admin: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };

    let fields = SITE_COPY
        .iter()
        .map(|definition| AdminSiteCopyField {
            key: definition.key,
            label: definition.label,
            value: values
                .get(definition.key)
                .cloned()
                .unwrap_or_else(|| definition.default_value.to_owned()),
            multiline: definition.multiline,
        })
        .collect::<Vec<_>>();
    HttpResponse::Ok()
        .insert_header(("Cache-Control", "no-store"))
        .json(fields)
}

#[put("/api/admin/content/{key}")]
async fn update_site_copy(
    request: HttpRequest,
    path: Path<String>,
    body: Json<SiteCopyInput>,
    state: Data<AppState>,
    session: Session,
) -> HttpResponse {
    if let Err(response) = require_same_origin(&request, &state.config) {
        return response;
    }
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    let key = path.into_inner();
    let Some(definition) = SITE_COPY.iter().find(|field| field.key == key) else {
        return HttpResponse::NotFound().json(ApiError {
            error: "Campo de contenido desconocido.",
        });
    };
    if body.value.chars().count() > 2_000 {
        return HttpResponse::BadRequest().json(ApiError {
            error: "El texto no puede superar los 2000 caracteres.",
        });
    }

    if let Err(error) = sqlx::query(
        "INSERT INTO site_content (key, value, updated_at) VALUES (?, ?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
    .bind(definition.key)
    .bind(&body.value)
    .bind(Utc::now().to_rfc3339())
    .execute(&state.database)
    .await
    {
        log::error!(
            "No se pudo actualizar el contenido `{}`: {error}",
            definition.key
        );
        return HttpResponse::InternalServerError().json(ApiError {
            error: "No se pudo guardar el texto.",
        });
    }
    HttpResponse::Ok().json(serde_json::json!({
        "key": definition.key,
        "value": body.value.as_str()
    }))
}

fn validate_current_server_input(
    mut input: CurrentServerInput,
) -> std::result::Result<CurrentServerInput, &'static str> {
    input.name = input.name.trim().to_owned();
    input.url = input.url.trim().to_owned();
    if input.name.is_empty()
        || input.name.chars().count() > 100
        || input.name.chars().any(char::is_control)
    {
        return Err("El nombre del servidor debe tener entre 1 y 100 caracteres.");
    }
    if input.url.len() > 2_048 || input.url.chars().any(char::is_control) {
        return Err("Ingresa un enlace válido de hasta 2048 caracteres.");
    }
    let url = Url::parse(&input.url).map_err(|_| "Ingresa un enlace HTTP o HTTPS válido.")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("El enlace debe usar HTTP o HTTPS y no incluir credenciales.");
    }
    input.url = url.to_string();
    Ok(input)
}

async fn load_current_server(database: &SqlitePool) -> Result<Option<CurrentServer>> {
    Ok(sqlx::query_as::<_, CurrentServer>(
        "SELECT name, url, started_at FROM current_server WHERE id = 1",
    )
    .fetch_optional(database)
    .await?)
}

async fn load_public_server_state(database: &SqlitePool) -> Result<PublicServerState> {
    let current = load_current_server(database).await?;
    let history = sqlx::query_as::<_, ServerHistoryEntry>(
        "SELECT id, name, url, started_at, ended_at
         FROM server_history ORDER BY ended_at DESC, id DESC",
    )
    .fetch_all(database)
    .await?;
    Ok(PublicServerState { current, history })
}

async fn load_admin_server_state(database: &SqlitePool) -> Result<AdminServerState> {
    let current = load_current_server(database).await?;
    let history_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM server_history")
        .fetch_one(database)
        .await?;
    Ok(AdminServerState {
        current,
        history_count,
    })
}

async fn save_current_server(
    database: &SqlitePool,
    input: CurrentServerInput,
) -> Result<CurrentServer> {
    let mut transaction = database.begin().await?;
    let previous = sqlx::query_as::<_, CurrentServer>(
        "SELECT name, url, started_at FROM current_server WHERE id = 1",
    )
    .fetch_optional(&mut *transaction)
    .await?;
    let now = Utc::now().to_rfc3339();
    let started_at = match previous {
        Some(previous) if previous.name.eq_ignore_ascii_case(&input.name) => previous.started_at,
        Some(previous) => {
            sqlx::query(
                "INSERT INTO server_history (name, url, started_at, ended_at)
                 VALUES (?, ?, ?, ?)",
            )
            .bind(previous.name)
            .bind(previous.url)
            .bind(previous.started_at)
            .bind(&now)
            .execute(&mut *transaction)
            .await?;
            now
        }
        None => now,
    };
    let current = CurrentServer {
        name: input.name,
        url: input.url,
        started_at,
    };
    sqlx::query(
        "INSERT INTO current_server (id, name, url, started_at) VALUES (1, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET
             name = excluded.name,
             url = excluded.url,
             started_at = excluded.started_at",
    )
    .bind(&current.name)
    .bind(&current.url)
    .bind(&current.started_at)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(current)
}

async fn clear_server_history(database: &SqlitePool) -> Result<()> {
    sqlx::query("DELETE FROM server_history")
        .execute(database)
        .await?;
    Ok(())
}

#[get("/api/servers")]
async fn public_servers(state: Data<AppState>) -> HttpResponse {
    match load_public_server_state(&state.database).await {
        Ok(server_state) => HttpResponse::Ok()
            .insert_header(("Cache-Control", "no-store"))
            .json(server_state),
        Err(error) => {
            log::error!("No se pudo cargar el servidor y su historial: {error:#}");
            HttpResponse::InternalServerError().json(ApiError {
                error: "No se pudo cargar el servidor y su historial.",
            })
        }
    }
}

#[get("/api/admin/server")]
async fn admin_server_state(state: Data<AppState>, session: Session) -> HttpResponse {
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    match load_admin_server_state(&state.database).await {
        Ok(server_state) => HttpResponse::Ok()
            .insert_header(("Cache-Control", "no-store"))
            .json(server_state),
        Err(error) => {
            log::error!("No se pudo cargar el servidor para el panel admin: {error:#}");
            HttpResponse::InternalServerError().finish()
        }
    }
}

#[put("/api/admin/server")]
async fn update_current_server(
    request: HttpRequest,
    body: Json<CurrentServerInput>,
    state: Data<AppState>,
    session: Session,
) -> HttpResponse {
    if let Err(response) = require_same_origin(&request, &state.config) {
        return response;
    }
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    let input = match validate_current_server_input(body.into_inner()) {
        Ok(input) => input,
        Err(error) => return HttpResponse::BadRequest().json(ApiError { error }),
    };
    match save_current_server(&state.database, input).await {
        Ok(current) => HttpResponse::Ok().json(current),
        Err(error) => {
            log::error!("No se pudo actualizar el servidor actual: {error:#}");
            HttpResponse::InternalServerError().json(ApiError {
                error: "No se pudo guardar el servidor actual.",
            })
        }
    }
}

#[delete("/api/admin/server-history")]
async fn reset_server_history(
    request: HttpRequest,
    state: Data<AppState>,
    session: Session,
) -> HttpResponse {
    if let Err(response) = require_same_origin(&request, &state.config) {
        return response;
    }
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    match clear_server_history(&state.database).await {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(error) => {
            log::error!("No se pudo reiniciar el historial de servidores: {error:#}");
            HttpResponse::InternalServerError().json(ApiError {
                error: "No se pudo reiniciar el historial de servidores.",
            })
        }
    }
}

async fn load_official_streamers(database: &SqlitePool) -> Result<Vec<OfficialStreamer>> {
    Ok(sqlx::query_as::<_, OfficialStreamer>(
        "SELECT id, login, display_name, tagline, sort_order
         FROM official_streamers ORDER BY sort_order, id",
    )
    .fetch_all(database)
    .await?)
}

#[get("/api/official-streamers")]
async fn official_streamers(state: Data<AppState>) -> HttpResponse {
    match load_official_streamers(&state.database).await {
        Ok(official_list) => HttpResponse::Ok()
            .insert_header(("Cache-Control", "no-store"))
            .json(official_list),
        Err(error) => {
            log::error!("No se pudieron cargar los streamers oficiales: {error}");
            HttpResponse::InternalServerError().json(ApiError {
                error: "No se pudieron cargar los streamers oficiales.",
            })
        }
    }
}

#[get("/api/admin/streamers")]
async fn admin_streamers(state: Data<AppState>, session: Session) -> HttpResponse {
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    match load_official_streamers(&state.database).await {
        Ok(official_list) => HttpResponse::Ok()
            .insert_header(("Cache-Control", "no-store"))
            .json(official_list),
        Err(error) => {
            log::error!("No se pudieron cargar streamers para el panel admin: {error}");
            HttpResponse::InternalServerError().finish()
        }
    }
}

fn parse_search_terms(value: &str) -> std::result::Result<Vec<String>, &'static str> {
    let terms = value
        .split(|character| character == ',' || character == '\n')
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if terms.len() > 20 || terms.iter().any(|term| term.chars().count() > 80) {
        return Err("Usa hasta 20 términos por campo, con un máximo de 80 caracteres cada uno.");
    }
    if terms.iter().any(|term| term.chars().any(char::is_control)) {
        return Err("Los términos de búsqueda contienen caracteres no válidos.");
    }
    Ok(terms)
}

fn validate_twitch_search_settings(
    input: TwitchSearchSettingsInput,
) -> std::result::Result<TwitchSearchSettings, &'static str> {
    let category = input.category.trim().to_owned();
    if category.chars().count() > 100 || category.chars().any(char::is_control) {
        return Err("La categoría debe tener hasta 100 caracteres.");
    }
    Ok(TwitchSearchSettings {
        category,
        title_terms: parse_search_terms(&input.title_terms)?,
        tag_terms: parse_search_terms(&input.tag_terms)?,
    })
}

async fn load_twitch_search_settings(database: &SqlitePool) -> Result<TwitchSearchSettings> {
    let (category, title_terms, tag_terms) = sqlx::query_as::<_, (String, String, String)>(
        "SELECT category, title_terms, tag_terms
         FROM twitch_search_settings WHERE id = 1",
    )
    .fetch_one(database)
    .await?;
    Ok(TwitchSearchSettings {
        category,
        title_terms: serde_json::from_str(&title_terms)
            .context("La lista de términos de título guardada no es válida")?,
        tag_terms: serde_json::from_str(&tag_terms)
            .context("La lista de etiquetas guardada no es válida")?,
    })
}

#[get("/api/admin/twitch-search")]
async fn admin_twitch_search_settings(state: Data<AppState>, session: Session) -> HttpResponse {
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    match load_twitch_search_settings(&state.database).await {
        Ok(settings) => HttpResponse::Ok()
            .insert_header(("Cache-Control", "no-store"))
            .json(settings),
        Err(error) => {
            log::error!("No se pudo cargar la configuración de búsqueda de Twitch: {error:#}");
            HttpResponse::InternalServerError().finish()
        }
    }
}

#[put("/api/admin/twitch-search")]
async fn update_twitch_search_settings(
    request: HttpRequest,
    body: Json<TwitchSearchSettingsInput>,
    state: Data<AppState>,
    session: Session,
) -> HttpResponse {
    if let Err(response) = require_same_origin(&request, &state.config) {
        return response;
    }
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    let settings = match validate_twitch_search_settings(body.into_inner()) {
        Ok(settings) => settings,
        Err(error) => {
            return HttpResponse::BadRequest().json(ApiError { error });
        }
    };
    let title_terms = match serde_json::to_string(&settings.title_terms) {
        Ok(value) => value,
        Err(error) => {
            log::error!("No se pudieron serializar los términos de título: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };
    let tag_terms = match serde_json::to_string(&settings.tag_terms) {
        Ok(value) => value,
        Err(error) => {
            log::error!("No se pudieron serializar las etiquetas de Twitch: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };
    if let Err(error) = sqlx::query(
        "UPDATE twitch_search_settings
         SET category = ?, title_terms = ?, tag_terms = ?, updated_at = ?
         WHERE id = 1",
    )
    .bind(&settings.category)
    .bind(title_terms)
    .bind(tag_terms)
    .bind(Utc::now().to_rfc3339())
    .execute(&state.database)
    .await
    {
        log::error!("No se pudo guardar la configuración de búsqueda de Twitch: {error}");
        return HttpResponse::InternalServerError().finish();
    }
    invalidate_streamer_cache(&state).await;
    HttpResponse::Ok().json(settings)
}

fn validate_streamer_input(mut input: StreamerInput) -> Result<StreamerInput, HttpResponse> {
    input.login = input.login.trim().to_ascii_lowercase();
    input.display_name = input.display_name.trim().to_owned();
    input.tagline = input.tagline.trim().to_owned();

    if !is_valid_twitch_login(&input.login) {
        return Err(HttpResponse::BadRequest().json(ApiError {
            error: "Ingresa un usuario de Twitch válido (1–25 letras, números o guion bajo).",
        }));
    }
    if input.display_name.is_empty()
        || input.display_name.chars().count() > 64
        || input.display_name.chars().any(char::is_control)
    {
        return Err(HttpResponse::BadRequest().json(ApiError {
            error: "El nombre visible debe tener entre 1 y 64 caracteres.",
        }));
    }
    if input.tagline.chars().count() > 160 || input.tagline.chars().any(char::is_control) {
        return Err(HttpResponse::BadRequest().json(ApiError {
            error: "La descripción debe tener hasta 160 caracteres.",
        }));
    }
    Ok(input)
}

fn is_unique_violation(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(database_error) if database_error.is_unique_violation())
}

async fn invalidate_streamer_cache(state: &AppState) {
    *state.streamers.write().await = None;
}

#[post("/api/admin/streamers")]
async fn create_official_streamer(
    request: HttpRequest,
    body: Json<StreamerInput>,
    state: Data<AppState>,
    session: Session,
) -> HttpResponse {
    if let Err(response) = require_same_origin(&request, &state.config) {
        return response;
    }
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    let input = match validate_streamer_input(body.into_inner()) {
        Ok(input) => input,
        Err(response) => return response,
    };
    let sort_order = match sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM official_streamers",
    )
    .fetch_one(&state.database)
    .await
    {
        Ok(sort_order) => sort_order,
        Err(error) => {
            log::error!("No se pudo calcular el orden de los streamers: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };
    let insert = sqlx::query(
        "INSERT INTO official_streamers (login, display_name, tagline, sort_order)
         VALUES (?, ?, ?, ?)",
    )
    .bind(&input.login)
    .bind(&input.display_name)
    .bind(&input.tagline)
    .bind(sort_order)
    .execute(&state.database)
    .await;
    let result = match insert {
        Ok(result) => result,
        Err(error) if is_unique_violation(&error) => {
            return HttpResponse::Conflict().json(ApiError {
                error: "Ese canal de Twitch ya está agregado.",
            });
        }
        Err(error) => {
            log::error!("No se pudo agregar el streamer oficial: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    };

    invalidate_streamer_cache(&state).await;
    match sqlx::query_as::<_, OfficialStreamer>(
        "SELECT id, login, display_name, tagline, sort_order FROM official_streamers WHERE id = ?",
    )
    .bind(result.last_insert_rowid())
    .fetch_one(&state.database)
    .await
    {
        Ok(streamer) => HttpResponse::Created().json(streamer),
        Err(error) => {
            log::error!("Se agregó el streamer pero no se pudo volver a cargar: {error}");
            HttpResponse::InternalServerError().finish()
        }
    }
}

#[put("/api/admin/streamers/{id}")]
async fn update_official_streamer(
    request: HttpRequest,
    path: Path<i64>,
    body: Json<StreamerInput>,
    state: Data<AppState>,
    session: Session,
) -> HttpResponse {
    if let Err(response) = require_same_origin(&request, &state.config) {
        return response;
    }
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    let input = match validate_streamer_input(body.into_inner()) {
        Ok(input) => input,
        Err(response) => return response,
    };
    let result = sqlx::query(
        "UPDATE official_streamers SET login = ?, display_name = ?, tagline = ? WHERE id = ?",
    )
    .bind(&input.login)
    .bind(&input.display_name)
    .bind(&input.tagline)
    .bind(path.into_inner())
    .execute(&state.database)
    .await;
    match result {
        Ok(result) if result.rows_affected() == 0 => {
            return HttpResponse::NotFound().json(ApiError {
                error: "No se encontró ese streamer.",
            });
        }
        Ok(_) => {}
        Err(error) if is_unique_violation(&error) => {
            return HttpResponse::Conflict().json(ApiError {
                error: "Ese canal de Twitch ya está agregado.",
            });
        }
        Err(error) => {
            log::error!("No se pudo actualizar el streamer oficial: {error}");
            return HttpResponse::InternalServerError().finish();
        }
    }

    invalidate_streamer_cache(&state).await;
    HttpResponse::NoContent().finish()
}

#[delete("/api/admin/streamers/{id}")]
async fn delete_official_streamer(
    request: HttpRequest,
    path: Path<i64>,
    state: Data<AppState>,
    session: Session,
) -> HttpResponse {
    if let Err(response) = require_same_origin(&request, &state.config) {
        return response;
    }
    if let Err(response) = require_admin(&session, &state.config) {
        return response;
    }
    match sqlx::query("DELETE FROM official_streamers WHERE id = ?")
        .bind(path.into_inner())
        .execute(&state.database)
        .await
    {
        Ok(result) if result.rows_affected() > 0 => {
            invalidate_streamer_cache(&state).await;
            HttpResponse::NoContent().finish()
        }
        Ok(_) => HttpResponse::NotFound().json(ApiError {
            error: "No se encontró ese streamer.",
        }),
        Err(error) => {
            log::error!("No se pudo eliminar el streamer oficial: {error}");
            HttpResponse::InternalServerError().finish()
        }
    }
}

fn public_discord_member(
    member: &DiscordGuildMember,
    roles: &std::collections::HashMap<String, DiscordGuildRole>,
    guild_id: &str,
    member_role_id: &str,
) -> Option<PublicDiscordMember> {
    if member.user.bot || !member.roles.iter().any(|role| role == member_role_id) {
        return None;
    }

    let display_name = member
        .nick
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .or_else(|| {
            member
                .user
                .global_name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
        })
        .unwrap_or(member.user.username.trim());
    if display_name.is_empty() {
        return None;
    }

    let mut member_roles = member
        .roles
        .iter()
        .filter(|role_id| role_id.as_str() != guild_id && role_id.as_str() != member_role_id)
        .filter_map(|role_id| roles.get(role_id))
        .filter(|role| !role.name.trim().is_empty())
        .map(|role| {
            (
                role.position,
                PublicDiscordRole {
                    id: role.id.clone(),
                    name: role.name.trim().to_owned(),
                    color: discord_role_color(&role.id, role.color),
                    is_leader: role.id == DISCORD_LEADER_ROLE_ID,
                },
            )
        })
        .collect::<Vec<_>>();
    member_roles.sort_by(|left, right| {
        let left_is_leader = left.1.id == DISCORD_LEADER_ROLE_ID;
        let right_is_leader = right.1.id == DISCORD_LEADER_ROLE_ID;
        right_is_leader
            .cmp(&left_is_leader)
            .then_with(|| right.0.cmp(&left.0))
            .then_with(|| left.1.name.to_lowercase().cmp(&right.1.name.to_lowercase()))
    });

    Some(PublicDiscordMember {
        display_name: display_name.to_owned(),
        avatar_url: member
            .user
            .avatar
            .as_deref()
            .and_then(|avatar| discord_avatar_url(&member.user.id, avatar)),
        roles: member_roles.into_iter().map(|(_, role)| role).collect(),
    })
}

fn discord_role_color(role_id: &str, color: u32) -> String {
    if color > 0 {
        return format!("#{color:06X}");
    }

    const FALLBACK_COLORS: [&str; 8] = [
        "#9A6BBA", "#5F9E86", "#C26770", "#C7843F", "#5872BF", "#B85D96", "#5C88A5", "#D8B568",
    ];
    let hash = role_id.bytes().fold(0usize, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte as usize)
    });
    FALLBACK_COLORS[hash % FALLBACK_COLORS.len()].to_owned()
}

fn discord_avatar_url(user_id: &str, avatar_hash: &str) -> Option<String> {
    if !is_valid_discord_id(user_id)
        || avatar_hash.is_empty()
        || !avatar_hash
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return None;
    }
    let extension = if avatar_hash.starts_with("a_") {
        "gif"
    } else {
        "png"
    };
    Some(format!(
        "https://cdn.discordapp.com/avatars/{user_id}/{avatar_hash}.{extension}?size=128"
    ))
}

async fn fetch_discord_members(state: &AppState) -> Result<DiscordMembersResponse> {
    let bot_token = state
        .config
        .discord_bot_token
        .as_deref()
        .context("Falta DISCORD_BOT_TOKEN")?;
    let guild_id = state
        .config
        .discord_guild_id
        .as_deref()
        .context("Falta DISCORD_GUILD_ID")?;
    let role_id = state
        .config
        .discord_member_role_id
        .as_deref()
        .context("Falta DISCORD_MEMBER_ROLE_ID")?;

    let roles_url = format!("https://discord.com/api/v10/guilds/{guild_id}/roles");
    let role_list = state
        .http
        .get(&roles_url)
        .header("Authorization", format!("Bot {bot_token}"))
        .send()
        .await
        .context("No se pudieron consultar los roles de Discord")?
        .error_for_status()
        .context("Discord rechazó la consulta de roles")?
        .json::<Vec<DiscordGuildRole>>()
        .await
        .context("Discord devolvió una lista de roles inválida")?;
    anyhow::ensure!(
        role_list
            .iter()
            .all(|role| is_valid_discord_id(&role.id) && role.color <= 0xFFFFFF),
        "Discord devolvió un rol con datos inválidos"
    );
    let guild_roles = role_list
        .into_iter()
        .map(|role| (role.id.clone(), role))
        .collect::<std::collections::HashMap<_, _>>();
    anyhow::ensure!(
        guild_roles.contains_key(role_id),
        "DISCORD_MEMBER_ROLE_ID no pertenece al servidor configurado"
    );

    let url = format!("https://discord.com/api/v10/guilds/{guild_id}/members");
    let mut after = None;
    let mut members = Vec::new();
    for page_index in 0..=MAX_DISCORD_MEMBER_PAGES {
        let mut request = state
            .http
            .get(&url)
            .header("Authorization", format!("Bot {bot_token}"))
            .query(&[("limit", DISCORD_MEMBERS_PER_PAGE.to_string())]);
        if let Some(cursor) = after.as_deref() {
            request = request.query(&[("after", cursor)]);
        }

        let page = request
            .send()
            .await
            .context("No se pudo consultar la lista de miembros de Discord")?
            .error_for_status()
            .context("Discord rechazó la consulta de miembros")?
            .json::<Vec<DiscordGuildMember>>()
            .await
            .context("Discord devolvió una lista de miembros inválida")?;
        let page_len = page.len();
        if page_len == 0 {
            break;
        }
        anyhow::ensure!(
            page_index < MAX_DISCORD_MEMBER_PAGES,
            "El servidor de Discord supera el límite de paginación de miembros"
        );

        let next_cursor = page
            .last()
            .map(|member| member.user.id.clone())
            .context("Discord devolvió una página sin cursor")?;
        anyhow::ensure!(
            is_valid_discord_id(&next_cursor) && after.as_deref() != Some(next_cursor.as_str()),
            "Discord devolvió un cursor de paginación inválido"
        );
        members.extend(
            page.iter().filter_map(|member| {
                public_discord_member(member, &guild_roles, guild_id, role_id)
            }),
        );
        after = Some(next_cursor);

        if page_len < DISCORD_MEMBERS_PER_PAGE {
            break;
        }
        if page_index + 1 < MAX_DISCORD_MEMBER_PAGES {
            // Discord's member-list route is limited per guild.
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }

    members.sort_by_cached_key(|member| member.display_name.to_lowercase());
    Ok(DiscordMembersResponse {
        updated_at: Utc::now().to_rfc3339(),
        members,
    })
}

#[get("/api/members")]
async fn discord_members(state: Data<AppState>) -> HttpResponse {
    if !state.config.discord_members_are_configured() {
        return HttpResponse::ServiceUnavailable()
            .insert_header(("Cache-Control", "no-store"))
            .json(ApiError {
                error: "La sincronización de miembros de Discord no está configurada.",
            });
    }

    let mut cache = state.discord_members.write().await;
    if let Some(cached) = cache.as_ref() {
        if cached.expires_at > Instant::now() {
            return HttpResponse::Ok()
                .insert_header((
                    "Cache-Control",
                    format!("public, max-age={DISCORD_MEMBERS_CACHE_SECONDS}"),
                ))
                .json(&cached.response);
        }
    }

    match fetch_discord_members(&state).await {
        Ok(response) => {
            *cache = Some(CachedDiscordMembers {
                response: response.clone(),
                expires_at: Instant::now() + Duration::from_secs(DISCORD_MEMBERS_CACHE_SECONDS),
            });
            HttpResponse::Ok()
                .insert_header((
                    "Cache-Control",
                    format!("public, max-age={DISCORD_MEMBERS_CACHE_SECONDS}"),
                ))
                .json(response)
        }
        Err(error) => {
            log::error!("No se pudieron consultar los miembros de Discord: {error:#}");
            HttpResponse::BadGateway()
                .insert_header(("Cache-Control", "no-store"))
                .json(ApiError {
                    error: "No se pudieron consultar los miembros de Discord.",
                })
        }
    }
}

#[get("/api/streamers")]
async fn streamers(state: Data<AppState>) -> HttpResponse {
    if !state.config.twitch_is_configured() {
        return HttpResponse::ServiceUnavailable().json(ApiError {
            error: "Configura TWITCH_CLIENT_ID y TWITCH_CLIENT_SECRET.",
        });
    }

    if let Some(cached) = state.streamers.read().await.as_ref() {
        if cached.expires_at > Instant::now() {
            return HttpResponse::Ok()
                .insert_header(("Cache-Control", "public, max-age=60"))
                .json(&cached.response);
        }
    }

    match fetch_streamers(&state).await {
        Ok(response) => {
            *state.streamers.write().await = Some(CachedStreamers {
                response: response.clone(),
                expires_at: Instant::now() + Duration::from_secs(60),
            });
            HttpResponse::Ok()
                .insert_header(("Cache-Control", "public, max-age=60"))
                .json(response)
        }
        Err(error) => {
            log::error!("No se pudieron consultar los canales de Twitch: {error:#}");
            HttpResponse::BadGateway().json(ApiError {
                error: "No se pudieron consultar los datos de Twitch.",
            })
        }
    }
}

async fn fetch_streamers(state: &AppState) -> Result<StreamerResponse> {
    let settings = load_twitch_search_settings(&state.database).await?;
    if settings.title_terms.is_empty() && settings.tag_terms.is_empty() {
        return Ok(StreamerResponse {
            updated_at: Utc::now().to_rfc3339(),
            category: (!settings.category.is_empty()).then_some(settings.category),
            scanned_count: 0,
            filters_configured: false,
            channels: Vec::new(),
        });
    }

    let token = get_twitch_token(state).await?;
    let category = if settings.category.is_empty() {
        None
    } else {
        Some(find_twitch_category(state, &settings.category, &token).await?)
    };

    let mut params = vec![("first".to_owned(), TWITCH_STREAMS_PER_PAGE.to_string())];
    if let Some((category_id, _)) = &category {
        params.push(("game_id".to_owned(), category_id.clone()));
    }

    let mut streams = Vec::new();
    for _ in 0..MAX_TWITCH_STREAM_PAGES {
        let response =
            twitch_get_response::<TwitchStream>(state, "streams", &params, &token).await?;
        streams.extend(response.data);
        let Some(cursor) = response.pagination.and_then(|pagination| pagination.cursor) else {
            break;
        };
        params.retain(|(key, _)| key != "after");
        params.push(("after".to_owned(), cursor));
    }

    let mut seen_users = std::collections::HashSet::new();
    streams.retain(|stream| seen_users.insert(stream.user_id.clone()));
    let scanned_count = streams.len();
    let matching_streams = streams
        .into_iter()
        .filter(|stream| matches_twitch_search(stream, &settings))
        .collect::<Vec<_>>();
    let mut avatar_urls = std::collections::HashMap::<String, String>::new();
    for batch in matching_streams.chunks(100) {
        let user_params = batch
            .iter()
            .map(|stream| ("id".to_owned(), stream.user_id.clone()))
            .collect::<Vec<_>>();
        let users = match twitch_get::<TwitchUser>(state, "users", &user_params, &token).await {
            Ok(users) => users,
            Err(error) => {
                log::warn!("No se pudieron cargar algunos avatares de Twitch: {error:#}");
                break;
            }
        };
        avatar_urls.extend(users.into_iter().filter_map(|user| {
            user.profile_image_url
                .filter(|url| !url.is_empty())
                .map(|url| (user.id, url))
        }));
    }

    let channels = matching_streams
        .into_iter()
        .map(|stream| Streamer {
            id: stream.id,
            login: stream.user_login,
            display_name: stream.user_name,
            avatar_url: avatar_urls.get(&stream.user_id).cloned(),
            tagline: String::new(),
            is_live: true,
            viewer_count: stream.viewer_count,
            title: stream.title,
            game_name: stream.game_name,
            tags: stream.tags.unwrap_or_default(),
            not_found: false,
        })
        .collect();

    Ok(StreamerResponse {
        updated_at: Utc::now().to_rfc3339(),
        category: category.map(|(_, name)| name),
        scanned_count,
        filters_configured: true,
        channels,
    })
}

fn matches_twitch_search(stream: &TwitchStream, settings: &TwitchSearchSettings) -> bool {
    let title = stream.title.to_lowercase();
    let title_matches = settings
        .title_terms
        .iter()
        .any(|term| title.contains(&term.to_lowercase()));
    let tags = stream.tags.as_deref().unwrap_or_default();
    let tag_matches = settings.tag_terms.iter().any(|term| {
        let term = term.to_lowercase();
        tags.iter().any(|tag| tag.to_lowercase().contains(&term))
    });
    title_matches || tag_matches
}

async fn find_twitch_category(
    state: &AppState,
    query: &str,
    token: &str,
) -> Result<(String, String)> {
    let categories = twitch_get::<TwitchCategory>(
        state,
        "search/categories",
        &[
            ("query".to_owned(), query.to_owned()),
            ("first".to_owned(), "100".to_owned()),
        ],
        token,
    )
    .await?;
    categories
        .into_iter()
        .find(|category| category.name.eq_ignore_ascii_case(query))
        .map(|category| (category.id, category.name))
        .with_context(|| format!("Twitch no encontró la categoría exacta `{query}`"))
}

async fn get_twitch_token(state: &AppState) -> Result<String> {
    if let Some(token) = state.twitch_token.read().await.as_ref() {
        if token.expires_at > Instant::now() {
            return Ok(token.value.clone());
        }
    }

    let client_id = state
        .config
        .twitch_client_id
        .as_deref()
        .context("Falta TWITCH_CLIENT_ID")?;
    let client_secret = state
        .config
        .twitch_client_secret
        .as_deref()
        .context("Falta TWITCH_CLIENT_SECRET")?;
    let token = state
        .http
        .post("https://id.twitch.tv/oauth2/token")
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "client_credentials"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json::<TwitchTokenResponse>()
        .await?;
    anyhow::ensure!(
        token.expires_in > 60,
        "Twitch devolvió un token con vencimiento inválido"
    );
    let expires_at = Instant::now() + Duration::from_secs(token.expires_in - 60);
    *state.twitch_token.write().await = Some(CachedToken {
        value: token.access_token.clone(),
        expires_at,
    });
    Ok(token.access_token)
}

async fn twitch_get<T: for<'de> Deserialize<'de>>(
    state: &AppState,
    endpoint: &str,
    params: &[(String, String)],
    token: &str,
) -> Result<Vec<T>> {
    Ok(twitch_get_response(state, endpoint, params, token)
        .await?
        .data)
}

async fn twitch_get_response<T: for<'de> Deserialize<'de>>(
    state: &AppState,
    endpoint: &str,
    params: &[(String, String)],
    token: &str,
) -> Result<HelixResponse<T>> {
    let client_id = state
        .config
        .twitch_client_id
        .as_deref()
        .context("Falta TWITCH_CLIENT_ID")?;
    let mut url = Url::parse(&format!("https://api.twitch.tv/helix/{endpoint}"))?;
    {
        let mut query = url.query_pairs_mut();
        for (key, value) in params {
            query.append_pair(key, value);
        }
    }

    let response = state
        .http
        .get(url)
        .header("Client-Id", client_id)
        .bearer_auth(token)
        .send()
        .await?
        .error_for_status()?
        .json::<HelixResponse<T>>()
        .await?;
    Ok(response)
}

async fn prepare_server_tables(database: &SqlitePool) -> Result<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS current_server (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            name TEXT NOT NULL,
            url TEXT NOT NULL,
            started_at TEXT NOT NULL
        )",
    )
    .execute(database)
    .await
    .context("No se pudo preparar el servidor actual")?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS server_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            url TEXT NOT NULL,
            started_at TEXT NOT NULL,
            ended_at TEXT NOT NULL
        )",
    )
    .execute(database)
    .await
    .context("No se pudo preparar el historial de servidores")?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_server_history_ended_at
         ON server_history (ended_at DESC, id DESC)",
    )
    .execute(database)
    .await
    .context("No se pudo preparar el índice del historial de servidores")?;
    Ok(())
}

#[actix_web::main]
async fn main() -> Result<()> {
    match dotenvy::dotenv() {
        Ok(_) => {}
        Err(dotenvy::Error::Io(error)) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    env_logger::init();

    let config = Config::from_env()?;
    anyhow::ensure!(
        config.session_key.as_bytes().len() >= 64,
        "SESSION_KEY debe tener al menos 64 bytes aleatorios"
    );
    fs::create_dir_all("data").context("No se pudo crear el directorio de datos")?;

    let database = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .context("No se pudo abrir SQLite")?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS discord_users (
            id TEXT PRIMARY KEY NOT NULL,
            username TEXT NOT NULL,
            global_name TEXT,
            avatar_url TEXT,
            updated_at TEXT NOT NULL
        )",
    )
    .execute(&database)
    .await
    .context("No se pudo preparar la tabla de usuarios")?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS site_content (
            key TEXT PRIMARY KEY NOT NULL,
            value TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )",
    )
    .execute(&database)
    .await
    .context("No se pudo preparar el contenido editable del sitio")?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS official_streamers (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            login TEXT NOT NULL UNIQUE COLLATE NOCASE,
            display_name TEXT NOT NULL,
            tagline TEXT NOT NULL DEFAULT '',
            sort_order INTEGER NOT NULL DEFAULT 0
        )",
    )
    .execute(&database)
    .await
    .context("No se pudo preparar la tabla de streamers oficiales")?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS twitch_search_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            category TEXT NOT NULL DEFAULT 'Lineage II',
            title_terms TEXT NOT NULL DEFAULT '[]',
            tag_terms TEXT NOT NULL DEFAULT '[]',
            updated_at TEXT NOT NULL
        )",
    )
    .execute(&database)
    .await
    .context("No se pudo preparar la configuración de búsqueda de Twitch")?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS app_metadata (
            key TEXT PRIMARY KEY NOT NULL,
            value TEXT NOT NULL
        )",
    )
    .execute(&database)
    .await
    .context("No se pudo preparar los metadatos de inicialización")?;
    prepare_server_tables(&database).await?;

    let seeded_at = Utc::now().to_rfc3339();
    for field in SITE_COPY {
        sqlx::query("INSERT OR IGNORE INTO site_content (key, value, updated_at) VALUES (?, ?, ?)")
            .bind(field.key)
            .bind(field.default_value)
            .bind(&seeded_at)
            .execute(&database)
            .await
            .context("No se pudieron inicializar los textos del sitio")?;
    }
    sqlx::query(
        "INSERT OR IGNORE INTO twitch_search_settings
         (id, category, title_terms, tag_terms, updated_at)
         VALUES (1, 'Lineage II', '[]', '[]', ?)",
    )
    .bind(&seeded_at)
    .execute(&database)
    .await
    .context("No se pudo inicializar la búsqueda de Twitch")?;

    let streamers_seeded = sqlx::query_scalar::<_, String>(
        "SELECT value FROM app_metadata WHERE key = 'official_streamers_seeded'",
    )
    .fetch_optional(&database)
    .await
    .context("No se pudo comprobar la inicialización de streamers")?
    .is_some();
    if !streamers_seeded {
        for (sort_order, login) in config.twitch_channels.iter().enumerate() {
            sqlx::query(
                "INSERT OR IGNORE INTO official_streamers (login, display_name, tagline, sort_order)
                 VALUES (?, ?, '', ?)",
            )
            .bind(login)
            .bind(login)
            .bind(sort_order as i64)
            .execute(&database)
            .await
            .context("No se pudieron importar los canales iniciales de Twitch")?;
        }
        sqlx::query(
            "INSERT INTO app_metadata (key, value) VALUES ('official_streamers_seeded', 'true')",
        )
        .execute(&database)
        .await
        .context("No se pudo registrar la inicialización de streamers")?;
    }

    let address = SocketAddr::from_str(&format!("{}:{}", config.host, config.port))
        .context("HOST o PORT no forman una dirección válida")?;
    let secure_cookie = Url::parse(&config.site_origin)?.scheme() == "https";
    let session_key = Key::derive_from(config.session_key.as_bytes());
    let state = Data::new(AppState {
        config: config.clone(),
        database,
        http: Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("KingOfTheKings/0.1")
            .build()?,
        twitch_token: RwLock::new(None),
        streamers: RwLock::new(None),
        discord_members: RwLock::new(None),
    });

    if !config.discord_is_configured() {
        log::warn!("Discord OAuth no está configurado; la landing seguirá disponible.");
    }
    if !config.twitch_is_configured() {
        log::warn!("Twitch no está configurado; /api/streamers responderá 503.");
    }
    if !config.discord_members_are_configured() {
        log::warn!("El bot de Discord no está configurado; /api/members responderá 503.");
    }
    log::info!("Servidor escuchando en http://{address}");

    HttpServer::new(move || {
        App::new()
            .app_data(state.clone())
            .wrap(middleware::Logger::default())
            .wrap(
                SessionMiddleware::builder(CookieSessionStore::default(), session_key.clone())
                    .cookie_name("kotk-session".to_owned())
                    .cookie_http_only(true)
                    .cookie_same_site(SameSite::Lax)
                    .cookie_secure(secure_cookie)
                    .session_lifecycle(
                        PersistentSession::default().session_ttl(CookieDuration::days(7)),
                    )
                    .build(),
            )
            .service(Files::new("/assets", "./assets").prefer_utf8(true))
            .service(health)
            .service(discord_login)
            .service(discord_callback)
            .service(auth_me)
            .service(discord_logout)
            .service(admin_page)
            .service(public_site_content)
            .service(admin_site_content)
            .service(update_site_copy)
            .service(admin_twitch_search_settings)
            .service(update_twitch_search_settings)
            .service(public_servers)
            .service(admin_server_state)
            .service(update_current_server)
            .service(reset_server_history)
            .service(official_streamers)
            .service(admin_streamers)
            .service(create_official_streamer)
            .service(update_official_streamer)
            .service(delete_official_streamer)
            .service(discord_members)
            .service(streamers)
            .service(index)
    })
    .bind(address)?
    .run()
    .await
    .context("El servidor Actix terminó con un error")
}

#[cfg(test)]
mod tests {
    use super::{
        admin_server_state, admin_site_content, clear_server_history, consume_pending_oauth_state,
        create_official_streamer, discord_callback, discord_login, discord_members,
        is_valid_twitch_login, load_public_server_state, matches_twitch_search,
        prepare_server_tables, public_discord_member, reset_server_history, save_current_server,
        store_pending_oauth_state, update_current_server, validate_current_server_input,
        validate_twitch_search_settings, AppState, Config, CurrentServerInput, DiscordGuildMember,
        DiscordGuildRole, TwitchSearchSettings, TwitchSearchSettingsInput, TwitchStream,
    };
    use actix_session::{storage::CookieSessionStore, SessionMiddleware};
    use actix_web::{cookie::Key, http::header, test as actix_test, web::Data, App};
    use reqwest::Client;
    use sqlx::sqlite::SqlitePoolOptions;
    use tokio::sync::RwLock;
    use url::Url;

    #[test]
    fn validates_twitch_channel_names() {
        assert!(is_valid_twitch_login("Clan_123"));
        assert!(is_valid_twitch_login(&"a".repeat(25)));
        assert!(!is_valid_twitch_login(""));
        assert!(!is_valid_twitch_login(&"a".repeat(26)));
        assert!(!is_valid_twitch_login("canal-inválido"));
    }

    #[test]
    fn public_discord_roster_includes_additional_roles_and_omits_bot_accounts() {
        let member: DiscordGuildMember = serde_json::from_value(serde_json::json!({
            "user": {
                "id": "12345678901234567",
                "username": "player",
                "global_name": "Global Name",
                "avatar": "a_Abc123",
                "bot": false
            },
            "nick": "Guild Nickname",
            "roles": ["guild-id", "other-role", "lineage-role", "ma-role", "1577100415651029213"]
        }))
        .unwrap();
        let roles = [
            (
                "guild-id".to_owned(),
                DiscordGuildRole {
                    id: "guild-id".to_owned(),
                    name: "Clan Server".to_owned(),
                    position: 0,
                    color: 0,
                },
            ),
            (
                "lineage-role".to_owned(),
                DiscordGuildRole {
                    id: "lineage-role".to_owned(),
                    name: "Lineage2".to_owned(),
                    position: 1,
                    color: 0,
                },
            ),
            (
                "other-role".to_owned(),
                DiscordGuildRole {
                    id: "other-role".to_owned(),
                    name: "Healer".to_owned(),
                    position: 5,
                    color: 0x336699,
                },
            ),
            (
                "ma-role".to_owned(),
                DiscordGuildRole {
                    id: "ma-role".to_owned(),
                    name: "MA".to_owned(),
                    position: 10,
                    color: 0,
                },
            ),
            (
                "1577100415651029213".to_owned(),
                DiscordGuildRole {
                    id: "1577100415651029213".to_owned(),
                    name: "L".to_owned(),
                    position: 1,
                    color: 0xD8B568,
                },
            ),
        ]
        .into_iter()
        .collect::<std::collections::HashMap<_, _>>();
        let public_member =
            public_discord_member(&member, &roles, "guild-id", "lineage-role").unwrap();
        assert_eq!(public_member.display_name, "Guild Nickname");
        assert_eq!(
            public_member
                .roles
                .iter()
                .map(|role| role.name.as_str())
                .collect::<Vec<_>>(),
            vec!["L", "MA", "Healer"]
        );
        assert_eq!(public_member.roles[0].id, "1577100415651029213");
        assert!(public_member.roles[0].is_leader);
        assert_eq!(public_member.roles[0].color, "#D8B568");
        assert_eq!(public_member.roles[2].color, "#336699");
        assert_eq!(
            public_member.avatar_url.as_deref(),
            Some("https://cdn.discordapp.com/avatars/12345678901234567/a_Abc123.gif?size=128")
        );
        assert!(public_discord_member(&member, &roles, "guild-id", "different-role").is_none());

        let bot: DiscordGuildMember = serde_json::from_value(serde_json::json!({
            "user": {
                "id": "12345678901234567",
                "username": "bot",
                "bot": true
            },
            "roles": ["lineage-role"]
        }))
        .unwrap();
        assert!(public_discord_member(&bot, &roles, "guild-id", "lineage-role").is_none());
    }

    #[test]
    fn consumes_only_the_matching_recent_oauth_state() {
        let first = store_pending_oauth_state(None, "first", 1_000);
        let both = store_pending_oauth_state(Some(&first), "second", 1_001);

        let (matched, remaining) = consume_pending_oauth_state(&both, "first", 1_002);
        assert!(matched);
        assert_eq!(remaining, "second:1001");

        let (expired, _) = consume_pending_oauth_state(&both, "first", 1_601);
        assert!(!expired);
    }

    #[test]
    fn twitch_search_matches_title_or_tags_case_insensitively() {
        let settings = TwitchSearchSettings {
            category: "Lineage II".to_owned(),
            title_terms: vec!["Asedio".to_owned()],
            tag_terms: vec!["español".to_owned()],
        };
        let title_match = TwitchStream {
            id: "stream-1".to_owned(),
            user_id: "user-1".to_owned(),
            user_login: "player_one".to_owned(),
            user_name: "Player One".to_owned(),
            viewer_count: 10,
            title: "ASEDIO en el castillo".to_owned(),
            game_name: "Lineage II".to_owned(),
            tags: None,
        };
        let tag_match = TwitchStream {
            title: "Raid nocturna".to_owned(),
            tags: Some(vec!["Español latino".to_owned()]),
            ..title_match_with_defaults()
        };
        let no_match = TwitchStream {
            title: "Cocinando".to_owned(),
            tags: Some(vec!["Música".to_owned()]),
            ..title_match_with_defaults()
        };

        assert!(matches_twitch_search(&title_match, &settings));
        assert!(matches_twitch_search(&tag_match, &settings));
        assert!(!matches_twitch_search(&no_match, &settings));

        let empty_settings = validate_twitch_search_settings(TwitchSearchSettingsInput {
            category: " Lineage II ".to_owned(),
            title_terms: " , \n ".to_owned(),
            tag_terms: String::new(),
        })
        .unwrap();
        assert_eq!(empty_settings.category, "Lineage II");
        assert!(empty_settings.title_terms.is_empty());
        assert!(empty_settings.tag_terms.is_empty());
    }

    fn title_match_with_defaults() -> TwitchStream {
        TwitchStream {
            id: "stream-2".to_owned(),
            user_id: "user-2".to_owned(),
            user_login: "player_two".to_owned(),
            user_name: "Player Two".to_owned(),
            viewer_count: 5,
            title: String::new(),
            game_name: "Lineage II".to_owned(),
            tags: None,
        }
    }

    #[test]
    fn validates_current_server_name_and_link() {
        let valid = validate_current_server_input(CurrentServerInput {
            name: "  Aden Classic  ".to_owned(),
            url: " https://aden.example/play ".to_owned(),
        })
        .unwrap();
        assert_eq!(valid.name, "Aden Classic");
        assert_eq!(valid.url, "https://aden.example/play");

        assert!(validate_current_server_input(CurrentServerInput {
            name: "   ".to_owned(),
            url: "https://aden.example".to_owned(),
        })
        .is_err());
        assert!(validate_current_server_input(CurrentServerInput {
            name: "Aden".to_owned(),
            url: "javascript:alert(1)".to_owned(),
        })
        .is_err());
    }

    #[actix_web::test]
    async fn changing_current_server_archives_previous_and_reset_preserves_current() {
        let database = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        prepare_server_tables(&database).await.unwrap();

        let first = validate_current_server_input(CurrentServerInput {
            name: "Aden Classic".to_owned(),
            url: "https://aden.example".to_owned(),
        })
        .unwrap();
        let first_saved = save_current_server(&database, first).await.unwrap();

        let same_server = validate_current_server_input(CurrentServerInput {
            name: "Aden Classic".to_owned(),
            url: "https://aden.example/community".to_owned(),
        })
        .unwrap();
        let same_server_saved = save_current_server(&database, same_server).await.unwrap();
        assert_eq!(first_saved.started_at, same_server_saved.started_at);

        let next_server = validate_current_server_input(CurrentServerInput {
            name: "Elmore".to_owned(),
            url: "https://elmore.example".to_owned(),
        })
        .unwrap();
        save_current_server(&database, next_server).await.unwrap();

        let state = load_public_server_state(&database).await.unwrap();
        assert_eq!(state.current.as_ref().unwrap().name, "Elmore");
        assert_eq!(state.history.len(), 1);
        assert_eq!(state.history[0].name, "Aden Classic");
        assert_eq!(state.history[0].url, "https://aden.example/community");

        clear_server_history(&database).await.unwrap();
        let state = load_public_server_state(&database).await.unwrap();
        assert!(state.history.is_empty());
        assert_eq!(state.current.unwrap().name, "Elmore");
    }

    #[actix_web::test]
    async fn admin_routes_reject_unauthenticated_and_cross_origin_requests() {
        let database = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        let state = Data::new(AppState {
            config: Config {
                host: "127.0.0.1".to_owned(),
                port: 8080,
                site_origin: "http://localhost:8080".to_owned(),
                database_url: "sqlite::memory:".to_owned(),
                session_key: "test".repeat(16),
                discord_client_id: None,
                discord_client_secret: None,
                discord_redirect_uri: "http://localhost:8080/auth/discord/callback".to_owned(),
                discord_bot_token: None,
                discord_guild_id: None,
                discord_member_role_id: None,
                twitch_client_id: None,
                twitch_client_secret: None,
                twitch_channels: Vec::new(),
                admin_discord_ids: vec!["12345678901234567".to_owned()],
            },
            database,
            http: Client::new(),
            twitch_token: RwLock::new(None),
            streamers: RwLock::new(None),
            discord_members: RwLock::new(None),
        });
        let app = actix_test::init_service(
            App::new()
                .app_data(state)
                .wrap(
                    SessionMiddleware::builder(
                        CookieSessionStore::default(),
                        Key::derive_from(&[0x5a; 64]),
                    )
                    .cookie_name("kotk-session".to_owned())
                    .cookie_path("/".to_owned())
                    .cookie_secure(false)
                    .build(),
                )
                .service(admin_site_content)
                .service(discord_members)
                .service(admin_server_state)
                .service(update_current_server)
                .service(reset_server_history)
                .service(create_official_streamer),
        )
        .await;

        let private_content = actix_test::call_service(
            &app,
            actix_test::TestRequest::get()
                .uri("/api/admin/content")
                .to_request(),
        )
        .await;
        assert_eq!(
            private_content.status(),
            actix_web::http::StatusCode::UNAUTHORIZED
        );

        let unconfigured_members = actix_test::call_service(
            &app,
            actix_test::TestRequest::get()
                .uri("/api/members")
                .to_request(),
        )
        .await;
        assert_eq!(
            unconfigured_members.status(),
            actix_web::http::StatusCode::SERVICE_UNAVAILABLE
        );

        let private_server_state = actix_test::call_service(
            &app,
            actix_test::TestRequest::get()
                .uri("/api/admin/server")
                .to_request(),
        )
        .await;
        assert_eq!(
            private_server_state.status(),
            actix_web::http::StatusCode::UNAUTHORIZED
        );

        let unauthenticated_reset = actix_test::call_service(
            &app,
            actix_test::TestRequest::delete()
                .uri("/api/admin/server-history")
                .insert_header((header::ORIGIN, "http://localhost:8080"))
                .to_request(),
        )
        .await;
        assert_eq!(
            unauthenticated_reset.status(),
            actix_web::http::StatusCode::UNAUTHORIZED
        );

        let cross_origin_server_update = actix_test::call_service(
            &app,
            actix_test::TestRequest::put()
                .uri("/api/admin/server")
                .insert_header((header::ORIGIN, "https://attacker.example"))
                .set_json(serde_json::json!({
                    "name": "Aden",
                    "url": "https://aden.example"
                }))
                .to_request(),
        )
        .await;
        assert_eq!(
            cross_origin_server_update.status(),
            actix_web::http::StatusCode::FORBIDDEN
        );

        let cross_origin_write = actix_test::call_service(
            &app,
            actix_test::TestRequest::post()
                .uri("/api/admin/streamers")
                .set_json(serde_json::json!({
                    "login": "test_channel",
                    "display_name": "Test Channel",
                    "tagline": ""
                }))
                .to_request(),
        )
        .await;
        assert_eq!(
            cross_origin_write.status(),
            actix_web::http::StatusCode::FORBIDDEN
        );
    }

    #[actix_web::test]
    async fn discord_state_round_trips_through_the_session_cookie() {
        let database = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        let state = Data::new(AppState {
            config: Config {
                host: "127.0.0.1".to_owned(),
                port: 8080,
                site_origin: "http://localhost:8080".to_owned(),
                database_url: "sqlite::memory:".to_owned(),
                session_key: "test".repeat(16),
                discord_client_id: Some("test-client".to_owned()),
                discord_client_secret: Some("test-secret".to_owned()),
                discord_redirect_uri: "http://localhost:8080/auth/discord/callback".to_owned(),
                discord_bot_token: None,
                discord_guild_id: None,
                discord_member_role_id: None,
                twitch_client_id: None,
                twitch_client_secret: None,
                twitch_channels: Vec::new(),
                admin_discord_ids: Vec::new(),
            },
            database,
            http: Client::new(),
            twitch_token: RwLock::new(None),
            streamers: RwLock::new(None),
            discord_members: RwLock::new(None),
        });
        let app = actix_test::init_service(
            App::new()
                .app_data(state)
                .wrap(
                    SessionMiddleware::builder(
                        CookieSessionStore::default(),
                        Key::derive_from(&[0x5a; 64]),
                    )
                    .cookie_name("kotk-session".to_owned())
                    .cookie_path("/".to_owned())
                    .cookie_secure(false)
                    .build(),
                )
                .service(discord_login)
                .service(discord_callback),
        )
        .await;

        let login = actix_test::call_service(
            &app,
            actix_test::TestRequest::get()
                .uri("/auth/discord")
                .to_request(),
        )
        .await;
        assert_eq!(login.status(), actix_web::http::StatusCode::FOUND);
        let location = login
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        let oauth_state = Url::parse(location)
            .unwrap()
            .query_pairs()
            .find_map(|(key, value)| (key == "state").then(|| value.into_owned()))
            .unwrap();
        let cookie = login
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();

        let callback_uri = format!("/auth/discord/callback?state={oauth_state}");
        let callback = actix_test::call_service(
            &app,
            actix_test::TestRequest::get()
                .uri(&callback_uri)
                .insert_header((header::COOKIE, cookie))
                .to_request(),
        )
        .await;
        let body = actix_test::read_body(callback).await;
        assert_eq!(body, "Discord no devolvió un código de autorización.");
    }
}
