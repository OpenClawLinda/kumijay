//! `kumi serve --ui`: who the panel's server lets in, what it writes down, and what the panel and the session say to
//! each other through it. No DAW, no model, no sign-in: a fake session answers, as the screen's tests use one.
use futures::{SinkExt, StreamExt};
use kumi::serve::ui::{
    self,
    protocol::{FocusView, ServerMessage},
    UiOptions,
};
use kumi_agent::core::contracts::SessionStatus;
use kumi_agent::core::contracts::*;
use kumi_agent::core::jobs::{JobDetail, JobStatus};
use kumi_agent::core::protocol::{
    models_answer, models_view, op, provider_name, Capabilities, HandleSide, ModelsView, Op, Reply, SessionHandle,
};
use kumi_ai::providers::ProviderId;
use kumi_common::abort::Signal;
use kumi_types::contracts::{ChangeFamily, ChangeRecord, ChangeState, LibraryStatus};
use kumi_types::errors::RuntimeError;
use std::cell::RefCell;
use std::rc::Rc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::protocol::Message;

#[path = "../support/models.rs"]
mod models;

/// A session that keeps what it was asked, answers the few requests the panel makes, and says what a test tells it to.
#[derive(Default)]
struct Fake {
    asked: RefCell<Vec<Op>>,
    heard: RefCell<Option<Rc<dyn Fn(SessionEvent)>>>,
    /// What `TakeBackPlan` answers: the panel's action rows.
    history: RefCell<Vec<Requested>>,
    /// The changes undone, by id.
    undone: RefCell<Vec<String>>,
    /// Why the next prompt is refused before any turn of its begins, in the session's words; None takes it.
    refuses: RefCell<Option<&'static str>>,
    /// The prompts taken and not answered yet, oldest first: a `Submit` is answered once its turn is over, as the session's.
    taken: RefCell<Vec<tokio::sync::oneshot::Sender<Result<(), RuntimeError>>>>,
    /// What a prompt has it say at once, before it answers it: for one on a thread of its own, which no test reaches.
    script: RefCell<Option<Vec<SessionEvent>>>,
    /// Its models and sign-ins, where it has any.
    models: RefCell<Option<Rc<models::FakeModels>>>,
}
impl Fake {
    fn new() -> Rc<Fake> {
        Rc::new(Fake::default())
    }
    /// Says `event` to whoever listens, as the session does between its replies.
    fn say(&self, event: SessionEvent) {
        let heard = self.heard.borrow().clone();
        if let Some(heard) = heard {
            heard(event);
        }
    }
    /// A whole answer, as a turn's events arrive: two pieces of words and the turn's end.
    fn answer(&self, pieces: [&str; 2]) {
        for text in pieces {
            self.say(SessionEvent::Kernel(KernelEvent::Text { text: text.into() }));
        }
        self.ends(completed());
    }
    /// A turn's last event, and the answer to the prompt that asked for it behind it.
    fn ends(&self, last: SessionEvent) {
        self.say(last);
        self.replies(0, Ok(()));
    }
    /// Answers the prompt `at` this place among those waiting.
    fn replies(&self, at: usize, reply: Result<(), &'static str>) {
        let _ = self.taken.borrow_mut().remove(at).send(reply.map_err(RuntimeError::plain));
    }
    fn controls(&self) -> Option<Rc<dyn kumi::models::ModelController>> {
        self.models.borrow().clone().map(|models| models as _)
    }
    fn names(&self) -> Vec<&'static str> {
        self.asked.borrow().iter().map(|op| op.name()).collect()
    }
}
#[async_trait::async_trait(?Send)]
impl SessionHandle for Fake {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn can_show(&self, _: BodyKind) -> bool {
        false
    }
    fn status(&self) -> SessionStatus {
        SessionStatus { state: TurnState::Idle, connection: ConnectionState::Connected, turns: 0, max_turns: None, observation: None }
    }
    fn answering_fallback(&self) -> Option<String> {
        None
    }
    fn library(&self) -> Option<LibraryStatus> {
        None
    }
    fn open_set(&self) -> Option<String> {
        None
    }
    fn jobs(&self) -> Vec<JobStatus> {
        vec![]
    }
    fn job(&self, _: u32) -> Option<JobDetail> {
        None
    }
    fn can_background(&self) -> bool {
        false
    }
    fn models(&self) -> Option<ModelsView> {
        models_view(self.controls())
    }
    fn provider_name(&self, id: &str) -> String {
        provider_name(self.controls(), id)
    }
    fn cloud_provider(&self, id: &str) -> Option<ProviderId> {
        ProviderId::parse(id)
    }
    fn context_window(&self, _: &str) -> Option<f64> {
        None
    }
    fn listen(&self, on_event: Rc<dyn Fn(SessionEvent)>) {
        *self.heard.borrow_mut() = Some(on_event);
    }
    async fn send(&self, op: Op) -> Result<Reply, RuntimeError> {
        self.asked.borrow_mut().push(op.clone());
        if self.controls().is_some() {
            if let Some(answer) = models_answer(&op, self.controls(), &HandleSide::new()).await {
                return answer;
            }
        }
        Ok(match op {
            Op::Cancel(_) => Reply::Cancel(()),
            Op::Submit(_) => match self.refuses.take() {
                Some(why) => return Err(RuntimeError::plain(why)),
                None => {
                    if let Some(said) = self.script.borrow().clone() {
                        said.into_iter().for_each(|event| self.say(event));
                        return Ok(Reply::Submit(()));
                    }
                    let (reply, replied) = tokio::sync::oneshot::channel();
                    self.taken.borrow_mut().push(reply);
                    return replied.await.expect("the test answers it").map(Reply::Submit);
                }
            },
            Op::TakeBackPlan(_) => Reply::TakeBackPlan(self.history.borrow().clone()),
            Op::Providers(_) => Reply::Providers(vec![]),
            Op::Undo(op::Undo { id }) => {
                let id = id.unwrap_or_default();
                let found = self.history.borrow().iter().any(|request| request.changes.iter().any(|change| change.id == id));
                if !found {
                    return Err(RuntimeError::plain("There's no such change to undo."));
                }
                self.undone.borrow_mut().push(id.clone());
                Reply::Undo(Some(change_of(&id, ChangeState::Undone)))
            }
            other => return Err(RuntimeError::plain(format!("the fake session doesn't answer {}", other.name()))),
        })
    }
    fn tell(&self, op: Op) {
        self.asked.borrow_mut().push(op);
    }
}

fn change_of(id: &str, state: ChangeState) -> ChangeRecord {
    ChangeRecord {
        id: id.into(),
        family: ChangeFamily::Tempo,
        title: "Tempo 120 → 124 BPM".into(),
        track: None,
        from: Some(120.0),
        to: Some(124.0),
        range: None,
        colors: None,
        clip: None,
        devices: None,
        state,
        score: None,
        note: None,
        at: 1_700_000_000_000,
        picture: None,
        batch: None,
    }
}

/// A server with a fake session behind it, and what ends it.
fn completed() -> SessionEvent {
    SessionEvent::TurnComplete { result: TurnResult { stop_reason: StopReason::Completed, usage: None }, elapsed_ms: 12 }
}
fn failed() -> SessionEvent {
    SessionEvent::Error { message: "Inference failed".into(), kind: None, provider: None }
}
fn idle() -> SessionEvent {
    SessionEvent::State { state: TurnState::Idle }
}
fn words(text: &str) -> SessionEvent {
    SessionEvent::Kernel(KernelEvent::Text { text: text.into() })
}
const ENDED: ServerMessage = ServerMessage::TurnDone { usage: None };

struct Panel {
    ui: Rc<ui::Ui>,
    session: Rc<Fake>,
    signal: Signal,
    _home: tempfile::TempDir,
}
impl Panel {
    async fn open() -> Panel {
        Panel::open_with(None).await
    }
    /// A server with the panel's own files in `panel`, as they're built.
    async fn open_with(panel: Option<std::path::PathBuf>) -> Panel {
        Panel::open_beating(panel, None).await
    }
    /// A server that asks a panel whether it is still there every `heartbeat_ms`.
    async fn open_beating(panel: Option<std::path::PathBuf>, heartbeat_ms: Option<u64>) -> Panel {
        let session = Fake::new();
        Panel::serving(session.clone(), session, panel, heartbeat_ms).await
    }
    /// A server for the session behind `handle`; `session` is the fake a test speaks through, where it can reach it.
    async fn serving(
        handle: Rc<dyn SessionHandle>,
        session: Rc<Fake>,
        panel: Option<std::path::PathBuf>,
        heartbeat_ms: Option<u64>,
    ) -> Panel {
        let home = tempfile::tempdir().unwrap();
        let signal = Signal::new();
        let ui =
            ui::start(UiOptions { session: handle.clone(), home: home.path().to_path_buf(), panel, heartbeat_ms, signal: signal.clone() })
                .await
                .unwrap();
        // What the owner of the session does: it keeps the session's one listener and passes what it hears to the
        // server, which never takes that listener away (the screen's is the screen's).
        {
            let said = ui.clone();
            handle.listen(Rc::new(move |event| said.say(&event)));
        }
        Panel { ui, session, signal, _home: home }
    }
    /// What `/health` answers a panel that asks it.
    async fn health(&self) -> String {
        let (port, token) = (self.ui.port, self.ui.token());
        self.http(&format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"))
            .await
    }
    /// One HTTP request, written by hand, and the answer's first line.
    async fn http(&self, request: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.ui.port)).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        stream.flush().await.unwrap();
        // Read until the answer is whole: its head and, where it has one, the body its length names. A 101 keeps the
        // connection open, so reading to the end would wait on a clock instead of on the answer.
        let mut said = Vec::new();
        let mut byte = [0u8; 1024];
        loop {
            let whole = String::from_utf8_lossy(&said);
            if let Some((head, body)) = whole.split_once("\r\n\r\n") {
                let length: usize = head
                    .lines()
                    .find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:").map(|n| n.trim().to_string()))
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                if body.len() >= length {
                    break;
                }
            }
            match tokio::time::timeout(std::time::Duration::from_secs(5), stream.read(&mut byte)).await {
                Ok(Ok(0)) | Err(_) => break,
                Ok(Ok(got)) => said.extend_from_slice(&byte[..got]),
                Ok(Err(_)) => break,
            }
        }
        String::from_utf8_lossy(&said).to_string()
    }
    /// A panel's socket, with the token in its header.
    /// A panel's socket once the one before it has gone: the server gives the session back as that socket ends, and
    /// this waits for it rather than taking a slot and dropping it.
    async fn connect_soon(&self) -> tokio_tungstenite::WebSocketStream<TcpStream> {
        for _ in 0..200 {
            if let Ok(mut socket) = self.try_connect().await {
                let ready = hears(&mut socket, 1).await;
                assert!(matches!(ready[0], ServerMessage::Ready { daemon: true, .. }), "a panel is greeted: {ready:?}");
                return socket;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the session was never given back")
    }
    /// A panel's socket, past the `ready` every one opens with.
    async fn connect(&self) -> tokio_tungstenite::WebSocketStream<TcpStream> {
        let mut socket = self.try_connect().await.expect("the panel is let in");
        let ready = hears(&mut socket, 1).await;
        assert!(matches!(ready[0], ServerMessage::Ready { daemon: true, .. }), "a panel is greeted: {ready:?}");
        socket
    }
    async fn try_connect(&self) -> Result<tokio_tungstenite::WebSocketStream<TcpStream>, String> {
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        let mut request = format!("ws://127.0.0.1:{}/ws", self.ui.port).into_client_request().unwrap();
        let token = format!("Bearer {}", self.ui.token());
        request.headers_mut().insert("authorization", token.parse().unwrap());
        let stream = TcpStream::connect(("127.0.0.1", self.ui.port)).await.unwrap();
        match tokio_tungstenite::client_async(request, stream).await {
            Ok((socket, _)) => Ok(socket),
            Err(error) => Err(error.to_string()),
        }
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.signal.cancel();
    }
}

/// The next messages the panel hears, as many as asked for.
async fn hears(socket: &mut tokio_tungstenite::WebSocketStream<TcpStream>, count: usize) -> Vec<ServerMessage> {
    let mut heard = Vec::new();
    while heard.len() < count {
        let next = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next()).await;
        match next {
            Ok(Some(Ok(Message::Text(text)))) => heard.push(serde_json::from_str(&text).expect("a message the panel knows")),
            Ok(Some(Ok(_))) => continue,
            other => panic!("the panel heard nothing more: {other:?}"),
        }
    }
    heard
}

