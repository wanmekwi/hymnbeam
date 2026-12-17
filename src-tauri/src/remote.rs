// Remote control from a tablet or phone on the same network.
//
// Everything else in the app talks to the back end over Tauri's own channel
// (api.rs is mounted on a custom URI scheme: no TCP, no port). This is the one
// exception: while the operator has "Remote control" turned on in Settings, a
// small web server listens on the local network and serves one page
// (frontend/remote.html) to whoever is holding the tablet.
//
// What it will do is deliberately narrow:
//   - serve that page and its font;
//   - pair a device: the six-digit PIN shown in Settings (and carried by the
//     QR code there) is exchanged once for a session token;
//   - with a token: read the song list, collections, scripture and message
//     library (api::read_only_router, GETs only), read what is on screen, and
//     ask the operator window to do something (next, blank, project a song…).
//
// It never changes anything itself. What is on screen lives in the operator
// window, so a request to change it is passed there as a `remote-action`
// event and carried out by the same functions the keyboard uses (see
// frontend/js/remote.js); the operator window reports what is on screen back
// through `remote_publish_state`, and the page waits on that with a long poll.
//
// The PIN and the tokens are kept in memory only: turning the remote off, or
// quitting, forgets every device.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    extract::{DefaultBodyLimit, Query, Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{oneshot, watch};

const PAGE: &str = include_str!("../../frontend/remote.html");
const FONT: &[u8] = include_bytes!("../../frontend/fonts/montserrat-latin.woff2");

pub const DEFAULT_PORT: u16 = 8790;
// If the port is taken, the next few are tried before giving up.
const PORT_TRIES: u16 = 10;
// Wrong PINs allowed before pairing is refused for a while. At this rate a
// six-digit PIN takes months to guess.
const PIN_TRIES: u32 = 5;
const PIN_LOCK: Duration = Duration::from_secs(60);
// How long a request for "what is on screen" waits for a change before it
// answers with what it has. Under the minute most proxies and browsers allow.
const STATE_WAIT: Duration = Duration::from_secs(25);
// What the page may ask the operator window to do. Anything else is refused
// here, before it reaches the window.
const ACTIONS: &[&str] = &[
    "step", "screen", "blank", "logo", "nav", "song", "bible", "message", "entry", "item",
];

// Called with each action a paired device asks for. In the app this emits the
// `remote-action` event to the operator window; tests collect them instead.
pub type Emit = Arc<dyn Fn(Value) + Send + Sync>;

pub struct Remote {
    inner: Mutex<Inner>,
    // Counts what the operator window has published. Requests for the state
    // wait on it.
    version: watch::Sender<u64>,
}

struct Inner {
    pin: String,
    tokens: HashSet<String>,
    wrong_pins: u32,
    locked_until: Option<Instant>,
    // What is on screen, as the operator window last described it (JSON).
    state: String,
    server: Option<Server>,
}

struct Server {
    port: u16,
    stop: oneshot::Sender<()>,
}

#[derive(Serialize, Clone)]
pub struct Status {
    pub running: bool,
    pub port: Option<u16>,
    // The address to open on the tablet, when the computer is on a network.
    pub url: Option<String>,
    // It is on a network, but one that gives it no address a tablet can reach.
    pub unreachable: bool,
    pub pin: Option<String>,
    // The address with the PIN in it, as a QR code (an SVG).
    pub qr_svg: Option<String>,
    pub devices: usize,
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::getrandom(&mut bytes).expect("the system's random numbers");
    bytes
}

fn new_pin() -> String {
    // Numbers at or above this would make the low PINs slightly likelier.
    const LIMIT: u32 = u32::MAX - u32::MAX % 1_000_000;
    loop {
        let n = u32::from_le_bytes(random_bytes::<4>());
        if n < LIMIT {
            return format!("{:06}", n % 1_000_000);
        }
    }
}

fn new_token() -> String {
    random_bytes::<16>().iter().map(|b| format!("{:02x}", b)).collect()
}