async fn says(socket: &mut tokio_tungstenite::WebSocketStream<TcpStream>, value: serde_json::Value) {
    socket.send(Message::Text(value.to_string().into())).await.unwrap();
}

/// Nothing else is waiting for the panel: what it asks next is answered next.
async fn hears_no_more(socket: &mut tokio_tungstenite::WebSocketStream<TcpStream>) {
    says(socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(socket, 1).await, [ServerMessage::Focus { focus: None }]);
}
/// A prompt sent, and taken by the server: messages are read in order, so the answer to the next says so.
async fn prompts(socket: &mut tokio_tungstenite::WebSocketStream<TcpStream>, text: &str) {
    says(socket, serde_json::json!({"type": "prompt", "text": text})).await;
    hears_no_more(socket).await;
}

macro_rules! panel_test {
    ($name:ident, $body:block) => {
        #[tokio::test(flavor = "current_thread")]
        async fn $name() {
            tokio::task::LocalSet::new().run_until(async $body).await
        }
    };
}

panel_test!(the_panels_server_refuses_anyone_without_the_token, {
    let panel = Panel::open().await;
    let port = panel.ui.port;
    let said = panel.http(&format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")).await;
    assert!(said.starts_with("HTTP/1.1 401 Unauthorized"), "{said}");
    assert!(said.ends_with(r#"{"error":"unauthorized"}"#), "{said}");
    assert!(!said.contains(panel.ui.token()), "a refusal never carries the token");
    // A wrong token is refused the same way, and says no more than that one is needed.
    let wrong = panel
        .http(&format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n", "0".repeat(64)))
        .await;
    assert!(wrong.starts_with("HTTP/1.1 401 Unauthorized"), "{wrong}");
    // The token in the URL is kept in a cookie of this server's own, so the page itself never holds one.
    let first =
        panel.http(&format!("GET /?token={} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n", panel.ui.token())).await;
    // Not by a redirect: a browser counts one as still coming from the page that sent it here, and the device's is a
    // file, so it would keep the Strict cookie back and the panel would be refused. A page of this server's own goes on.
    assert!(first.starts_with("HTTP/1.1 200 OK"), "{first}");
    let (_, page) = first.split_once("\r\n\r\n").unwrap();
    assert!(page.contains(r#"<meta http-equiv="refresh" content="0; url=/">"#), "{first}");
    assert!(!page.contains(panel.ui.token()), "nor does the page on the way: {first}");
    assert!(first.contains(&format!("Set-Cookie: kumi_ui={}; HttpOnly; SameSite=Strict; Path=/", panel.ui.token())), "{first}");
    // The page, asked for with that cookie, says what a page from this server may do.
    let right = panel
        .http(&format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: kumi_ui={}\r\nConnection: close\r\n\r\n", panel.ui.token()))
        .await;
    assert!(right.starts_with("HTTP/1.1 200 OK"), "{right}");
    // What a page from this server may do, with its own socket named: a browser that reads 'self' as HTTP alone
    // would otherwise refuse the WebSocket the panel lives on.
    let allowed = format!("connect-src 'self' http://127.0.0.1:{port} ws://127.0.0.1:{port}");
    assert!(right.contains("Content-Security-Policy: default-src 'none'"), "{right}");
    assert!(right.contains(&allowed), "{right}");
    assert!(right.contains("script-src 'self'") && right.contains("base-uri 'none'"), "{right}");
    assert!(!right.contains(panel.ui.token()), "the page never carries the token");
    // Kumi says it is here, for the device to see before it loads anything.
    let health = panel
        .http(&format!(
            "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n",
            panel.ui.token()
        ))
        .await;
    assert!(health.starts_with("HTTP/1.1 200 OK") && health.ends_with(r#"{"ok":true}"#), "{health}");
    // Nothing else is served.
    let elsewhere = panel
        .http(&format!("GET /../auth.json?token={} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n", panel.ui.token()))
        .await;
    assert!(elsewhere.starts_with("HTTP/1.1 404 Not Found"), "{elsewhere}");
    assert!(elsewhere.ends_with(r#"{"error":"not-found"}"#), "{elsewhere}");
});

panel_test!(the_panels_server_refuses_another_origin_or_host, {
    let panel = Panel::open().await;
    let (port, token) = (panel.ui.port, panel.ui.token().to_string());
    let foreign = panel
        .http(&format!(
            "GET /?token={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://example.test\r\nConnection: close\r\n\r\n"
        ))
        .await;
    assert!(foreign.starts_with("HTTP/1.1 403 Forbidden") && foreign.ends_with(r#"{"error":"forbidden"}"#), "{foreign}");
    // A name that isn't this computer's loopback: refused before the token is even looked at.
    let rebound = panel.http(&format!("GET /?token={token} HTTP/1.1\r\nHost: kumi.example.test\r\nConnection: close\r\n\r\n")).await;
    assert!(rebound.starts_with("HTTP/1.1 403 Forbidden"), "{rebound}");
    // The page this server served is let in.
    let own = panel
        .http(&format!(
            "GET /?token={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        ))
        .await;
    assert!(own.starts_with("HTTP/1.1 200 OK"), "{own}");
});

// The panel in a device is a file's, and a browser says of a file only that it is from nowhere ("null"). So does any page
// put in a sandboxed frame: what is from nowhere gets the socket alone, and for the token it says itself, which only this
// home's files have. A cookie, which a browser adds whoever asks, counts for nothing there.
panel_test!(a_page_from_nowhere_gets_the_socket_for_the_token_it_says_and_nothing_else, {
    let panel = Panel::open().await;
    let (port, token) = (panel.ui.port, panel.ui.token().to_string());
    let ask = async |path: &str, extra: &str| {
        let upgrade = if path.starts_with("/ws") {
            "Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\nSec-WebSocket-Version: 13\r\n"
        } else {
            "Connection: close\r\n"
        };
        panel.http(&format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{upgrade}{extra}\r\n")).await
    };
    let status = |answer: String| answer.split(' ').nth(1).unwrap().to_string();
    let wrong = "0".repeat(64);
    for origin in ["null", "file://"] {
        let from = format!("Origin: {origin}\r\n");
        let cookie = format!("{from}Cookie: kumi_ui={token}\r\n");
        assert_eq!(status(ask("/ws", &from).await), "401", "{origin}: no token");
        assert_eq!(status(ask(&format!("/ws?token={wrong}"), &from).await), "401", "{origin}: another token");
        assert_eq!(status(ask("/ws", &cookie).await), "401", "{origin}: the cookie, which it needn't know");
        for path in ["/", "/health", "/assets/app.js", "/ws/", "/index.html"] {
            assert_eq!(status(ask(&format!("{path}?token={token}"), &cookie).await), "403", "{origin}: {path}");
        }
        assert_eq!(status(ask(&format!("/ws?token={token}"), &from).await), "101", "{origin}: the token");
    }
    // From nowhere or not, only this computer's own name for the server will do: a site's name can be made to lead here.
    for host in ["kumi.example.test".to_string(), format!("kumi.example.test:{port}"), "127.0.0.1:1".into()] {
        for origin in ["null", "file://"] {
            let answer = panel
                .http(&format!(
                    "GET /ws?token={token} HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\nSec-WebSocket-Version: 13\r\n\r\n"
                ))
                .await;
            assert_eq!(status(answer), "403", "{origin}, by the name {host}");
        }
    }
    // Any other page is refused with the token as well, as before.
    for origin in ["https://example.test", "http://127.0.0.1:1", "http://localhost", "NULL", "null null", "file:///x"] {
        assert_eq!(status(ask(&format!("/ws?token={token}"), &format!("Origin: {origin}\r\n")).await), "403", "{origin}");
    }
});

panel_test!(the_endpoint_file_says_where_the_server_is_and_is_the_producers_alone, {
    let panel = Panel::open().await;
    let said: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&panel.ui.endpoint).unwrap()).unwrap();
    assert_eq!(said["version"], ui::ENDPOINT_VERSION);
    assert_eq!(said["pid"], std::process::id());
    assert_eq!(said["port"], panel.ui.port);
    assert_eq!(said["url"], format!("http://127.0.0.1:{}/?token={}", panel.ui.port, panel.ui.token()));
    assert_eq!(said["ws"], format!("ws://127.0.0.1:{}/ws?token={}", panel.ui.port, panel.ui.token()));
    assert!(said["started"].as_str().is_some_and(|started| started.ends_with('Z')), "{said}");
    assert_eq!(panel.ui.token().len(), 64, "32 bytes");
    assert_eq!(panel.ui.endpoint.file_name().unwrap(), ui::ENDPOINT_FILE);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&panel.ui.endpoint).unwrap().permissions().mode() & 0o777, 0o600);
    }
    // Nothing of this run is left behind once it's over.
    panel.ui.stop();
    assert!(!panel.ui.endpoint.exists());
});

// The page the panel's device reads: one fixed path (Max can't read ui.json), and the panel itself is in it, so the device's
// browser never goes to an address that ends with this run. A page a dead Kumi left can name a port another program has by
// now, so it looks before it tells the token: the look gives away nothing, and only this run answers it.
panel_test!(the_device_page_carries_the_panel_and_looks_for_this_run_first, {
    let panel = Panel::open().await;
    let page = panel.ui.page.clone();
    assert_eq!(page.file_name().unwrap(), ui::DEVICE_PAGE);
    assert_eq!(page.parent(), panel.ui.endpoint.parent(), "it sits beside the endpoint file, in Kumi's home");
    let (said, port, token) = (std::fs::read_to_string(&page).unwrap(), panel.ui.port, panel.ui.token());
    let here = format!("http://127.0.0.1:{port}");
    let looks = said.split('"').find(|text| text.starts_with(&format!("{here}/here/"))).expect("it looks for the run that wrote it");
    assert!(!looks.contains(token), "the look carries no token");
    let look = async |path: &str| panel.http(&format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")).await;
    let seen = look(looks.strip_prefix(&here).unwrap()).await;
    assert!(seen.starts_with("HTTP/1.1 200 OK") && seen.contains("Content-Type: image/svg+xml"), "{seen}");
    assert!(!seen.contains(token), "{seen}");
    // Its size is this run's too, and the page knows it: a program that has a dead Kumi's port, and answers whatever it is
    // asked with a picture, is not taken for it.
    let kumi: serde_json::Value = said
        .lines()
        .find_map(|line| line.trim().strip_prefix(r#"<script type="application/json" id="kumi-run">"#)?.strip_suffix("</script>"))
        .map(|kumi| serde_json::from_str(kumi).unwrap())
        .expect("what the page knows of the run");
    let size = format!(r#"width="{}" height="{}""#, kumi["wide"], kumi["high"]);
    assert!(seen.contains(&size), "{size}: {seen}");
    let next = Panel::open().await;
    assert!(
        !std::fs::read_to_string(&next.ui.page).unwrap().contains(&format!(r#""wide":{}"#, kumi["wide"])) || {
            !std::fs::read_to_string(&next.ui.page).unwrap().contains(&format!(r#""high":{}"#, kumi["high"]))
        }
    );
    // It is shown to this computer's own name for it alone, as everything here is.
    let elsewhere = panel
        .http(&format!(
            "GET {} HTTP/1.1\r\nHost: elsewhere.example:{port}\r\nConnection: close\r\n\r\n",
            looks.strip_prefix(&here).unwrap()
        ))
        .await;
    assert!(elsewhere.starts_with("HTTP/1.1 403 Forbidden") && !elsewhere.contains("<svg"), "{elsewhere}");
    let another = look(&format!("/here/{}.svg", "0".repeat(32))).await;
    assert!(another.starts_with("HTTP/1.1 401 Unauthorized"), "a page of another run is not this one's: {another}");
    // While a panel has the session the picture says so, by its height: a file can't read what a server answers.
    assert_ne!(kumi["busy"], kumi["high"]);
    let socket = panel.connect().await;
    let taken = look(looks.strip_prefix(&here).unwrap()).await;
    assert!(taken.contains(&format!(r#"width="{}" height="{}""#, kumi["wide"], kumi["busy"])), "{taken}");
    drop(socket);
    // The panel is in the page, with this run's socket and nothing else of the server's to go to.
    assert_eq!(kumi["ws"], format!("ws://127.0.0.1:{port}/ws?token={token}"));
    assert!(said.contains(r#"id="composer""#), "the panel itself");
    assert!(!said.contains(&format!("{here}/?token")) && !said.contains("http-equiv=\"refresh\" content=\"0"), "{here}");
    assert!(said.contains(&format!("connect-src ws://127.0.0.1:{port};")) && !said.contains("__PORT__"), "it may reach this run alone");
    // The page carries the token, so it is the producer's alone, as the endpoint file is.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&page).unwrap().permissions().mode() & 0o777, 0o600);
        // So is the lock beside it: another account that could open it could keep the panel from them.
        let lock = page.with_file_name(ui::PANEL_LOCK);
        assert_eq!(std::fs::metadata(&lock).unwrap().permissions().mode() & 0o777, 0o600);
    }
});

// A device opened while Kumi isn't running reads the same path: a run that stops leaves a page there that waits for the
// next one, and nothing in it of its own port or token.
panel_test!(a_run_that_stops_leaves_a_page_that_waits_for_the_next, {
    let panel = Panel::open().await;
    let (page, endpoint, token) = (panel.ui.page.clone(), panel.ui.endpoint.clone(), panel.ui.token().to_string());
    panel.ui.stop();
    assert!(!endpoint.exists(), "its address went with it");
    let said = std::fs::read_to_string(&page).expect("the page stays");
    assert!(
        said.contains("Waiting for Kumi") && {
            // This very Kumi, not whichever "kumi" a terminal finds.
            let me = std::env::current_exe().unwrap();
            said.contains(&format!("<code>{} --panel</code>", me.display()))
        },
        "it says what it waits for, and how to start it: {said}"
    );
    assert!(!said.contains(&token) && !said.contains("127.0.0.1"), "{said}");
    let left: Vec<_> = std::fs::read_dir(page.parent().unwrap()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert!(left.iter().all(|name| name == ui::DEVICE_PAGE || name == ui::PANEL_LOCK), "and nothing half written beside it: {left:?}");
});

// Every start writes the page again: the port and token a browser reaches are the running server's, not an earlier
// one's, and a page a dead Kumi left is written over rather than believed.
/// Two starts in one home that look at the same moment: both find nobody serving, and only one may go on from there.
panel_test!(of_two_starts_at_once_one_has_the_panel_and_the_other_says_so, {
    let home = tempfile::tempdir().unwrap();
    // What a killed Kumi left, on a port that takes a while to say nothing: both are still looking when the other is.
    let quiet = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let stale = serde_json::json!({"version": 1, "port": quiet.local_addr().unwrap().port()});
    std::fs::write(home.path().join(ui::ENDPOINT_FILE), stale.to_string()).unwrap();
    let start = || {
        ui::start(UiOptions {
            session: Fake::new(),
            home: home.path().to_path_buf(),
            panel: None,
            heartbeat_ms: None,
            signal: Signal::new(),
        })
    };
    let (one, other) = tokio::join!(start(), start());
    let (serving, refused) = match (one, other) {
        (Ok(serving), Err(refused)) | (Err(refused), Ok(serving)) => (serving, refused.message()),
        (Ok(_), Ok(_)) => panic!("both serve"),
        (Err(one), Err(other)) => panic!("neither serves: {} / {}", one.message(), other.message()),
    };
    assert_eq!(
        refused,
        "Kumi's panel is already on, so there is nothing more to start: it opens in Kumi Panel, in your DAW. To turn it off, press Ctrl+C in the terminal window where it was started, or type /panel stop in the Kumi that is open."
    );
    let page = std::fs::read_to_string(&serving.page).unwrap();
    assert!(page.contains(&format!("127.0.0.1:{}/", serving.port)) && page.contains(serving.token()), "both files are its own");
    // Once it stops, the panel is free, though it is still there to be asked.
    serving.stop();
    let next = start().await.map_err(|error| error.message()).expect("the next one serves");
    next.stop();
});

panel_test!(every_start_rewrites_the_device_page_with_its_own_port_and_token, {
    let home = tempfile::tempdir().unwrap();
    let page = home.path().join(ui::DEVICE_PAGE);
    // What a Kumi that was killed left behind.
    std::fs::write(&page, "<!doctype html><meta http-equiv=\"refresh\" content=\"0; url=http://127.0.0.1:1/?token=stale\">").unwrap();
    let start = |signal: Signal| {
        let home = home.path().to_path_buf();
        let session = Fake::new();
        async move { ui::start(UiOptions { session, home, panel: None, heartbeat_ms: None, signal }).await.unwrap() }
    };
    let first = start(Signal::new()).await;
    let said = std::fs::read_to_string(&page).unwrap();
    assert!(said.contains(&format!("127.0.0.1:{}", first.port)) && said.contains(first.token()), "the running server's: {said}");
    assert!(!said.contains("token=stale"), "the page a dead Kumi left is gone: {said}");
    // The next run, after that one, writes the page that sends the device to it.
    let token = first.token().to_string();
    first.stop();
    let next = start(Signal::new()).await;
    assert_ne!(next.token(), token, "each run makes its own token");
    let said = std::fs::read_to_string(&page).unwrap();
    assert!(said.contains(&format!("127.0.0.1:{}", next.port)) && said.contains(next.token()), "the server now running: {said}");
    assert!(!said.contains(&token), "and nothing of the run before it: {said}");
    next.stop();
});

// Where the waiting page can't be written, as on a full disk, the run's own page stays: it looks for that run before
// anything else, and waits. With none there a device's browser shows an error of its own, and stays on it.
panel_test!(a_page_that_cannot_be_written_over_is_left_there, {
    let panel = Panel::open().await;
    let page = panel.ui.page.clone();
    let own = std::fs::read_to_string(&page).unwrap();
    // In the way of what it writes first.
    std::fs::create_dir(format!("{}.{}.tmp", page.display(), std::process::id())).unwrap();
    panel.ui.stop();
    assert!(!panel.ui.endpoint.exists());
    assert_eq!(std::fs::read_to_string(&page).ok(), Some(own));
});

// A panel that exits used to delete the endpoint file by path, taking a newer Kumi's address with it. Only
// the run the file names may take it away, and the page goes only with a file that is this run's own.
panel_test!(a_page_a_newer_kumi_owns_is_not_taken_away_by_an_older_one, {
    // A newer Kumi's file: another pid, on the same port (a pid this process doesn't have).
    let panel = Panel::open().await;
    let (page, endpoint) = (panel.ui.page.clone(), panel.ui.endpoint.clone());
    let newer = std::process::id() as u64 + 1;
    std::fs::write(
        &endpoint,
        serde_json::json!({"version": 1, "pid": newer, "port": panel.ui.port, "url": "http://127.0.0.1:1/?token=newer"}).to_string(),
    )
    .unwrap();
    let sends = std::fs::read_to_string(&page).unwrap();
    panel.ui.stop();
    assert!(endpoint.exists(), "a newer Kumi's address stays where it is");
    assert_eq!(std::fs::read_to_string(&page).unwrap(), sends, "and so does the page that sends the device to it");

    // And this run's own pid on a port it didn't bind is not this run's file either: the port is checked as well.
    let panel = Panel::open().await;
    let (page, endpoint) = (panel.ui.page.clone(), panel.ui.endpoint.clone());
    let elsewhere = u64::from(panel.ui.port) + 1;
    std::fs::write(
        &endpoint,
        serde_json::json!({"version": 1, "pid": std::process::id(), "port": elsewhere, "url": "http://127.0.0.1:1/?token=elsewhere"})
            .to_string(),
    )
    .unwrap();
    let sends = std::fs::read_to_string(&page).unwrap();
    panel.ui.stop();
    assert!(endpoint.exists(), "the file names a server this run didn't bind");
    assert_eq!(std::fs::read_to_string(&page).unwrap(), sends);

    // With no endpoint file at all, nothing says the page is this run's: it stays, as any file it can't tell is its own does.
    let panel = Panel::open().await;
    let page = panel.ui.page.clone();
    std::fs::remove_file(&panel.ui.endpoint).unwrap();
    let sends = std::fs::read_to_string(&page).unwrap();
    panel.ui.stop();
    assert_eq!(std::fs::read_to_string(&page).unwrap(), sends, "a page nothing proves is ours is not written over");
});

panel_test!(a_prompt_streams_its_words_and_says_when_the_turn_is_done, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "Add a drum bus"})).await;
    for _ in 0..200 {
        if !panel.session.names().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert_eq!(panel.session.names(), ["Submit"]);
    let Some(Op::Submit(submitted)) = panel.session.asked.borrow().first().cloned() else { panic!("not a Submit") };
    assert_eq!(submitted.input, "Add a drum bus");
    // The session answers: two pieces of words, then the end of the turn.
    panel.session.answer(["Adding ", "the bus."]);
    let heard = hears(&mut socket, 3).await;
    assert_eq!(heard[..2], [ServerMessage::TextDelta { text: "Adding ".into() }, ServerMessage::TextDelta { text: "the bus.".into() }]);
    assert!(matches!(heard[2], ServerMessage::TurnDone { usage: None }), "{:?}", heard[2]);
});

panel_test!(a_cancel_reaches_the_session_while_its_answer_is_under_way, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "Make it darker"})).await;
    panel.session.say(SessionEvent::Kernel(KernelEvent::Text { text: "Turning ".into() }));
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::TextDelta { text: "Turning ".into() }]);
    says(&mut socket, serde_json::json!({"type": "cancel"})).await;
    for _ in 0..200 {
        if panel.session.names().len() == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert_eq!(panel.session.names(), ["Submit", "Cancel"], "the cancel went while the answer was being written");
    // The session ends the turn as cancelled, and the panel hears that too.
    panel
        .session
        .ends(SessionEvent::TurnComplete { result: TurnResult { stop_reason: StopReason::Cancelled, usage: None }, elapsed_ms: 3 });
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::TurnDone { usage: None }]);
});

panel_test!(an_action_row_undoes_the_change_it_carries, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    // A change Kumi made arrives as a row the panel can undo, with the change itself.
    *panel.session.history.borrow_mut() =
        vec![Requested { at: 1, words: "Set the tempo".into(), changes: vec![change_of("c7", ChangeState::Applied)] }];
    panel.session.say(SessionEvent::Change { change: change_of("c7", ChangeState::Applied) });
    let heard = hears(&mut socket, 1).await;
    assert_eq!(
        heard,
        [ServerMessage::ActionDone { id: "c7".into(), summary: "Tempo 120 → 124 BPM".into(), change: Some("c7".into()), undoable: true }]
    );
    // The rows the panel draws come from the session's own HISTORY.
    says(&mut socket, serde_json::json!({"type": "history"})).await;
    let heard = hears(&mut socket, 1).await;
    let ServerMessage::History { rows } = &heard[0] else { panic!("{heard:?}") };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "c7");
    assert!(rows[0].undoable && rows[0].at.ends_with('Z'));
    // Undo takes that change back, by the id the row carries.
    says(&mut socket, serde_json::json!({"type": "undo", "change": "c7"})).await;
    for _ in 0..200 {
        if !panel.session.undone.borrow().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert_eq!(*panel.session.undone.borrow(), ["c7"]);
    assert_eq!(panel.session.names(), ["TakeBackPlan", "Undo"]);
    // A change that isn't there is refused in the session's own words, not dropped.
    says(&mut socket, serde_json::json!({"type": "undo", "change": "c99"})).await;
    let heard = hears(&mut socket, 1).await;
    assert!(matches!(&heard[0], ServerMessage::Error { message, .. } if message.contains("no such change")), "{heard:?}");
    // An action that changed nothing says so, and invents no id to undo.
    panel.session.say(SessionEvent::Kernel(KernelEvent::ToolEnd {
        id: "t1".into(),
        name: "read_set".into(),
        is_error: false,
        elapsed_ms: 2,
    }));
    let heard = hears(&mut socket, 1).await;
    assert_eq!(heard, [ServerMessage::ActionDone { id: "t1".into(), summary: "read_set".into(), change: None, undoable: false }]);
});

// Once Kumi is gone a panel says how to start it: it only knows what this Kumi told it as it was greeted.
panel_test!(a_panel_is_told_what_starts_the_kumi_it_talks_to, {
    let panel = Panel::open().await;
    let mut socket = panel.try_connect().await.unwrap();
    let ready = hears(&mut socket, 1).await;
    let ServerMessage::Ready { start, .. } = &ready[0] else { panic!("a panel is greeted: {ready:?}") };
    let me = std::env::current_exe().unwrap();
    assert_eq!(start.as_deref(), Some(format!("{} --panel", me.display()).as_str()));
});

panel_test!(a_second_panel_is_refused_while_the_first_holds_the_session, {
    let panel = Panel::open().await;
    let mut first = panel.connect().await;
    let refused = panel.try_connect().await.unwrap_err();
    assert!(refused.contains("409"), "the second panel is told why: {refused}");
    // A browser keeps that number from the page, so the page asks: the session is held, by a server that is running.
    assert!(panel.health().await.ends_with(r#"{"ok":true,"busy":true}"#));
    // The first still works.
    says(&mut first, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut first, 1).await, [ServerMessage::Focus { focus: None }]);
    // Once it closes, the next panel is let in.
    first.close(None).await.unwrap();
    for _ in 0..200 {
        if panel.health().await.ends_with(r#"{"ok":true}"#) {
            panel.connect().await;
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the session was never given back");
});

panel_test!(the_panel_hears_what_the_producer_is_looking_at, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: None }]);
    // What the session says it is, the panel is told, and asking again gives the same.
    let focus = LiveFocus { track: Some(FocusTrack { name: "Drum bus".into(), color: None, kind: None }), ..Default::default() };
    panel.session.say(SessionEvent::Focus { focus: Some(focus.clone()) });
    let shown = FocusView { kind: "track".into(), name: Some("Drum bus".into()) };
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: Some(shown.clone()) }]);
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: Some(shown) }]);
});

/// The panel's messages as they go over the wire, up to and with the first that `last` holds for.
async fn hears_until(
    socket: &mut tokio_tungstenite::WebSocketStream<TcpStream>,
    last: impl Fn(&serde_json::Value) -> bool,
) -> Vec<serde_json::Value> {
    let mut heard = vec![];
    while !heard.last().is_some_and(&last) {
        heard.push(serde_json::to_value(hears(socket, 1).await.remove(0)).unwrap());
    }
    heard
}
/// A panel over a session signed in to ChatGPT and Claude, with a model server that runs and one that doesn't.
async fn with_models() -> (Panel, Rc<models::FakeModels>, tokio_tungstenite::WebSocketStream<TcpStream>) {
    let panel = Panel::open().await;
    let fake = models::FakeModels::catalog();
    fake.signed_in.borrow_mut().insert(ProviderId::parse("anthropic").unwrap());
    {
        let mut lists = fake.lists.borrow_mut();
        let claude = lists.get_mut("anthropic").unwrap();
        for model in claude.iter_mut() {
            model.line = Some("sonnet".into());
        }
        lists.insert("ollama".into(), serde_json::from_value(serde_json::json!([{"id":"ollama/qwen3:8b","provider":"ollama","model":"qwen3:8b","name":"qwen3:8b","efforts":[],"tools":false}])).unwrap());
    }
    let server = |id: &str, name: &str, running| kumi::models::LocalStatus {
        id: id.into(),
        name: name.into(),
        r#where: "on this computer".into(),
        running,
        start: None,
    };
    *fake.local.borrow_mut() = vec![server("ollama", "Ollama", true), server("lmstudio", "LM Studio", false)];
    *panel.session.models.borrow_mut() = Some(fake.clone());
    let socket = panel.connect().await;
    (panel, fake, socket)
}
fn done(said: &serde_json::Value) -> bool {
    said["type"] == "models" && said["done"] == true
}

panel_test!(the_panel_lists_the_models_of_the_services_signed_in_to_and_no_others, {
    let (_panel, _fake, mut socket) = with_models().await;
    says(&mut socket, serde_json::json!({"type": "models"})).await;
    let heard = hears_until(&mut socket, done).await;
    assert_eq!(heard[0]["services"][0]["state"], "reading", "shown at once, before any service answers: {heard:?}");
    assert_eq!(
        heard.last().unwrap(),
        &serde_json::json!({"type": "models", "done": true,
            "using": {"id": "openai-codex/gpt-6-astra", "name": "GPT-6 Astra", "service": "ChatGPT"},
            "services": [
                {"id": "openai-codex", "name": "ChatGPT", "state": "listed", "models": [
                    {"id": "openai-codex/gpt-6-astra", "name": "GPT-6 Astra", "detail": "Frontier model for complex work"},
                    {"id": "openai-codex/gpt-6-luna", "name": "GPT-6 Luna", "detail": "Fast and light"}]},
                {"id": "anthropic", "name": "Anthropic", "state": "listed", "models": [
                    {"id": "anthropic/claude-sonnet-5-5", "name": "Claude Sonnet 5.5"},
                    {"id": "anthropic/claude-haiku-4-5", "name": "Claude Haiku 4.5", "older": true}]},
                {"id": "ollama", "name": "Ollama", "state": "listed", "models": [
                    {"id": "ollama/qwen3:8b", "name": "qwen3:8b", "detail": "chat only"}]}]})
    );
});

panel_test!(a_panel_with_no_service_is_told_there_is_none, {
    let panel = Panel::open().await;
    *panel.session.models.borrow_mut() = Some(Rc::new(models::FakeModels::default()));
    let mut socket = panel.connect().await;
    says(&mut socket, serde_json::json!({"type": "models"})).await;
    let heard = hears_until(&mut socket, done).await;
    assert_eq!(heard.last().unwrap(), &serde_json::json!({"type": "models", "services": [], "done": true}));
    // A prompt then fails for want of a model, and the panel can tell that from any other failure.
    let why = "Choose a model to talk to in the list at the top right.";
    let said = "Choose a model to talk to: type /model.".to_string();
    let wants = SessionEvent::Error { message: said, kind: Some(kumi_types::errors::FailureKind::Config), provider: None };
    panel.session.say(wants.clone());
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Error { kind: "no-model".into(), message: why.into() }]);
    // With one chosen, the same kind of failure is about something else.
    *panel.session.models.borrow_mut() = Some(models::FakeModels::catalog());
    panel.session.say(wants);
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Error { kind: "internal".into(), message: why.into() }]);
});

panel_test!(a_service_slow_to_list_its_models_holds_nothing_up, {
    let (panel, fake, mut socket) = with_models().await;
    let held = Rc::new(tokio::sync::Notify::new());
    fake.held.borrow_mut().insert("anthropic".into(), held.clone());
    says(&mut socket, serde_json::json!({"type": "models"})).await;
    // The other services' models come meanwhile, and Stop reaches the session.
    let read = |said: &serde_json::Value| said["services"].as_array().is_some_and(|s| s.len() == 3 && s[2]["state"] == "listed");
    let heard = hears_until(&mut socket, read).await;
    assert_eq!(heard.last().unwrap()["services"][1]["state"], "reading");
    assert_eq!(heard.last().unwrap()["done"], false);
    says(&mut socket, serde_json::json!({"type": "cancel"})).await;
    hears_no_more(&mut socket).await;
    assert_eq!(panel.session.names().last(), Some(&"Cancel"));
    // Asked again, only the newest ask goes on answering: one end, however many asks there were.
    says(&mut socket, serde_json::json!({"type": "models", "refresh": true})).await;
    hears_until(&mut socket, read).await;
    held.notify_waiters();
    hears_until(&mut socket, done).await;
    hears_no_more(&mut socket).await;
});

panel_test!(a_service_that_refuses_the_sign_in_says_so_beside_the_others, {
    let (_panel, fake, mut socket) = with_models().await;
    let held = Rc::new(tokio::sync::Notify::new());
    fake.held.borrow_mut().insert("anthropic".into(), held.clone());
    says(&mut socket, serde_json::json!({"type": "models"})).await;
    hears_until(&mut socket, |said| said["services"].as_array().is_some_and(|s| s.len() == 3)).await;
    fake.signed_in.borrow_mut().remove(&ProviderId::parse("anthropic").unwrap());
    held.notify_waiters();
    let heard = hears_until(&mut socket, done).await;
    let services = &heard.last().unwrap()["services"];
    assert_eq!((&services[0]["state"], &services[1]["state"]), (&"listed".into(), &"refused".into()));
    assert_eq!(services[1]["models"], serde_json::json!([]));
    let login = services[1]["login"].as_str().unwrap();
    assert!(login.starts_with(std::env::current_exe().unwrap().to_str().unwrap()) && login.ends_with(" login anthropic"), "{login}");
    assert_eq!(services[0].get("login"), None, "only where it's needed");
});

panel_test!(a_model_chosen_in_the_panel_is_the_sessions_from_the_next_message, {
    let (panel, fake, mut socket) = with_models().await;
    says(&mut socket, serde_json::json!({"type": "models"})).await;
    hears_until(&mut socket, done).await;
    fake.notes.borrow_mut().insert("ollama/qwen3:8b".into(), "It can only talk.".into());
    let luna = serde_json::json!({"id": "openai-codex/gpt-6-luna", "name": "GPT-6 Luna", "service": "ChatGPT"});
    let choose = |model: &str| serde_json::json!({"type": "model", "model": model});
    says(&mut socket, choose("openai-codex/gpt-6-luna")).await;
    let said = hears_until(&mut socket, |_| true).await;
    assert_eq!(said, [serde_json::json!({"type": "model", "using": luna})]);
    assert_eq!(fake.model.borrow().as_deref(), Some("openai-codex/gpt-6-luna"));
    // The one in use already is answered too, and a note comes with the one it's about.
    says(&mut socket, choose("openai-codex/gpt-6-luna")).await;
    assert_eq!(hears_until(&mut socket, |_| true).await, [serde_json::json!({"type": "model", "using": luna})]);
    says(&mut socket, choose("ollama/qwen3:8b")).await;
    let using = serde_json::json!({"id": "ollama/qwen3:8b", "name": "qwen3:8b", "service": "Ollama"});
    let said = hears_until(&mut socket, |_| true).await;
    assert_eq!(said, [serde_json::json!({"type": "model", "using": using, "note": "It can only talk."})]);
    // Nothing of a choice ends the answer to a prompt.
    prompts(&mut socket, "louder").await;
    says(&mut socket, choose("openai-codex/gpt-6-luna")).await;
    assert_eq!(hears_until(&mut socket, |_| true).await, [serde_json::json!({"type": "model", "using": luna})]);
    panel.session.answer(["Louder", "."]);
    assert_eq!(hears(&mut socket, 3).await.last(), Some(&ENDED));
});

panel_test!(a_choice_that_fails_says_why_and_which_model_is_still_in_use, {
    let (panel, fake, mut socket) = with_models().await;
    let astra = serde_json::json!({"id": "openai-codex/gpt-6-astra", "name": "GPT-6 Astra", "service": "ChatGPT"});
    let choose = |model: &str| serde_json::json!({"type": "model", "model": model});
    // One no list showed never reaches the session.
    says(&mut socket, choose("anthropic/claude-sonnet-5-5")).await;
    let said = hears_until(&mut socket, |_| true).await.remove(0);
    assert_eq!((&said["type"], &said["using"]), (&"model.failed".into(), &astra), "{said}");
    assert!(!panel.session.names().contains(&"ChooseModel"));
    says(&mut socket, serde_json::json!({"type": "models"})).await;
    hears_until(&mut socket, done).await;
    *fake.refuses.borrow_mut() = Some("Kumi couldn't save it.");
    says(&mut socket, choose("openai-codex/gpt-6-luna")).await;
    let failed = |model: &str, kind: &str, message: &str| serde_json::json!({"type": "model.failed", "model": model, "kind": kind, "message": message, "using": astra});
    let said = hears_until(&mut socket, |_| true).await;
    assert_eq!(said, [failed("openai-codex/gpt-6-luna", "internal", "Kumi couldn't save it.")]);
    // Signed out since it was listed.
    fake.signed_in.borrow_mut().remove(&ProviderId::parse("anthropic").unwrap());
    says(&mut socket, choose("anthropic/claude-sonnet-5-5")).await;
    let said = hears_until(&mut socket, |_| true).await;
    assert_eq!(said, [failed("anthropic/claude-sonnet-5-5", "auth", "Not signed in to Anthropic.")]);
});

panel_test!(a_panel_is_greeted_with_its_model_and_how_to_sign_this_very_kumi_in, {
    let (panel, _fake, socket) = with_models().await;
    drop(socket);
    let mut next = loop {
        match panel.try_connect().await {
            Ok(socket) => break socket,
            Err(_) => tokio::time::sleep(std::time::Duration::from_millis(10)).await,
        }
    };
    let ready = hears_until(&mut next, |_| true).await.remove(0);
    assert_eq!(ready["using"], serde_json::json!({"id": "openai-codex/gpt-6-astra", "name": "GPT-6 Astra", "service": "ChatGPT"}));
    let (start, login) = (ready["start"].as_str().unwrap(), ready["login"].as_str().unwrap());
    assert_eq!(login, start.replace(" --panel", " login"));
});

panel_test!(the_panel_is_never_sent_to_a_command_it_doesnt_have, {
    let (panel, fake, mut socket) = with_models().await;
    // Kumi's own words, as its screen says them.
    for (said, heard) in [
        ("tiny embeds: choose another model with /model.", "tiny embeds: choose another model in the list at the top right."),
        ("qwen3 on Ollama can: /model chooses it.", "qwen3 on Ollama can: choose it in the list at the top right."),
        (
            "Your plan limit is reached. Choose a fallback model (/model), another model, or sign in to another provider.",
            "Your plan limit is reached. Choose another model in the list at the top right, or sign in to another provider.",
        ),
        // A file's name is a file's name.
        ("Kumi couldn't read /music/model.wav, /model-1 or ~/login/x.", "Kumi couldn't read /music/model.wav, /model-1 or ~/login/x."),
    ] {
        panel.session.say(SessionEvent::Error { message: said.into(), kind: None, provider: None });
        assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Error { kind: "internal".into(), message: heard.into() }]);
    }
    let program = std::env::current_exe().unwrap().display().to_string();
    let signs_in = format!("Sign in with /login in Kumi, or: {} login openai-codex", *kumi_types::command::KUMI);
    for said in ["Not signed in to Anthropic: add its API key with /login (or set ANTHROPIC_API_KEY).", &signs_in] {
        panel.session.say(SessionEvent::Error { message: said.into(), kind: None, provider: None });
        let heard = hears_until(&mut socket, |_| true).await.remove(0)["message"].as_str().unwrap().to_string();
        assert!(!heard.contains("/login") && heard.contains(&program) && heard.contains(" login") && heard.contains("terminal"), "{heard}");
    }
    says(&mut socket, serde_json::json!({"type": "models"})).await;
    hears_until(&mut socket, done).await;
    fake.notes.borrow_mut().insert("ollama/qwen3:8b".into(), "qwen3 can't use tools. /model chooses one that can.".into());
    says(&mut socket, serde_json::json!({"type": "model", "model": "ollama/qwen3:8b"})).await;
    let said = hears_until(&mut socket, |_| true).await.remove(0);
    assert_eq!(said["note"], "qwen3 can't use tools. Choose one that can in the list at the top right.");
    // What the model itself writes is left as it wrote it.
    panel.session.say(words("type /model"));
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::TextDelta { text: "type /model".into() }]);
});

panel_test!(the_panel_hears_a_model_chosen_in_kumis_screen, {
    use kumi::models::ModelController;
    let (panel, fake, mut socket) = with_models().await;
    fake.choose("openai-codex/gpt-6-luna").await.unwrap();
    panel.session.say(SessionEvent::ModelChanged { model: Some("openai-codex/gpt-6-luna".into()), effort: None, fast: false });
    let luna = serde_json::json!({"id": "openai-codex/gpt-6-luna", "name": "GPT-6 Luna", "service": "ChatGPT"});
    assert_eq!(hears_until(&mut socket, |_| true).await, [serde_json::json!({"type": "model", "using": luna})]);
});

panel_test!(a_message_the_panel_server_doesnt_know_is_answered_without_saying_it_back, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    says(&mut socket, serde_json::json!({"type": "quit-kumi"})).await;
    let heard = hears(&mut socket, 1).await;
    assert!(
        matches!(&heard[0], ServerMessage::Error { kind, message } if kind == "internal" && message.contains("doesn't know")),
        "{heard:?}"
    );
    // It may have been a prompt, so the panel is told that no answer is coming: it would wait for one for ever.
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::TurnDone { usage: None }]);
    // The panel's turn carries on after it.
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: None }]);
    assert!(panel.session.names().is_empty(), "nothing reached the session");
    // What it couldn't read is not said back: a message may be megabytes of a file.
    let long = "x".repeat(200_000);
    says(&mut socket, serde_json::json!({"type": "prompt", "text": {"not": long}})).await;
    let heard = hears(&mut socket, 1).await;
    let ServerMessage::Error { message, .. } = &heard[0] else { panic!("{heard:?}") };
    assert!(message.len() < 400, "it said {} characters back", message.len());
    assert!(!message.contains(&"x".repeat(400)), "it said the message back");
});