// Compares every byte whatever the first difference, so that how long a wrong
// PIN takes says nothing about how much of it was right.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// This computer's addresses on the networks it is on, likeliest first. Nothing
// is sent: connecting a UDP socket only asks the system which of its addresses
// it would send from.
fn local_addresses() -> Vec<Ipv4Addr> {
    // An address that is never assigned (it goes by the default route), then
    // the private ranges, for a network with no way out to the internet.
    ["192.0.2.1:9", "192.168.255.254:9", "10.255.255.254:9", "172.31.255.254:9"]
        .iter()
        .filter_map(|target| {
            let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
            socket.connect(target).ok()?;
            match socket.local_addr().ok()?.ip() {
                IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
                _ => None,
            }
        })
        .collect()
}

// 192.0.0.0 to 192.0.0.7 (RFC 7335): what a computer gives itself on a network
// that is IPv6 only, as some phone hotspots are, so that its own programs can
// go on using IPv4. It means nothing to any other device.
fn only_this_computers(ip: &Ipv4Addr) -> bool {
    matches!(ip.octets(), [192, 0, 0, last] if last < 8)
}

// The address to give a tablet, if there is one, and whether there is none
// although the computer is on a network.
fn address_to_give(found: &[Ipv4Addr]) -> (Option<Ipv4Addr>, bool) {
    let ip = found.iter().find(|ip| !only_this_computers(ip)).copied();
    (ip, ip.is_none() && !found.is_empty())
}

fn qr_svg(text: &str) -> Option<String> {
    use qrcode::render::svg;
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    Some(
        code.render::<svg::Color>()
            .min_dimensions(220, 220)
            .dark_color(svg::Color("#000000"))
            .light_color(svg::Color("#ffffff"))
            .build(),
    )
}

impl Remote {
    pub fn new() -> Self {
        Remote {
            inner: Mutex::new(Inner {
                pin: new_pin(),
                tokens: HashSet::new(),
                wrong_pins: 0,
                locked_until: None,
                state: "null".to_string(),
                server: None,
            }),
            version: watch::channel(0).0,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Status {
        let inner = self.lock();
        let Some(server) = &inner.server else {
            return Status { running: false, port: None, url: None, unreachable: false, pin: None, qr_svg: None, devices: 0 };
        };
        let (ip, unreachable) = address_to_give(&local_addresses());
        let url = ip.map(|ip| format!("http://{}:{}/", ip, server.port));
        // The PIN rides in the fragment, which a browser keeps to itself: the
        // page reads it, pairs, and takes it out of the address.
        let qr_svg = url.as_ref().and_then(|u| qr_svg(&format!("{}#pin={}", u, inner.pin)));
        Status {
            running: true,
            port: Some(server.port),
            url,
            unreachable,
            pin: Some(inner.pin.clone()),
            qr_svg,
            devices: inner.tokens.len(),
        }
    }

    // Exchange the PIN for a token. Err(Some(seconds)): too many wrong PINs,
    // try again then. Err(None): wrong PIN.
    pub fn pair(&self, pin: &str) -> Result<String, Option<u64>> {
        let mut inner = self.lock();
        let now = Instant::now();
        if let Some(until) = inner.locked_until {
            if now < until {
                return Err(Some((until - now).as_secs().max(1)));
            }
            inner.locked_until = None;
        }
        if !same(pin.trim(), &inner.pin) {
            inner.wrong_pins += 1;
            if inner.wrong_pins >= PIN_TRIES {
                inner.wrong_pins = 0;
                inner.locked_until = Some(now + PIN_LOCK);
                return Err(Some(PIN_LOCK.as_secs()));
            }
            return Err(None);
        }
        inner.wrong_pins = 0;
        let token = new_token();
        inner.tokens.insert(token.clone());
        Ok(token)
    }

    fn knows(&self, token: &str) -> bool {
        self.lock().tokens.iter().any(|t| same(t, token))
    }

    // What is on screen, from the operator window. Waiting requests are
    // answered only if it has changed.
    pub fn publish(&self, state: &Value) {
        let text = state.to_string();
        {
            let mut inner = self.lock();
            if inner.state == text {
                return;
            }
            inner.state = text;
        }
        self.version.send_modify(|v| *v += 1);
    }

    fn snapshot(&self) -> (u64, String) {
        let inner = self.lock();
        (*self.version.borrow(), inner.state.clone())
    }

    // A new PIN and no devices: what turning the remote on, or off, means.
    fn forget_devices(&self) {
        let mut inner = self.lock();
        inner.pin = new_pin();
        inner.tokens.clear();
        inner.wrong_pins = 0;
        inner.locked_until = None;
    }

    pub async fn start(self: &Arc<Self>, emit: Emit, port: u16) -> Result<Status, String> {
        if self.lock().server.is_some() {
            return Ok(self.status());
        }
        let mut listener = None;
        let mut last_error = String::new();
        for candidate in port..port.saturating_add(PORT_TRIES) {
            match tokio::net::TcpListener::bind(("0.0.0.0", candidate)).await {
                Ok(l) => {
                    // The port it was given: the one asked for, unless that was "any".
                    let bound = l.local_addr().map(|a| a.port()).unwrap_or(candidate);
                    listener = Some((l, bound));
                    break;
                }
                Err(e) => last_error = e.to_string(),
            }
        }
        let Some((listener, port)) = listener else {
            return Err(format!("Could not open port {}: {}", port, last_error));
        };
        self.forget_devices();
        let (stop, stopped) = oneshot::channel::<()>();
        let app = router(self.clone(), emit);
        tokio::spawn(async move {
            let served = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = stopped.await;
                })
                .await;
            if let Err(e) = served {
                eprintln!("Remote control server stopped: {}", e);
            }
        });
        self.lock().server = Some(Server { port, stop });
        Ok(self.status())
    }

    pub fn stop(&self) -> Status {
        if let Some(server) = self.lock().server.take() {
            let _ = server.stop.send(());
        }
        // Tokens go at once, so a connection still open is refused; and the
        // requests waiting for a change are let go, so the server can close.
        self.forget_devices();
        self.version.send_modify(|v| *v += 1);
        self.status()
    }
}

static REMOTE: Lazy<Arc<Remote>> = Lazy::new(|| Arc::new(Remote::new()));

// ---- The web server ---------------------------------------------------------

#[derive(Clone)]
struct Ctx {
    remote: Arc<Remote>,
    emit: Emit,
}

#[derive(Deserialize)]
struct PairBody {
    #[serde(default)]
    pin: String,
}

#[derive(Deserialize)]
struct StateQuery {
    #[serde(default)]
    v: Option<u64>,
}

fn json_error(status: StatusCode, error: &str) -> Response {
    (status, Json(serde_json::json!({ "error": error }))).into_response()
}

async fn page() -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Html(PAGE)).into_response()
}

async fn font() -> Response {
    (
        [(header::CONTENT_TYPE, "font/woff2"), (header::CACHE_CONTROL, "public, max-age=86400")],
        FONT,
    )
        .into_response()
}

async fn pair(State(ctx): State<Ctx>, Json(body): Json<PairBody>) -> Response {
    match ctx.remote.pair(&body.pin) {
        Ok(token) => Json(serde_json::json!({ "token": token })).into_response(),
        Err(None) => json_error(StatusCode::UNAUTHORIZED, "wrong-pin"),
        Err(Some(seconds)) => (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({ "error": "locked", "retry_after": seconds })),
        )
            .into_response(),
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")
}

// Everything under /api but the pairing itself needs a token.
async fn require_token(State(ctx): State<Ctx>, request: Request, next: Next) -> Response {
    match bearer(request.headers()) {
        Some(token) if ctx.remote.knows(token) => next.run(request).await,
        _ => json_error(StatusCode::UNAUTHORIZED, "not-paired"),
    }
}