panel_test!(the_panel_is_served_its_own_files_and_nothing_near_them, {
    // As it's built: index.html beside an assets folder, inside a folder of this test's own.
    let temp = tempfile::tempdir().unwrap();
    let built = temp.path().join("dist");
    std::fs::create_dir_all(built.join("assets")).unwrap();
    std::fs::write(built.join("index.html"), "<!doctype html><title>Kumi</title>").unwrap();
    std::fs::write(built.join("assets/app.js"), "export const kumi = 1;\n").unwrap();
    std::fs::write(built.join("assets/style.css"), ":root{color:#fff}\n").unwrap();
    // A secret of the producer's, beside the panel's folder: nothing may reach it. It goes when this test does.
    std::fs::write(temp.path().join("auth.json"), "{\"token\":\"private\"}").unwrap();
    let panel = Panel::open_with(Some(built.clone())).await;
    let (port, token) = (panel.ui.port, panel.ui.token().to_string());
    let get = |path: String| {
        let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: kumi_ui={token}\r\nConnection: close\r\n\r\n");
        async move { request }
    };
    let page = panel.http(&get("/".into()).await).await;
    assert!(page.starts_with("HTTP/1.1 200 OK") && page.contains("<title>Kumi</title>"), "{page}");
    let script = panel.http(&get("/assets/app.js".into()).await).await;
    assert!(script.contains("Content-Type: text/javascript") && script.ends_with("export const kumi = 1;\n"), "{script}");
    let style = panel.http(&get("/assets/style.css".into()).await).await;
    assert!(style.contains("Content-Type: text/css") && style.contains(":root{color:#fff}"), "{style}");
    // Anything that isn't a plain file of the panel's own is a 404, and never reaches the folder above.
    for path in ["/assets/../auth.json", "/assets/sub/app.js", "/auth.json", "/assets/", "/assets/.env", "/other/app.js"] {
        let said = panel.http(&get(path.into()).await).await;
        assert!(said.starts_with("HTTP/1.1 404 Not Found"), "{path}: {said}");
        assert!(!said.contains("private"), "{path} reached the producer's own file");
    }
});