// What is on screen. With `v` (the version the page already has) it waits for
// a change, for a while; without, or once there is one, it answers at once.
async fn state(State(ctx): State<Ctx>, Query(q): Query<StateQuery>) -> Response {
    let mut changes = ctx.remote.version.subscribe();
    let have = *changes.borrow_and_update();
    if q.v == Some(have) {
        let _ = tokio::time::timeout(STATE_WAIT, changes.changed()).await;
    }
    let (v, state) = ctx.remote.snapshot();
    (
        [(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "no-store")],
        format!("{{\"v\":{},\"state\":{}}}", v, state),
    )
        .into_response()
}

async fn action(State(ctx): State<Ctx>, Json(body): Json<Value>) -> Response {
    let known = body
        .get("action")
        .and_then(Value::as_str)
        .is_some_and(|name| ACTIONS.contains(&name));
    if !known || !body.is_object() {
        return json_error(StatusCode::BAD_REQUEST, "unknown-action");
    }
    (ctx.emit)(body);
    (StatusCode::ACCEPTED, Json(serde_json::json!({ "ok": true }))).into_response()
}

pub fn router(remote: Arc<Remote>, emit: Emit) -> Router {
    let ctx = Ctx { remote, emit };
    let paired = crate::api::read_only_router()
        .route("/state", get(state))
        .route("/action", post(action))
        .route_layer(middleware::from_fn_with_state(ctx.clone(), require_token));
    Router::new()
        .route("/", get(page))
        .route("/font.woff2", get(font))
        .route("/api/pair", post(pair))
        .nest("/api", paired)
        // An action is a few dozen bytes; nothing here takes an upload.
        .layer(DefaultBodyLimit::max(16 * 1024))
        .with_state(ctx)
}

// ---- Commands for the operator window ---------------------------------------

#[tauri::command]
pub async fn remote_start(app: tauri::AppHandle, port: Option<u16>) -> Result<Status, String> {
    use tauri::{Emitter, Manager};
    let emit: Emit = Arc::new(move |action: Value| {
        if let Some(operator) = app.get_webview_window("operator") {
            let _ = operator.emit("remote-action", action.to_string());
        }
    });
    REMOTE.start(emit, port.unwrap_or(DEFAULT_PORT)).await
}

#[tauri::command]
pub fn remote_stop() -> Status {
    REMOTE.stop()
}

#[tauri::command]
pub fn remote_status() -> Status {
    REMOTE.status()
}