// The session speaks from two places: its handle, and whoever built it. The panel hears both.
panel_test!(the_panel_hears_the_session_whichever_way_it_speaks, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    // Through the handle, as an aside or a sign-in says things.
    panel.session.say(SessionEvent::Kernel(KernelEvent::Text { text: "from the handle".into() }));
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::TextDelta { text: "from the handle".into() }]);
    // And straight from the session, as `kumi --panel` gives it (`Ui::say`).
    panel.ui.say(&SessionEvent::Kernel(KernelEvent::Text { text: "from the session".into() }));
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::TextDelta { text: "from the session".into() }]);
    // What the session says with no panel there waits for none of it: the next panel starts clean.
    socket.close(None).await.unwrap();
    panel.ui.say(&SessionEvent::Kernel(KernelEvent::Text { text: "nobody is listening".into() }));
    let mut next = panel.connect_soon().await;
    panel.ui.say(&SessionEvent::Kernel(KernelEvent::Text { text: "this one is".into() }));
    assert_eq!(hears(&mut next, 1).await, [ServerMessage::TextDelta { text: "this one is".into() }]);
});

panel_test!(a_prompts_files_are_written_by_the_server_and_never_name_a_path, {
    use base64::Engine;
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    let data = base64::engine::general_purpose::STANDARD.encode(b"RIFF....WAVE");
    says(
        &mut socket,
        serde_json::json!({
            "type": "prompt",
            "text": "Match this",
            // The name is the panel's to show, and a path even where it tries to be one.
            "attachments": [{"name": "../../auth.json", "mime": "audio/wav", "dataBase64": data}],
        }),
    )
    .await;
    for _ in 0..200 {
        if !panel.session.names().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    let Some(Op::Submit(submitted)) = panel.session.asked.borrow().first().cloned() else { panic!("not a Submit") };
    let [file] = &submitted.attachments[..] else { panic!("{:?}", submitted.attachments) };
    assert_eq!((file.name.as_str(), file.media_type.as_str(), file.bytes), ("../../auth.json", "audio/wav", 12));
    // What the session is given is a file this server wrote, owner-only, under its own folder.
    let written = std::path::Path::new(&file.path);
    assert_eq!(std::fs::read(written).unwrap(), b"RIFF....WAVE");
    assert_eq!(written.parent().unwrap().file_name().unwrap(), "panel-files");
    assert!(!file.path.contains(".."), "{}", file.path);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(written).unwrap().permissions().mode() & 0o777, 0o600);
    }
    // Too many files, and files too big together, are refused in words, with nothing written and nothing sent.
    let many: Vec<serde_json::Value> =
        (0..11).map(|n| serde_json::json!({"name": format!("{n}.wav"), "mime": "audio/wav", "dataBase64": data})).collect();
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "Too many", "attachments": many})).await;
    let heard = hears(&mut socket, 1).await;
    assert!(matches!(&heard[0], ServerMessage::Error { message, .. } if message.contains("up to 10 files")), "{heard:?}");
    // What it couldn't read is said without echoing it.
    says(
        &mut socket,
        serde_json::json!({"type": "prompt", "text": "Broken", "attachments": [{"name": "a.wav", "mime": "audio/wav", "dataBase64": "not base64!!"}]}),
    )
    .await;
    let heard = hears(&mut socket, 1).await;
    assert!(matches!(&heard[0], ServerMessage::Error { message, .. } if message.contains("couldn't read")), "{heard:?}");
    assert_eq!(panel.session.names(), ["Submit"], "only the one that could be read reached the session");
    // Once it stops, nothing of the producer's is left behind.
    panel.ui.stop();
    assert!(!written.exists() && !written.parent().unwrap().exists());
});