#[tauri::command]
pub fn remote_publish_state(state: Value) {
    REMOTE.publish(&state);
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use tower::ServiceExt;

    struct Rig {
        remote: Arc<Remote>,
        asked: Arc<Mutex<Vec<Value>>>,
    }

    impl Rig {
        fn new() -> Self {
            Rig { remote: Arc::new(Remote::new()), asked: Arc::new(Mutex::new(Vec::new())) }
        }

        fn pin(&self) -> String {
            self.remote.lock().pin.clone()
        }

        fn wrong_pin(&self) -> String {
            if self.pin() == "000000" { "000001".into() } else { "000000".into() }
        }

        async fn send(&self, request: axum::http::request::Builder, body: Body) -> (StatusCode, Value) {
            let asked = self.asked.clone();
            let emit: Emit = Arc::new(move |a| asked.lock().unwrap().push(a));
            let response = router(self.remote.clone(), emit)
                .oneshot(request.body(body).unwrap())
                .await
                .unwrap();
            let status = response.status();
            let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
        }

        async fn get(&self, path: &str, token: Option<&str>) -> (StatusCode, Value) {
            let mut request = Request::get(path);
            if let Some(token) = token {
                request = request.header("authorization", format!("Bearer {}", token));
            }
            self.send(request, Body::empty()).await
        }

        async fn post(&self, path: &str, token: Option<&str>, body: Value) -> (StatusCode, Value) {
            let mut request = Request::post(path).header("content-type", "application/json");
            if let Some(token) = token {
                request = request.header("authorization", format!("Bearer {}", token));
            }
            self.send(request, Body::from(body.to_string())).await
        }

        async fn paired(&self) -> String {
            let (status, body) = self.post("/api/pair", None, serde_json::json!({ "pin": self.pin() })).await;
            assert_eq!(status, StatusCode::OK);
            body["token"].as_str().unwrap().to_string()
        }
    }

    #[tokio::test]
    async fn the_page_is_served_to_anyone_and_nothing_else_is() {
        let rig = Rig::new();
        let response = router(rig.remote.clone(), Arc::new(|_| {}))
            .oneshot(Request::get("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let html = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(String::from_utf8_lossy(&html).contains("<title>HymnBeam Remote</title>"));

        for path in ["/api/state", "/api/songs", "/api/songs/1", "/api/collections", "/api/bible/books", "/api/messages/status"] {
            assert_eq!(rig.get(path, None).await.0, StatusCode::UNAUTHORIZED, "{}", path);
            assert_eq!(rig.get(path, Some("not-a-token")).await.0, StatusCode::UNAUTHORIZED, "{}", path);
        }
        let step = serde_json::json!({ "action": "step", "dir": 1 });
        assert_eq!(rig.post("/api/action", None, step).await.0, StatusCode::UNAUTHORIZED);
        assert!(rig.asked.lock().unwrap().is_empty(), "nothing reached the operator window");
    }

    #[tokio::test]
    async fn the_pin_is_exchanged_for_a_token_that_opens_the_rest() {
        let rig = Rig::new();
        let (status, body) = rig.post("/api/pair", None, serde_json::json!({ "pin": rig.wrong_pin() })).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["error"], "wrong-pin");

        let token = rig.paired().await;
        assert_eq!(token.len(), 32);
        let (status, body) = rig.get("/api/state", Some(&token)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["state"], Value::Null, "nothing published yet");
        assert_eq!(rig.remote.status().devices, 0, "not running: status says nothing of devices");
        assert_eq!(rig.remote.lock().tokens.len(), 1);
    }

    #[tokio::test]
    async fn too_many_wrong_pins_lock_pairing_even_for_the_right_one() {
        let rig = Rig::new();
        for attempt in 1..=PIN_TRIES {
            let (status, _) = rig.post("/api/pair", None, serde_json::json!({ "pin": rig.wrong_pin() })).await;
            let expected = if attempt < PIN_TRIES { StatusCode::UNAUTHORIZED } else { StatusCode::TOO_MANY_REQUESTS };
            assert_eq!(status, expected, "attempt {}", attempt);
        }
        let (status, body) = rig.post("/api/pair", None, serde_json::json!({ "pin": rig.pin() })).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body["error"], "locked");
        assert!(body["retry_after"].as_u64().unwrap() >= 1);

        // Once the wait is over, the right PIN is taken again.
        rig.remote.lock().locked_until = Some(Instant::now() - Duration::from_secs(1));
        rig.paired().await;
    }

    #[tokio::test]
    async fn an_action_is_passed_to_the_operator_window_and_an_unknown_one_refused() {
        let rig = Rig::new();
        let token = rig.paired().await;
        let step = serde_json::json!({ "action": "step", "dir": 1 });
        assert_eq!(rig.post("/api/action", Some(&token), step.clone()).await.0, StatusCode::ACCEPTED);
        assert_eq!(*rig.asked.lock().unwrap(), vec![step]);

        for bad in [
            serde_json::json!({ "action": "delete-song", "id": 1 }),
            serde_json::json!({ "dir": 1 }),
            serde_json::json!("step"),
            serde_json::json!({ "action": 7 }),
        ] {
            assert_eq!(rig.post("/api/action", Some(&token), bad).await.0, StatusCode::BAD_REQUEST);
        }
        assert_eq!(rig.asked.lock().unwrap().len(), 1);
    }

    // The remote can read the library; it cannot change it, nor reach the
    // settings, the backups or the import and export routes at all.
    #[tokio::test]
    async fn a_paired_device_can_read_the_library_but_not_change_it() {
        let _db = crate::db::test_util::setup_temp_db();
        let rig = Rig::new();
        let token = rig.paired().await;

        let (status, songs) = rig.get("/api/songs", Some(&token)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(songs.is_array());
        assert_eq!(rig.get("/api/collections", Some(&token)).await.0, StatusCode::OK);
        assert_eq!(rig.get("/api/bible/books", Some(&token)).await.0, StatusCode::OK);

        let song = serde_json::json!({ "title": "x", "verses": [] });
        for (method, path) in [
            ("POST", "/api/songs"),
            ("PUT", "/api/songs/1"),
            ("DELETE", "/api/songs/1"),
            ("POST", "/api/collections"),
            ("DELETE", "/api/collections/1"),
            ("POST", "/api/collections/1/songs"),
            ("PUT", "/api/settings"),
            ("POST", "/api/backups"),
            ("POST", "/api/backups/x/restore"),
            ("POST", "/api/import"),
            ("POST", "/api/songs/1/restore"),
        ] {
            let request = Request::builder()
                .method(method)
                .uri(path)
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {}", token));
            let (status, _) = rig.send(request, Body::from(song.to_string())).await;
            assert!(
                status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED,
                "{} {} answered {}",
                method,
                path,
                status
            );
        }
        for path in ["/api/settings", "/api/backups", "/api/export", "/api/trash", "/api/duplicates", "/songs", "/settings"] {
            assert_eq!(rig.get(path, Some(&token)).await.0, StatusCode::NOT_FOUND, "{}", path);
        }
    }

    #[tokio::test]
    async fn the_state_waits_for_a_change_and_then_answers() {
        let rig = Rig::new();
        let token = rig.paired().await;
        rig.remote.publish(&serde_json::json!({ "live": { "text": "Amazing grace" } }));
        let (_, first) = rig.get("/api/state", Some(&token)).await;
        assert_eq!(first["state"]["live"]["text"], "Amazing grace");
        let v = first["v"].as_u64().unwrap();

        // The same again changes nothing, so a waiting request stays waiting.
        rig.remote.publish(&serde_json::json!({ "live": { "text": "Amazing grace" } }));
        assert_eq!(rig.remote.snapshot().0, v);

        let remote = rig.remote.clone();
        let later = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            remote.publish(&serde_json::json!({ "live": { "text": "Twas grace" } }));
        });
        let asked = Instant::now();
        let (_, second) = rig.get(&format!("/api/state?v={}", v), Some(&token)).await;
        later.await.unwrap();
        assert!(asked.elapsed() < Duration::from_secs(5), "answered on the change, not the timeout");
        assert_eq!(second["state"]["live"]["text"], "Twas grace");
        assert_eq!(second["v"].as_u64().unwrap(), v + 1);

        // A page with an old version is answered at once.
        let (_, stale) = rig.get(&format!("/api/state?v={}", v), Some(&token)).await;
        assert_eq!(stale["v"].as_u64().unwrap(), v + 1);
    }

    #[test]
    fn an_address_no_tablet_can_reach_is_not_given_out() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let wifi = ip("192.168.1.20");
        // On a network that is IPv6 only, whichever way it is asked.
        let ipv6_only = ip("192.0.0.2");
        assert_eq!(address_to_give(&[ipv6_only, ipv6_only]), (None, true));
        // With another network beside it, that one's is given.
        assert_eq!(address_to_give(&[ipv6_only, wifi]), (Some(wifi), false));
        assert_eq!(address_to_give(&[wifi, ipv6_only]), (Some(wifi), false));
        // On no network at all.
        assert_eq!(address_to_give(&[]), (None, false));
        // Only those eight are kept back.
        for near in ["192.0.0.8", "192.0.1.2", "192.168.0.2", "10.0.0.2", "172.20.10.2"] {
            assert_eq!(address_to_give(&[ip(near)]), (Some(ip(near)), false), "{}", near);
        }
    }

    #[tokio::test]
    async fn turning_it_on_and_off_listens_and_forgets_every_device() {
        let rig = Rig::new();
        // Port 0: whichever is free.
        let status = rig.remote.start(Arc::new(|_| {}), 0).await.unwrap();
        assert!(status.running);
        let port = rig.remote.lock().server.as_ref().unwrap().port;
        assert_eq!(status.pin.as_deref().map(str::len), Some(6));
        if let Some(url) = &status.url {
            assert!(url.starts_with("http://") && url.ends_with(&format!(":{}/", port)), "{}", url);
            assert!(status.qr_svg.as_deref().unwrap_or("").contains("<svg"));
        }
        // Over the wire, as a tablet's browser would: the page, then pairing.
        let pin = rig.pin();
        let (page, paired) = tokio::task::spawn_blocking(move || {
            let page = http(port, "GET / HTTP/1.1\r\nHost: remote\r\nConnection: close\r\n\r\n");
            let body = format!("{{\"pin\":\"{}\"}}", pin);
            let paired = http(
                port,
                &format!(
                    "POST /api/pair HTTP/1.1\r\nHost: remote\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                ),
            );
            (page, paired)
        })
        .await
        .unwrap();
        assert!(page.starts_with("HTTP/1.1 200"), "{}", &page[..page.len().min(80)]);
        assert!(page.contains("<title>HymnBeam Remote</title>"));
        assert!(paired.starts_with("HTTP/1.1 200") && paired.contains("\"token\""), "{}", paired);
        assert_eq!(rig.remote.status().devices, 1);

        let token = rig.remote.pair(&rig.pin()).unwrap();
        assert_eq!(rig.remote.status().devices, 2);
        let pin_before = rig.pin();

        let stopped = rig.remote.stop();
        assert!(!stopped.running);
        assert!(!rig.remote.knows(&token), "the device is forgotten");
        // (One time in a million the new PIN is the old one.)
        let _ = pin_before;
        assert!(rig.remote.lock().server.is_none());
    }

    // In the app, turning it on is a Tauri command, which runs on Tauri's own
    // runtime rather than a test's: the listener must open and serve there too.
    #[test]
    fn it_starts_on_the_runtime_the_app_runs_its_commands_on() {
        let rig = Rig::new();
        let status = tauri::async_runtime::block_on(rig.remote.start(Arc::new(|_| {}), 0)).unwrap();
        assert!(status.running);
        let port = status.port.unwrap();
        assert_ne!(port, 0, "the port it was given, not the \"any\" it asked for");
        let page = http(port, "GET / HTTP/1.1\r\nHost: remote\r\nConnection: close\r\n\r\n");
        assert!(page.starts_with("HTTP/1.1 200"), "{}", &page[..page.len().min(80)]);
        let refused = http(port, "GET /api/songs HTTP/1.1\r\nHost: remote\r\nConnection: close\r\n\r\n");
        assert!(refused.starts_with("HTTP/1.1 401"), "{}", &refused[..refused.len().min(80)]);
        rig.remote.stop();
    }

    // One request, written and read whole, on a plain socket.
    fn http(port: u16, request: &str) -> String {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);
        response
    }

    #[test]
    fn pins_are_six_digits_and_tokens_are_not_repeated() {
        for _ in 0..200 {
            let pin = new_pin();
            assert!(pin.len() == 6 && pin.bytes().all(|b| b.is_ascii_digit()), "{}", pin);
        }
        assert_ne!(new_token(), new_token());
        assert!(same("123456", "123456"));
        assert!(!same("123456", "123457"));
        assert!(!same("123456", "12345"));
    }
}