panel_test!(a_token_from_an_earlier_kumi_doesnt_shadow_this_ones, {
    let panel = Panel::open().await;
    let (port, token) = (panel.ui.port, panel.ui.token().to_string());
    // A browser keeps a cookie per host, not per port: this is the cookie the Kumi before this one set.
    let stale = "0".repeat(64);
    let said = panel
        .http(&format!("GET /?token={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: kumi_ui={stale}\r\nConnection: close\r\n\r\n"))
        .await;
    assert!(said.starts_with("HTTP/1.1 200 OK"), "the address its endpoint file carries still works: {said}");
    assert!(said.contains(&format!("Set-Cookie: kumi_ui={token}")), "and the stale one is replaced: {said}");
    // The same on the socket, which has no page to be sent to and no second chance.
    let upgrade = panel
        .http(&format!(
            "GET /ws?token={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: kumi_ui={stale}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\nSec-WebSocket-Version: 13\r\n\r\n"
        ))
        .await;
    assert!(upgrade.starts_with("HTTP/1.1 101 Switching Protocols"), "{upgrade}");
    // A page on another port of this computer can set a cookie of the same name: the right one among them is enough,
    // wherever it sits among them.
    for cookies in [format!("kumi_ui={stale}; kumi_ui={token}"), format!("kumi_ui={token}; kumi_ui={stale}")] {
        let said =
            panel.http(&format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: {cookies}\r\nConnection: close\r\n\r\n")).await;
        assert!(said.starts_with("HTTP/1.1 200 OK"), "{cookies}: {said}");
    }
    // Wrong ones alone are still refused.
    let refused = panel
        .http(&format!(
            "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: kumi_ui={stale}; kumi_ui={stale}\r\nConnection: close\r\n\r\n"
        ))
        .await;
    assert!(refused.starts_with("HTTP/1.1 401 Unauthorized"), "{refused}");
});

panel_test!(a_connection_that_says_nothing_holds_nothing_of_the_servers, {
    let panel = Panel::open().await;
    // Opened and left silent, as anything on this computer can do.
    let quiet = TcpStream::connect(("127.0.0.1", panel.ui.port)).await.unwrap();
    // The server carries on meanwhile: a panel still gets in and is answered.
    let mut socket = panel.connect().await;
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: None }]);
    drop(quiet);
});

panel_test!(a_second_kumi_leaves_the_first_serving_and_a_dead_ones_file_is_written_over, {
    let panel = Panel::open().await;
    let home = panel.ui.endpoint.parent().unwrap().to_path_buf();
    let session = Fake::new();
    let signal = Signal::new();
    // A second Kumi, with the same home: the first is still serving, so it says so and takes no port.
    let second =
        ui::start(UiOptions { session: session.clone(), home: home.clone(), panel: None, heartbeat_ms: None, signal: signal.clone() })
            .await;
    let Err(refused) = second else { panic!("a second Kumi took the panel from the first") };
    assert!(refused.message().contains("panel is already on") && refused.message().contains("/panel stop"), "{}", refused.message());
    // The first is untouched: its file still names its port, and it still answers.
    let said: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&panel.ui.endpoint).unwrap()).unwrap();
    assert_eq!(said["port"], panel.ui.port);
    let mut socket = panel.connect().await;
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: None }]);
    // A Kumi that was killed leaves its file behind: the next one writes over it.
    drop(socket);
    let port = panel.ui.port;
    // As far as one process can say so: a killed one, whose lock the system lets go of, is in the app tests (cli_binary).
    panel.ui.stop();
    std::fs::write(home.join(ui::ENDPOINT_FILE), serde_json::json!({"version": 1, "port": port, "url": "http://127.0.0.1/"}).to_string())
        .unwrap();
    for _ in 0..200 {
        if TcpStream::connect(("127.0.0.1", port)).await.is_err() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let Ok(next) = ui::start(UiOptions { session, home, panel: None, heartbeat_ms: None, signal }).await else {
        panic!("the file a dead Kumi left is no reason to refuse")
    };
    assert_ne!(next.port, port, "it takes a port of its own");
    let said: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&next.endpoint).unwrap()).unwrap();
    assert_eq!(said["port"], next.port, "and its file names it");
    next.stop();
});

// The panel this binary carries: what `ui/dist` held when Kumi was built, served without a folder to
// read. Where this checkout has no built panel, the server says so on its own page instead.
panel_test!(the_panel_this_kumi_carries_is_what_it_serves, {
    let panel = Panel::open().await;
    let (port, token) = (panel.ui.port, panel.ui.token().to_string());
    let get = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: kumi_ui={token}\r\nConnection: close\r\n\r\n");
    let page = panel.http(&get("/")).await;
    assert!(page.starts_with("HTTP/1.1 200 OK"), "{page}");
    let built = kumi::serve::ui::carried();
    match built.iter().find(|(name, _)| *name == "index.html") {
        Some((_, bytes)) => {
            // The panel's own page, byte for byte, and its files with it.
            let (_, body) = page.split_once("\r\n\r\n").unwrap();
            assert_eq!(body.as_bytes(), *bytes, "the page is the panel's own");
            assert!(!body.contains("served from here"), "not the server's own page");
            for (name, bytes) in built.iter().filter(|(name, _)| name.starts_with("assets/")) {
                let said = panel.http(&get(&format!("/{name}"))).await;
                assert!(said.starts_with("HTTP/1.1 200 OK"), "{name}: {said}");
                let (_, body) = said.split_once("\r\n\r\n").unwrap();
                assert_eq!(body.as_bytes(), *bytes, "{name} is served as it was built");
            }
        }
        // No panel built in this checkout: the server says so, and asks for none of its files.
        None => {
            assert!(page.contains("Kumi's panel is served from here"), "{page}");
            let missing = panel.http(&get("/assets/app.js")).await;
            assert!(missing.starts_with("HTTP/1.1 404 Not Found"), "{missing}");
        }
    }
});

// What the session says while no panel is there, and what a panel too slow to read leaves waiting: neither may grow
// without end. A long turn with the panel closed used to keep every word of it.
panel_test!(nothing_piles_up_for_a_panel_that_isnt_there_or_isnt_reading, {
    let panel = Panel::open().await;
    // No panel: a whole turn's words are said and nothing is kept.
    for n in 0..5_000 {
        panel.session.say(SessionEvent::Kernel(KernelEvent::Text { text: format!("word {n} ") }));
    }
    assert_eq!(panel.ui.waiting(), 0, "nothing is kept for a panel that isn't there");
    // A panel is here, and reads: what it hears is what was said after it arrived.
    let mut socket = panel.connect().await;
    panel.session.say(SessionEvent::Kernel(KernelEvent::Text { text: "after it arrived".into() }));
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::TextDelta { text: "after it arrived".into() }]);
    // A panel that stops reading: the server keeps a bounded amount and lets the oldest go.
    for n in 0..20_000 {
        panel.session.say(SessionEvent::Kernel(KernelEvent::Text { text: format!("unread {n} ") }));
    }
    let waiting = panel.ui.waiting();
    assert!(waiting <= 4_096, "it kept {waiting} messages for a panel that wasn't reading");
    assert!(waiting > 0, "it keeps what a panel reading normally would catch up on");
    // And it still works for the panel that comes next.
    socket.close(None).await.unwrap();
    let mut next = panel.connect_soon().await;
    panel.session.say(SessionEvent::Kernel(KernelEvent::Text { text: "a fresh panel".into() }));
    assert_eq!(hears(&mut next, 1).await, [ServerMessage::TextDelta { text: "a fresh panel".into() }]);
});

// What prompts carried is this server's own: a Kumi that was killed leaves its files behind, and the next run keeps
// none of them.
panel_test!(the_files_a_killed_kumi_left_are_not_this_runs, {
    let home = tempfile::tempdir().unwrap();
    let left = home.path().join(ui::ATTACHMENTS);
    std::fs::create_dir_all(&left).unwrap();
    std::fs::write(left.join("1700000000-0-0.wav"), b"what the last Kumi was given").unwrap();
    let session = Fake::new();
    let signal = Signal::new();
    let ui = ui::start(UiOptions { session, home: home.path().to_path_buf(), panel: None, heartbeat_ms: None, signal }).await.unwrap();
    assert!(!left.join("1700000000-0-0.wav").exists(), "a dead Kumi's files are not this run's to keep");
    assert!(!left.exists(), "and nor is its folder, until a prompt needs one");
    ui.stop();
});

// A page in a DAW can go without its socket closing: the device removed, the DAW killed, the machine asleep. The
// panel it held has to come back, or the next one is told for ever that a panel is open somewhere else.
panel_test!(a_panel_that_stops_answering_gives_the_session_back, {
    let panel = Panel::open_beating(None, Some(40)).await;
    // A panel that is there and answering keeps its hold: tokio-tungstenite answers the asking as it reads.
    let mut answering = panel.connect().await;
    for _ in 0..5 {
        says(&mut answering, serde_json::json!({"type": "focus"})).await;
        assert_eq!(hears(&mut answering, 1).await, [ServerMessage::Focus { focus: None }]);
    }
    assert!(panel.try_connect().await.is_err(), "the panel that is there keeps the session");
    // Now it stops reading, so it answers nothing: the socket stays open at its end and says nothing.
    drop(answering.get_mut());
    let mut got_in = None;
    for _ in 0..200 {
        if let Ok(socket) = panel.try_connect().await {
            got_in = Some(socket);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let mut next = got_in.expect("a panel that stopped answering gave the session back");
    assert!(matches!(hears(&mut next, 1).await[0], ServerMessage::Ready { .. }));
    says(&mut next, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut next, 1).await, [ServerMessage::Focus { focus: None }]);
});

// A Kumi's answer can come in pieces, its head before its body: half an answer is still a Kumi that has the panel. Taken
// for something else, a second Kumi would write over the first one's address and its device's page.
panel_test!(a_kumi_whose_answer_comes_in_pieces_still_has_the_panel, {
    let home = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let endpoint = home.path().join(ui::ENDPOINT_FILE);
    std::fs::write(&endpoint, serde_json::json!({"version": 1, "pid": 1, "port": port}).to_string()).unwrap();
    tokio::task::spawn_local(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let _ = stream.read(&mut [0u8; 1024]).await;
        for piece in ["HTTP/1.1 401 Unauthorized\r\nConnection: close\r\n\r\n", r#"{"error":"unauthorized"}"#] {
            stream.write_all(piece.as_bytes()).await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    });
    let options =
        UiOptions { session: Fake::new(), home: home.path().to_path_buf(), panel: None, heartbeat_ms: None, signal: Signal::new() };
    let refused = ui::start(options).await.err().expect("the Kumi that has the panel keeps it");
    assert!(refused.message().contains("already on"), "{}", refused.message());
    assert!(!home.path().join(ui::DEVICE_PAGE).exists(), "and nothing of it is written over");
});

// A port a dead Kumi left may belong to anything by now. Something else answering there is no reason to refuse a
// producer their panel: only another Kumi's panel server is.
panel_test!(another_program_on_a_dead_kumis_port_doesnt_hold_the_panel, {
    let home = tempfile::tempdir().unwrap();
    // Whatever took that port next: it answers, but it is not Kumi.
    let other = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = other.local_addr().unwrap().port();
    tokio::task::spawn_local(async move {
        while let Ok((mut stream, _)) = other.accept().await {
            use tokio::io::AsyncWriteExt;
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi").await;
        }
    });
    let endpoint = home.path().join(ui::ENDPOINT_FILE);
    std::fs::write(&endpoint, serde_json::json!({"version": 1, "port": port, "url": "http://127.0.0.1/"}).to_string()).unwrap();
    let signal = Signal::new();
    let started = ui::start(UiOptions {
        session: Fake::new(),
        home: home.path().to_path_buf(),
        panel: None,
        heartbeat_ms: None,
        signal: signal.clone(),
    })
    .await;
    let Ok(ui) = started else { panic!("something else on that port isn't another Kumi") };
    assert_ne!(ui.port, port, "it takes a port of its own");
    let said: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&ui.endpoint).unwrap()).unwrap();
    assert_eq!(said["port"], ui.port, "and its file names it");
    ui.stop();
    signal.cancel();
});

// What a message may be: one a little over the limit is answered in words, and one far past it is refused by the
// socket itself rather than read into memory first. Anything on this computer can open that socket.
panel_test!(a_message_past_what_a_panel_may_send_is_refused_by_the_socket, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    // Just over: the panel is told, and the link still answers after it.
    // Over what a panel may send, under what the socket will hold, so the panel is told rather than dropped.
    let over = serde_json::json!({"type": "prompt", "text": "x".repeat(16_800_000)}).to_string();
    socket.send(Message::Text(over.into())).await.unwrap();
    let heard = hears(&mut socket, 2).await;
    assert!(matches!(&heard[0], ServerMessage::Error { message, .. } if message.contains("too long")), "{heard:?}");
    assert_eq!(heard[1], ServerMessage::TurnDone { usage: None }, "and that no answer is coming");
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: None }]);
    // Far past: the socket ends, and the session is given back for the next panel.
    let far = serde_json::json!({"type": "prompt", "text": "x".repeat(40 * 1024 * 1024)}).to_string();
    let _ = socket.send(Message::Text(far.into())).await;
    let mut next = panel.connect_soon().await;
    says(&mut next, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut next, 1).await, [ServerMessage::Focus { focus: None }]);
    assert!(panel.session.names().is_empty(), "nothing of it reached the session");
});

// A turn that fails is an error and nothing else from the session: there is no word that it ended. A panel waits
// for that word before it lets the producer send again, so the error has to carry it.
panel_test!(an_answer_that_fails_still_tells_the_panel_it_ended, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "Make it louder"})).await;
    for _ in 0..200 {
        if !panel.session.names().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    // What the session does when a turn fails: an error, and no TurnComplete after it.
    panel.session.ends(SessionEvent::Error {
        message: "Inference failed; check the configured model, sign-in and connection.".into(),
        kind: Some(kumi_types::errors::FailureKind::Auth),
        provider: Some("anthropic".into()),
    });
    let heard = hears(&mut socket, 2).await;
    assert!(matches!(&heard[0], ServerMessage::Error { kind, message } if kind == "auth" && message.contains("sign-in")), "{heard:?}");
    assert_eq!(heard[1], ServerMessage::TurnDone { usage: None }, "the panel is told the answer ended");
    // Only for an answer under way: an error with none running says nothing more.
    panel.session.say(SessionEvent::Error { message: "Live went away.".into(), kind: None, provider: None });
    let heard = hears(&mut socket, 1).await;
    assert!(matches!(&heard[0], ServerMessage::Error { kind, .. } if kind == "internal"), "{heard:?}");
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: None }], "and nothing else was queued");
    // An answer that ends properly says so once, not twice.
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "And again"})).await;
    for _ in 0..200 {
        if panel.session.names().len() == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    panel.session.ends(completed());
    assert_eq!(hears(&mut socket, 1).await, [ENDED]);
    panel.session.say(SessionEvent::Error { message: "Something later.".into(), kind: None, provider: None });
    let heard = hears(&mut socket, 1).await;
    assert!(matches!(&heard[0], ServerMessage::Error { .. }), "{heard:?}");
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: None }], "no second ending followed");
    // A panel that leaves mid-answer leaves nothing of its own behind: the next panel asked for no answer, so an
    // error of its own ends nothing.
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "One more"})).await;
    for _ in 0..200 {
        if panel.session.names().len() == 3 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    socket.close(None).await.unwrap();
    let mut next = panel.connect_soon().await;
    panel.session.say(SessionEvent::Error { message: "Nothing to do with it.".into(), kind: None, provider: None });
    let heard = hears(&mut next, 1).await;
    assert!(matches!(&heard[0], ServerMessage::Error { .. }), "{heard:?}");
    says(&mut next, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut next, 1).await, [ServerMessage::Focus { focus: None }], "no ending it never asked for");
});

// A prompt the session won't take has no turn, so no event says anything of it: the refusal is only in the request's own
// answer, and a panel that isn't given it waits in silence.
panel_test!(a_prompt_the_session_refuses_is_answered_with_why, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    *panel.session.refuses.borrow_mut() = Some("Session is not started");
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "Make it louder"})).await;
    let refused = |why: &str| ServerMessage::Error { kind: "internal".into(), message: why.into() };
    assert_eq!(hears(&mut socket, 2).await, [refused("Session is not started"), ServerMessage::TurnDone { usage: None }]);
    // So is one this server can't pass on: its file couldn't be read, and no answer is coming.
    let broken = serde_json::json!([{"name": "a.wav", "mime": "audio/wav", "dataBase64": "not base64!!"}]);
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "Broken", "attachments": broken})).await;
    let heard = hears(&mut socket, 2).await;
    assert!(matches!(&heard[0], ServerMessage::Error { message, .. } if message.contains("couldn't read")), "{heard:?}");
    assert_eq!(heard[1], ServerMessage::TurnDone { usage: None });
    // One refused while another is answered ends nothing: the answer under way goes on to its own end.
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "Add a drum bus"})).await;
    says(&mut socket, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut socket, 1).await, [ServerMessage::Focus { focus: None }]);
    *panel.session.refuses.borrow_mut() = Some("Session is busy; cancel first");
    says(&mut socket, serde_json::json!({"type": "prompt", "text": "And a reverb"})).await;
    assert_eq!(hears(&mut socket, 1).await, [refused("Session is busy; cancel first")]);
    panel.session.answer(["Adding ", "the bus."]);
    let heard = hears(&mut socket, 3).await;
    assert_eq!(heard[0], ServerMessage::TextDelta { text: "Adding ".into() }, "the refusal ended no answer");
    assert_eq!(heard[2], ServerMessage::TurnDone { usage: None });
});

// The panel shows Stop from an answer's first word to its `turn.done`, and an error alone takes nothing down. So every
// answer it was shown has that end, whoever asked for it and however the session let it go.
panel_test!(every_answer_the_panel_is_shown_has_an_end, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    // One it never asked for (the screen did, or it was under way before this panel opened), and it fails.
    for begun in [words("Adding "), SessionEvent::Kernel(KernelEvent::ToolStart { id: "t1".into(), name: "read_set".into() })] {
        panel.session.say(begun);
        panel.session.say(failed());
        panel.session.say(idle());
        let heard = hears(&mut socket, 3).await;
        assert!(matches!(&heard[1], ServerMessage::Error { .. }), "{heard:?}");
        assert_eq!(heard[2], ENDED);
    }
    // One it never asked for that ends with no word of it: the session is only at rest again.
    panel.session.say(words("Adding "));
    panel.session.say(idle());
    assert_eq!(hears(&mut socket, 2).await[1], ENDED);
    // One it asked for that ends so (`/loop stop` with no loop running), and one that said something first.
    for said in [None, Some(words("Stopping "))] {
        prompts(&mut socket, "/loop stop").await;
        if let Some(said) = said {
            panel.session.say(said);
            assert!(matches!(hears(&mut socket, 1).await[0], ServerMessage::TextDelta { .. }));
        }
        panel.session.ends(idle());
        assert_eq!(hears(&mut socket, 1).await, [ENDED]);
    }
    // At rest with nothing under way: nothing more is said.
    panel.session.say(idle());
    hears_no_more(&mut socket).await;
});

// The session at rest once ended whatever was under way. With `/panel` it is on a thread of its own, so the end of
// what it did before can reach the server after the next prompt went: that prompt has its own end, and only one.
panel_test!(an_earlier_operations_end_is_not_the_end_of_the_prompt_after_it, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    prompts(&mut socket, "Add a drum bus").await;
    panel.session.say(idle());
    panel.session.answer(["Adding ", "the bus."]);
    let heard = hears(&mut socket, 3).await;
    assert_eq!(heard, [ServerMessage::TextDelta { text: "Adding ".into() }, ServerMessage::TextDelta { text: "the bus.".into() }, ENDED]);
    hears_no_more(&mut socket).await;
});

// The same through the handle `/panel` has, a session on its own thread: whatever of an earlier operation is still on
// its way when a prompt goes, its end or its failure, the prompt has one end, and it comes last.
panel_test!(a_prompt_to_a_session_on_its_own_thread_ends_once_and_last, {
    use futures::FutureExt;
    use kumi_agent::core::threaded::{Build, Built, Threaded};
    let running = || SessionEvent::State { state: TurnState::Running };
    let answer = || vec![running(), words("Adding "), words("the bus."), completed(), idle()];
    let silent = || vec![running(), idle()];
    for (earlier, own, frames) in [
        (vec![idle()], answer(), 3),
        (vec![completed(), idle()], answer(), 3),
        (vec![failed(), idle()], answer(), 4),
        (vec![], vec![running(), words("Adding "), failed(), idle()], 3),
        (vec![], silent(), 1),
        (vec![idle()], silent(), 1),
    ] {
        let script: Vec<SessionEvent> = earlier.into_iter().chain(own).collect();
        let shown = format!("{script:?}");
        let build: Build = Box::new(|_| {
            async move {
                let session = Fake::new();
                *session.script.borrow_mut() = Some(script);
                Ok(Built::new(session))
            }
            .boxed_local()
        });
        let threaded = Threaded::spawn(build).await.unwrap();
        let panel = Panel::serving(threaded.clone(), Fake::new(), None, None).await;
        let mut socket = panel.connect().await;
        says(&mut socket, serde_json::json!({"type": "prompt", "text": "Add a drum bus"})).await;
        let heard = hears(&mut socket, frames).await;
        assert_eq!(heard.iter().position(|said| *said == ENDED), Some(frames - 1), "{heard:?} for {shown}");
        hears_no_more(&mut socket).await;
        threaded.close_thread().await;
    }
});

// Two prompts at once: the first is still reading its file when the second is taken, and is refused as busy. That
// refusal ends nothing of the second's.
panel_test!(a_prompt_refused_late_doesnt_end_the_one_taken_after_it, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    prompts(&mut socket, "Match this").await;
    prompts(&mut socket, "Add a drum bus").await;
    panel.session.replies(0, Err("Session is busy; cancel first"));
    let heard = hears(&mut socket, 1).await;
    assert!(matches!(&heard[0], ServerMessage::Error { message, .. } if message.contains("busy")), "{heard:?}");
    hears_no_more(&mut socket).await;
    panel.session.answer(["Adding ", "the bus."]);
    assert_eq!(hears(&mut socket, 3).await[2], ENDED);
    hears_no_more(&mut socket).await;
});

// A panel leaves with a prompt still being read, and the next has one of its own under way when that is refused: the
// refusal is nobody's any more.
panel_test!(a_refusal_for_a_panel_that_has_left_doesnt_reach_the_next, {
    let panel = Panel::open().await;
    let mut socket = panel.connect().await;
    prompts(&mut socket, "Match this").await;
    socket.close(None).await.unwrap();
    let mut next = panel.connect_soon().await;
    prompts(&mut next, "Add a reverb").await;
    panel.session.replies(0, Err("Session is busy; cancel first"));
    panel.session.answer(["Adding ", "a reverb."]);
    let heard = hears(&mut next, 3).await;
    assert_eq!(heard, [ServerMessage::TextDelta { text: "Adding ".into() }, ServerMessage::TextDelta { text: "a reverb.".into() }, ENDED]);
    hears_no_more(&mut next).await;
});

// A panel can go without its socket closing. While nobody else wants the session that costs nothing; once another panel
// asks for it, the one holding it is asked at once, not at the next heartbeat, and a silent one gives way.
panel_test!(a_silent_panel_gives_way_soon_to_one_that_asks, {
    // Its heartbeats alone would let it go only after 8 to 16 seconds.
    let panel = Panel::open_beating(None, Some(8_000)).await;
    let _gone = panel.connect().await; // Read no more: it answers nothing from here.
    let let_in = async {
        while !panel.health().await.ends_with(r#"{"ok":true}"#) {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(6), let_in).await.expect("the silent panel still holds the session");
    panel.connect().await;
});

// The same for the panel in a device, which asks with the picture: a file can't read what /health answers.
panel_test!(a_silent_panel_gives_way_soon_to_a_device_that_looks, {
    let panel = Panel::open_beating(None, Some(8_000)).await;
    let page = std::fs::read_to_string(&panel.ui.page).unwrap();
    let kumi: serde_json::Value = page
        .lines()
        .find_map(|line| line.trim().strip_prefix(r#"<script type="application/json" id="kumi-run">"#)?.strip_suffix("</script>"))
        .map(|kumi| serde_json::from_str(kumi).unwrap())
        .unwrap();
    let seen = kumi["seen"].as_str().unwrap();
    let look = async || {
        let path = &seen[seen.find("/here/").unwrap()..];
        panel.http(&format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", panel.ui.port)).await
    };
    let _gone = panel.connect().await; // Read no more: it answers nothing from here.
    assert!(look().await.contains(&format!(r#"height="{}""#, kumi["busy"])));
    let let_in = async {
        while !look().await.contains(&format!(r#"height="{}""#, kumi["high"])) {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(6), let_in).await.expect("the silent panel still holds the session");
    panel.connect().await;
});

// And one that is there keeps the session, however often another asks for it.
panel_test!(a_panel_that_answers_keeps_the_session_from_one_that_asks, {
    let panel = Panel::open_beating(None, Some(400)).await;
    let mut socket = panel.connect().await;
    let mut asked = 0;
    while asked < 4 {
        assert!(panel.health().await.ends_with(r#"{"ok":true,"busy":true}"#), "it was let go after {asked} answers");
        match tokio::time::timeout(std::time::Duration::from_secs(5), socket.next()).await {
            Ok(Some(Ok(Message::Ping(_)))) => asked += 1,
            other => panic!("the panel wasn't asked: {other:?}"),
        }
    }
    hears_no_more(&mut socket).await;
});

// A panel that stops reading while the session is speaking. Sending fills the socket and then waits, so
// the asking never comes round, and the session would be held for as long as Kumi runs.
panel_test!(a_panel_that_stops_reading_mid_answer_gives_the_session_back, {
    let panel = Panel::open_beating(None, Some(200)).await;
    let socket = panel.connect().await;
    // It is there, and from here it reads nothing: its socket stays open and fills.
    let (_sending, _asking) = socket.split();
    // A long answer, far more than the socket will hold.
    for n in 0..2_000 {
        panel.session.say(SessionEvent::Kernel(KernelEvent::Text { text: format!("{n} {}", "x".repeat(16 * 1024)) }));
    }
    // The next panel gets in, rather than 409 for as long as Kumi runs.
    let mut next = panel.connect_soon().await;
    says(&mut next, serde_json::json!({"type": "focus"})).await;
    assert_eq!(hears(&mut next, 1).await, [ServerMessage::Focus { focus: None }]);
});
