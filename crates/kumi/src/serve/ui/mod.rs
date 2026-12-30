//! `kumi serve --ui`: the panel's server, on the loopback address only.
//!
//! It is one more front end onto the session the TUI drives, never a second agent: it holds one
//! [`SessionHandle`], turns the panel's JSON into that session's requests, and turns the session's events into the
//! panel's ([`protocol`]).
//!
//! What it binds, who may talk to it, and what it tells them:
//!
//! - `127.0.0.1` on a port the system picks, and nothing else. Nothing outside this computer can reach it.
//! - A token of 32 bytes, made for this run, goes with the port into `ui.json` in Kumi's home, written
//!   owner-only (a temp file renamed over, the shape the Live extension's own endpoint file uses). Whoever may read
//!   that file may drive the session; nobody else can.
//! - Every request carries the token, as `Authorization: Bearer …` or `?token=…` for the page the panel loads.
//!   Without it: 401. From another origin or host: 403. The page it serves may talk to this server and nothing else
//!   (its CSP).
//! - One panel at a time. A second is refused with 409, and `/health` says `busy` for it to read, rather than quietly
//!   sharing a session. It asks again until the first has closed; the first is asked meanwhile whether it is still there.
//! - The page the panel's device reads ([`DEVICE_PAGE`] in Kumi's home): rewritten by every start, because Max can't read
//!   JSON and the port and token are new each run. The run whose `pid` the endpoint file still names leaves one there that
//!   waits for the next, so a device finds a page whether or not Kumi runs.
//! - One picture is served without the token, at a name made for this run: how that page, which a browser opens as a file,
//!   tells this Kumi from whatever else has the port by now, before it sends anything there.
//!
//! The token is never logged, never put in an error, and never served in the page.
mod command;
pub mod protocol;

use futures::{FutureExt, SinkExt, StreamExt};
use kumi_agent::core::contracts::{Attachment, LiveFocus, SessionEvent, TurnState};
use kumi_agent::core::protocol::{op, tell_now, Reply, SessionHandle};
use kumi_common::abort::Signal;
use kumi_types::errors::{FailureKind, RuntimeError};
use protocol::{ClientMessage, ServerMessage};
use rand::RngCore;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{Message, Role};
use tokio_tungstenite::WebSocketStream;

mod models;

/// The folder in Kumi's home a prompt's files are written to, which is this server's own: it is cleared when the
/// server starts and taken away when it stops.
pub const ATTACHMENTS: &str = "panel-files";
/// The file in Kumi's home that says where the panel's server is and what it needs to talk to it.
pub const ENDPOINT_FILE: &str = "ui.json";
/// The page the panel's device in a DAW reads: its `jweb` box opens this one file, and the page sends it on to wherever
/// this run's server is. Max can't read JSON, and the port and token are new every run, so each run writes the page at
/// the same place; only the run that wrote it writes the waiting one over it (the file's `pid`).
pub const DEVICE_PAGE: &str = "panel.html";
/// The file in Kumi's home whose lock the Kumi that serves the panel holds for as long as it does ([`claim`]). It stays there,
/// empty: a lock file taken away while another Kumi opens it would be two.
pub const PANEL_LOCK: &str = "panel.lock";
/// The shape of that file, so a panel built for another one says so instead of guessing.
pub const ENDPOINT_VERSION: u32 = 1;
/// The cookie the page keeps its token in, so it never has to hold one in a URL.
pub const COOKIE: &str = "kumi_ui";
/// The most a request's head may be before it's refused: a browser's is a few hundred bytes.
const MAX_HEAD: usize = 8 * 1024;
/// How long a connection has to say what it wants. One that says nothing is let go, so nothing holds the server by
/// opening a socket and waiting.
const HEAD_WAIT_MS: u64 = 10_000;
/// The most one panel message may be: a prompt and the files it carries, which arrive as base64 inside it (so about a
/// third more than the files themselves), plus room for the text.
const MAX_MESSAGE: usize = 16 * 1024 * 1024;
/// The most the files of one prompt may come to, once decoded.
const MAX_ATTACHED: usize = 8 * 1024 * 1024;
/// How many files one prompt may carry.
const MAX_FILES: usize = 10;
/// How often the server asks a panel whether it is still there, and how long it has to answer: a page in a DAW can
/// go without its socket closing (the device removed, the DAW killed), and the panel it held must not stay held.
pub const HEARTBEAT_MS: u64 = 20_000;
/// The most the files prompts carried may come to before the oldest of them go. A prompt's files are read while its
/// turn runs, so what is trimmed is what earlier turns were given.
const MAX_KEPT_BYTES: u64 = 64 * 1024 * 1024;
/// The most messages kept for a panel that isn't reading them as fast as the session speaks. Past that the oldest go:
/// a panel that far behind has lost the thread, and a turn's words are not worth growing without end for.
const MAX_WAITING: usize = 4096;
/// What the panel's page is allowed to do: talk to this server, and nothing else at all.
/// What a page from this server is allowed to do: talk to this server and nothing else at all. Its own socket is
/// named, not left to `'self'`: a browser that reads `'self'` as HTTP alone (an older Chromium, which is what the
/// panel's host embeds) would otherwise refuse the WebSocket the panel lives on.
fn csp(port: u16) -> String {
    format!(
        "default-src 'none'; connect-src 'self' http://127.0.0.1:{port} ws://127.0.0.1:{port}; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; base-uri 'none'; form-action 'none'"
    )
}

/// The panel's own files, as its build wrote them (`ui/dist`), carried by this binary. Empty where the panel hasn't
/// been built in this checkout, and then the page below is served instead.
mod built {
    include!(concat!(env!("OUT_DIR"), "/panel.rs"));
}

/// The page the panel's server serves where the panel hasn't been built. It is static and says what it is.
const PLACEHOLDER: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Kumi</title></head>
<body><p>Kumi's panel is served from here.</p></body></html>
"#;

/// What [`start`] needs: the session the panel drives, where the endpoint file goes, and what ends the server.
pub struct UiOptions {
    pub session: Rc<dyn SessionHandle>,
    /// How often a panel is asked whether it is still there ([`HEARTBEAT_MS`] unless set; a test's is short).
    pub heartbeat_ms: Option<u64>,
    /// Kumi's home: the endpoint file is written in it.
    pub home: PathBuf,
    /// The panel as it's built (its `index.html` and `assets/`), or None while there is none: then the one page
    /// below is served and `/assets/…` is a 404. Nothing outside this folder is ever served from it.
    pub panel: Option<PathBuf>,
    /// Ends the server: the listener closes and the panel's socket with it.
    pub signal: Signal,
}

/// A running panel server.
pub struct Ui {
    /// The loopback port it listens on.
    pub port: u16,
    /// Where its endpoint file is.
    pub endpoint: PathBuf,
    /// The page the panel's device reads, which this run wrote: [`DEVICE_PAGE`] beside the endpoint file.
    pub page: PathBuf,
    token: String,
    signal: Signal,
    /// What is serving: where an event said here goes.
    serving: RefCell<Option<Rc<Serving>>>,
    /// What starts this Kumi again, for the page it leaves.
    command: String,
    /// The panel of this home, which is this run's until it stops ([`PANEL_LOCK`]).
    held: RefCell<Option<File>>,
}

impl Ui {
    /// The address the panel loads, token and all. Never logged: it carries the token.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/?token={}", self.port, self.token)
    }
    /// How many messages are waiting for the panel to read them.
    pub fn waiting(&self) -> usize {
        self.serving.borrow().as_ref().map_or(0, |serving| serving.heard.borrow().len())
    }
    /// The token this run made, for a caller that puts it in a header itself (the tests).
    pub fn token(&self) -> &str {
        &self.token
    }
    /// One of the session's own events, for the panel: what the session says to whoever built it, which is not the
    /// same stream as what its handle says between replies. Both end up in the same queue.
    pub fn say(&self, event: &SessionEvent) {
        if let Some(serving) = self.serving.borrow().clone() {
            serving.hear(event);
        }
    }
    /// Ends the server and takes away what it kept: its endpoint file, its address in the page its device reads (which
    /// waits for the next Kumi from then on), and the files prompts carried.
    pub fn stop(&self) {
        // Before the server goes: a panel that loses it comes back to this page, and a newer Kumi writes its own only once
        // this one no longer answers.
        //
        // Only what this run wrote is this run's to take away. A panel that exits after a newer one took the address
        // used to delete the newer one's file by path and leave its panel unreachable: the endpoint says
        // whose it is (this process's pid, on the port this run bound), and the page changes only with our own endpoint.
        if ours(&self.endpoint, self.port) {
            // Where it can't be written this run's own stays, which looks for this run before anything else, and waits:
            // with none there, a device's browser would show an error of its own, and stay on it.
            let _ = write_private(&self.page, &waiting_page(&self.command));
            let _ = std::fs::remove_file(&self.endpoint);
        }
        self.signal.cancel();
        if let Some(serving) = self.serving.borrow().as_ref() {
            let _ = std::fs::remove_dir_all(&serving.attachments);
        }
        // Last: whoever holds it next finds nothing of this run's still changing. Said, not left to the file closing: a
        // program being started right now has a copy of it for a moment.
        if let Some(held) = self.held.take() {
            let _ = held.unlock();
        }
    }
}

fn io(error: std::io::Error) -> RuntimeError {
    RuntimeError::plain(format!("Kumi's panel server: {error}"))
}

/// How long a look at the port an endpoint file names may take: a loopback port either answers or refuses at once,
/// and one that does neither is no use to a panel anyway.
const LOOK_MS: u64 = 500;

/// How long a Kumi that has the panel is given to say where, when it has only just started: longer than its own look, and
/// its two files.
const CLAIM_MS: u64 = 2_000;

/// What is on the port an endpoint file names.
#[derive(PartialEq)]
enum There {
    /// A Kumi that serves the panel.
    Kumi,
    /// Something that took the call and said nothing: a Kumi too busy to, or any other program.
    Silent,
    /// Nothing, or another program.
    Nobody,
}

/// The port an endpoint file names, whoever is on it. None when there is no such file, or it can't be read as one.
fn named_port(endpoint: &Path) -> Option<u16> {
    let said: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(endpoint).ok()?).ok()?;
    u16::try_from(said.get("port")?.as_u64()?).ok()
}

/// Looks for the Kumi an endpoint file names.
async fn look(endpoint: &Path) -> There {
    let Some(port) = named_port(endpoint) else { return There::Nobody };
    let within = std::time::Duration::from_millis(LOOK_MS);
    let Ok(Ok(mut stream)) = tokio::time::timeout(within, TcpStream::connect(("127.0.0.1", port))).await else { return There::Nobody };
    let asked = async {
        // Another Kumi's panel server, not merely something on that port: a port a dead Kumi left may belong to
        // anything by now, and that is no reason to refuse a producer their panel. Asked without a token, this
        // server and only this server answers exactly so.
        let asking = format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(asking.as_bytes()).await?;
        // All of it: its head and its body can arrive apart.
        let mut answer = Vec::new();
        stream.take(256).read_to_end(&mut answer).await?;
        std::io::Result::Ok(String::from_utf8_lossy(&answer).into_owned())
    };
    match tokio::time::timeout(within, asked).await {
        Err(_) => There::Silent,
        Ok(Ok(answer)) if answer.starts_with("HTTP/1.1 401 Unauthorized") && answer.contains("\"unauthorized\"") => There::Kumi,
        Ok(_) => There::Nobody,
    }
}

/// Opens the panel's lock file in `home`, which is made where there is none.
fn lock_file(home: &Path) -> Result<File, RuntimeError> {
    kumi_types::private::create_dir_all(home).map_err(io)?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let lock = home.join(PANEL_LOCK);
    options.open(&lock).map_err(|error| {
        let why = format!("Kumi couldn't open {}: {error}.", lock.display());
        // Kumi run with sudo leaves files in the producer's folder that only root may write.
        let back = if cfg!(unix) && error.kind() == std::io::ErrorKind::PermissionDenied {
            let give_back = crate::install::chown_line(&home.display().to_string());
            format!(" If Kumi was ever run with sudo, this gives its folder back to you: {give_back}")
        } else {
            String::new()
        };
        RuntimeError::plain(why + &back)
    })
}

/// What a second Kumi says. Whoever reads it wants the panel, and it is there already.
const ALREADY_ON: &str = "Kumi's panel is already on, so there is nothing more to start: it opens in Kumi Panel, in your DAW. To turn it off, press Ctrl+C in the terminal window where it was started, or type /panel stop in the Kumi that is open.";

/// Takes the panel of `home` for this run, or says which Kumi has it. The system holds the lock for the process: two that start
/// together can't both have it, one too busy to answer still does, and one that was killed doesn't. The look at the
/// endpoint's port is for what holds no lock: an older Kumi, or a disk that has none (then None is held).
async fn claim(home: &Path, endpoint: &Path) -> Result<Option<File>, RuntimeError> {
    let lock = lock_file(home)?;
    let asked = std::time::Instant::now();
    let held = loop {
        match lock.try_lock() {
            Ok(()) => break Some(lock),
            Err(TryLockError::Error(error)) if error.kind() != std::io::ErrorKind::Interrupted => break None,
            Err(_) => {}
        }
        // It may have taken it this moment, and not have written where it is; or be making the devices, and let go.
        if look(endpoint).await == There::Kumi || asked.elapsed() >= std::time::Duration::from_millis(CLAIM_MS) {
            return Err(RuntimeError::plain(ALREADY_ON));
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    };
    match look(endpoint).await {
        There::Kumi => Err(RuntimeError::plain(ALREADY_ON)),
        There::Silent | There::Nobody => Ok(held),
    }
}

/// A name no two files of one run share: the millisecond it was written, and a count within it.
fn now_name() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NTH: AtomicU32 = AtomicU32::new(0);
    format!("{}-{}", kumi_common::time::now_ms(), NTH.fetch_add(1, Ordering::Relaxed))
}

/// Whether the endpoint file still names this server: this process's pid, on the port this run bound. A file a newer
/// Kumi wrote names another pid (or another port), and nothing of it is this one's to take away.
fn ours(endpoint: &Path, port: u16) -> bool {
    let Ok(said) = std::fs::read_to_string(endpoint) else { return false };
    let Ok(said) = serde_json::from_str::<serde_json::Value>(&said) else { return false };
    said.get("pid").and_then(serde_json::Value::as_u64) == Some(u64::from(std::process::id()))
        && said.get("port").and_then(serde_json::Value::as_u64) == Some(u64::from(port))
}

/// The page the panel's device reads while no Kumi serves the panel: it says so, and reads itself again until one does.
const WAITING: &str = include_str!("waiting.html");

/// That page, saying how to start this Kumi.
fn waiting_page(command: &str) -> String {
    said_in(WAITING, command)
}

fn said_in(page: &str, command: &str) -> String {
    page.replacen("<code>kumi --panel</code>", &format!("<code>{}</code>", command::as_text(command)), 1)
}

/// The page while this run serves the panel, which is in it (ui/build.mjs): it shows the panel once it has seen that this
/// run is there (a run that was killed leaves its page behind). It looks for `picture`, whose address carries no token.
/// Where the panel hasn't been built there is only the page that waits.
fn device_page(files: Option<&Path>, port: u16, token: &str, picture: &Picture, command: &str) -> String {
    let Some(page) = panel_file(files, "device.html").and_then(|(_, page)| String::from_utf8(page).ok()) else {
        return waiting_page(command);
    };
    let kumi = serde_json::json!({
        "seen": format!("http://127.0.0.1:{port}{}", picture.path),
        "wide": picture.wide,
        "high": picture.high,
        "busy": picture.busy,
        "ws": format!("ws://127.0.0.1:{port}/ws?token={token}"),
    });
    // The first two are its policy's; what runs in it is only what that names, so nothing else of it may change.
    said_in(&page, command).replacen("__PORT__", &port.to_string(), 2).replacen(
        NO_RUN,
        &NO_RUN.replace("null", &kumi.to_string().replace('<', "\\u003c")),
        1,
    )
}

/// What the page knows of a run while there is none.
const NO_RUN: &str = r#"<script type="application/json" id="kumi-run">null</script>"#;

/// The picture this run shows whoever knows its name, with nothing on it. Its size is the run's own as well: a program
/// that shows a picture whatever it is asked for doesn't know which.
struct Picture {
    path: String,
    wide: u16,
    high: u16,
    /// How high it is while a panel has the session: the page can see that, and can't read what a server answers.
    busy: u16,
}

impl Picture {
    fn new() -> Picture {
        let mut bytes = [0u8; 22];
        rand::rng().fill_bytes(&mut bytes);
        let side = |at: usize| 1 + u16::from_le_bytes([bytes[at], bytes[at + 1]]) % 4096;
        Picture { path: format!("/here/{}.svg", hex::encode(&bytes[..16])), wide: side(16), high: side(18), busy: 4096 + side(20) }
    }
    fn svg(&self, busy: bool) -> String {
        let high = if busy { self.busy } else { self.high };
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{high}"/>"#, self.wide)
    }
}

/// Leaves the page that waits for Kumi in `home`, for a device opened before Kumi serves the panel: where there is none yet,
/// and in place of one a killed Kumi left, which sends the device to a port that is nobody's, or anybody's. A running
/// Kumi's stays as it is: it holds the lock, or, an older one, is there on its port.
pub async fn leave_waiting_page(home: &Path) -> Result<(), RuntimeError> {
    let page = home.join(DEVICE_PAGE);
    let lock = lock_file(home)?;
    match lock.try_lock() {
        Err(TryLockError::WouldBlock) => return Ok(()),
        // Nothing here tells whether a Kumi runs: only a page that is missing is certainly nobody's.
        Err(TryLockError::Error(_)) if page.exists() => return Ok(()),
        _ => {}
    }
    if page.exists() && look(&home.join(ENDPOINT_FILE)).await != There::Nobody {
        return Ok(());
    }
    write_private(&page, &waiting_page(&command::start(home)))
}

/// Writes bytes owner-only, as [`write_private`] writes text.
fn write_private_bytes(path: &Path, data: &[u8]) -> Result<(), RuntimeError> {
    use std::io::Write;
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder).map_err(io)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path).map_err(io)?;
    file.write_all(data).map_err(io)?;
    file.sync_all().map_err(io)
}

/// Writes `data` owner-only, whole or not at all: a new file of this process's own, then a rename over the old.
fn write_private(path: &Path, data: &str) -> Result<(), RuntimeError> {
    use std::io::Write;
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder).map_err(io)?;
    }
    let staged = PathBuf::from(format!("{}.{}.tmp", path.display(), std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = options.open(&staged).map_err(io).and_then(|mut file| {
        file.write_all(data.as_bytes()).map_err(io)?;
        file.sync_all().map_err(io)
    });
    let result = written.and_then(|()| std::fs::rename(&staged, path).map_err(io));
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result
}

/// Starts the panel's server: binds the loopback port, writes the endpoint file, and serves until `signal`.
pub async fn start(options: UiOptions) -> Result<Rc<Ui>, RuntimeError> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(io)?;
    let port = listener.local_addr().map_err(io)?.port();
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let token = hex::encode(bytes);
    let picture = Picture::new();
    let command = command::start(&options.home);
    let endpoint = options.home.join(ENDPOINT_FILE);
    let page = options.home.join(DEVICE_PAGE);
    // A Kumi already serving the panel keeps it: two would write the same file, and the device would find whichever
    // wrote last. One that was killed leaves its file behind, and that one is simply written over.
    let held = claim(&options.home, &endpoint).await?;
    let url = format!("http://127.0.0.1:{port}/?token={token}");
    let said = serde_json::json!({
        "version": ENDPOINT_VERSION,
        "pid": std::process::id(),
        "port": port,
        "url": url,
        "ws": format!("ws://127.0.0.1:{port}/ws?token={token}"),
        "started": kumi_common::time::iso_string(kumi_common::time::now_ms()),
    });
    write_private(&endpoint, &format!("{said}\n"))?;
    // The device's fixed path, rewritten by every start: the port and token a page carries are this run's alone. Where
    // it can't be written, this run writes nothing of its own and says so, rather than leaving a live endpoint file
    // behind a page that points nowhere.
    if let Err(error) = write_private(&page, &device_page(options.panel.as_deref(), port, &token, &picture, &command)) {
        let _ = std::fs::remove_file(&endpoint);
        return Err(error);
    }
    // What a Kumi that was killed left of its prompts' files: this run keeps none of it.
    let _ = std::fs::remove_dir_all(options.home.join(ATTACHMENTS));
    let ui = Rc::new(Ui {
        port,
        endpoint,
        page,
        token: token.clone(),
        signal: options.signal.clone(),
        serving: RefCell::new(None),
        command: command.clone(),
        held: RefCell::new(held),
    });
    let state = Rc::new(Serving {
        session: options.session,
        files: options.panel,
        attachments: options.home.join(ATTACHMENTS),
        token,
        command,
        login: command::login(&options.home),
        picture,
        port,
        signal: options.signal,
        panel: Cell::new(false),
        focus: Rc::new(RefCell::new(None)),
        heartbeat_ms: options.heartbeat_ms.unwrap_or(HEARTBEAT_MS),
        asked: Cell::new(0),
        answering: Cell::new(false),
        used: Cell::new(None),
        panels: Cell::new(0),
        heard: Rc::new(RefCell::new(VecDeque::new())),
        woken: Rc::new(tokio::sync::Notify::new()),
        wanted: tokio::sync::Notify::new(),
        models: models::Models::default(),
    });
    *ui.serving.borrow_mut() = Some(state.clone());
    let serving = state.clone();
    tokio::task::spawn_local(async move {
        loop {
            let accepted = tokio::select! {
                accepted = listener.accept() => accepted,
                _ = serving.signal.cancelled() => return,
            };
            let Ok((stream, _)) = accepted else { continue };
            let serving = serving.clone();
            tokio::task::spawn_local(async move {
                if let Err(error) = serving.greet(stream).await {
                    crate::serve::say(&format!("kumi serve --ui: {}", error.message()));
                }
            });
        }
    });
    Ok(ui)
}

/// The server's own state, shared by every connection it takes.
struct Serving {
    session: Rc<dyn SessionHandle>,
    /// Where the panel's own files are, when it has been built.
    files: Option<PathBuf>,
    /// Where a prompt's files are written: under Kumi's home, this server's own.
    attachments: PathBuf,
    /// How often a panel is asked whether it is still there.
    heartbeat_ms: u64,
    /// How many of the panel's prompts the session hasn't answered yet. Each is answered once its turn is over, after the
    /// last the turn says, or as it is refused: that is what tells the panel its answer ended ([`Serving::answered`]).
    asked: Cell<usize>,
    /// Whether the panel was sent words of an answer whose end the session hasn't said: with none of its own prompts
    /// waiting, one it never asked for (the screen's, or one under way before it opened), which only events can end.
    answering: Cell<bool>,
    /// What the turn that ended last used, kept for the `turn.done` its prompt's answer sends.
    used: Cell<Option<protocol::UsageView>>,
    /// Which panel this is, counting from the first: what answers a prompt of one that left is not the next one's.
    panels: Cell<u64>,
    token: String,
    /// What starts this Kumi again, for a panel to say once it is gone.
    command: String,
    /// What signs it in to a service.
    login: String,
    /// This run's picture, which the device's page looks for without the token.
    picture: Picture,
    port: u16,
    signal: Signal,
    /// Whether a panel holds the session now: the next one is refused while it does.
    panel: Cell<bool>,
    /// The models it was shown, and its choices.
    models: models::Models,
    /// What the session last said the producer is looking at, for `focus`. Shared, so the panel's own listener
    /// and this one write the same place.
    focus: Rc<RefCell<Option<LiveFocus>>>,
    /// What the panel has to hear and hasn't yet, and what wakes the socket that sends it. The session speaks from
    /// two places — its own events ([`Ui::say`]) and what its handle says between replies — and both end up here.
    heard: Rc<RefCell<VecDeque<ServerMessage>>>,
    woken: Rc<tokio::sync::Notify>,
    /// Another panel asked for the session while one holds it: the one that holds it is asked at once whether it is there.
    wanted: tokio::sync::Notify,
}

/// A request's head, as far as this server reads it.
struct Head {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
}

impl Head {
    fn get(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(header, _)| header == name).map(|(_, value)| value.as_str())
    }
    /// The query's `token`, for the page the panel loads (a browser sends no header for its first page).
    fn query_token(&self) -> Option<&str> {
        self.query.split('&').find_map(|pair| pair.strip_prefix("token="))
    }
    /// Every value a cookie of this name carries. A page on another port of this computer's loopback can set one of
    /// its own, so the right one may not be the first: all of them are read, and one that matches is enough.
    fn cookies(&self, name: &str) -> Vec<String> {
        self.get("cookie")
            .into_iter()
            .flat_map(|cookies| cookies.split(';'))
            .map(str::trim)
            .filter_map(|pair| Some(pair.strip_prefix(name)?.strip_prefix('=')?.to_string()))
            .collect()
    }
    fn upgrades(&self) -> bool {
        self.get("upgrade").is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
    }
}

/// Whether two secrets are the same, in a time that doesn't say how much of one is right.
fn same_secret(given: &str, known: &str) -> bool {
    if given.len() != known.len() {
        return false;
    }
    given.bytes().zip(known.bytes()).fold(0u8, |differs, (a, b)| differs | (a ^ b)) == 0
}

impl Serving {
    /// One event from the session, wherever it came from: kept where it has to be kept, and queued for the panel.
    fn hear(&self, event: &SessionEvent) {
        if let SessionEvent::Focus { focus } = event {
            *self.focus.borrow_mut() = focus.clone();
        }
        // With no panel there, nothing is kept: a panel that connects later is greeted and shown the session as it
        // stands, and what was said meanwhile is already behind it.
        if !self.panel.get() {
            return;
        }
        // While a prompt of the panel's waits, no event ends it: a session on a thread of its own (`/panel`) can say how an
        // earlier operation ended after the prompt went, and that would end the prompt before it began.
        let waits = self.asked.get() > 0;
        // The session at rest has no answer under way, whatever it last said of one.
        if matches!(event, SessionEvent::State { state: TurnState::Idle }) && self.answering.replace(false) && !waits {
            self.queue([Some(ServerMessage::TurnDone { usage: None }), None]);
        }
        if let SessionEvent::ModelChanged { .. } = event {
            return self.queue([Some(ServerMessage::Model { using: self.model_in_use(), note: None }), None]);
        }
        let Some(mut message) = ServerMessage::from_event(event) else { return };
        // No model to ask: the panel has its own way to one, which "type /model" isn't.
        if let (SessionEvent::Error { kind: Some(FailureKind::Config), .. }, ServerMessage::Error { kind, .. }) = (event, &mut message) {
            if self.session.models().is_some_and(|models| models.current.model.is_none()) {
                *kind = "no-model".into();
            }
        }
        // A failed turn is an error and nothing else: the session says no more about it. Without a word that the
        // answer ended, a panel waits for one for ever, so the error carries that word behind it.
        let ending = match &message {
            ServerMessage::TextDelta { .. } | ServerMessage::ActionStarted { .. } => {
                self.answering.set(true);
                None
            }
            ServerMessage::TurnDone { usage } => {
                self.answering.set(false);
                if waits {
                    self.used.set(*usage);
                    return;
                }
                None
            }
            ServerMessage::Error { .. } if self.answering.replace(false) && !waits => Some(ServerMessage::TurnDone { usage: None }),
            _ => None,
        };
        self.queue([Some(message), ending]);
    }
    /// Puts messages where the panel's socket takes them from, the oldest let go past [`MAX_WAITING`], and wakes it.
    fn queue(&self, messages: [Option<ServerMessage>; 2]) {
        {
            let mut waiting = self.heard.borrow_mut();
            waiting.extend(messages.into_iter().flatten());
            while waiting.len() > MAX_WAITING {
                waiting.pop_front();
            }
        }
        self.woken.notify_one();
    }
    /// The session's answer to a prompt of `panel`'s. One it took was a turn, over by now however it went: what failed in
    /// it was said as an event. One refused before it began (the session busy, closed or never started, a file it can't
    /// read) says why only here, so it is passed on rather than dropped, and ends no other answer.
    fn answered(&self, panel: u64, refused: Option<RuntimeError>) {
        if !self.panel.get() || self.panels.get() != panel {
            return;
        }
        self.asked.set(self.asked.get() - 1);
        if refused.is_none() {
            self.answering.set(false);
        }
        let why = refused
            .map(|error| ServerMessage::Error { kind: protocol::error_kind(error.kumi().map(|e| e.kind)), message: error.message() });
        let over = self.asked.get() == 0 && !self.answering.get();
        self.queue([why, over.then(|| ServerMessage::TurnDone { usage: self.used.take() })]);
    }
    /// A prompt that never got as far as the session: why, and, where no other answer is under way, that none is coming.
    fn unsent(&self, why: impl Into<String>) -> Vec<ServerMessage> {
        let ending = (self.asked.get() == 0 && !self.answering.get()).then_some(ServerMessage::TurnDone { usage: None });
        [Some(ServerMessage::refused(why)), ending].into_iter().flatten().collect()
    }
    /// Reads one request's head, decides what it is, and answers it.
    async fn greet(self: Rc<Self>, mut stream: TcpStream) -> Result<(), RuntimeError> {
        // Nor past this server: one still saying nothing as Kumi ends would hold its end up.
        let waited = tokio::select! {
            waited = tokio::time::timeout(std::time::Duration::from_millis(HEAD_WAIT_MS), read_head(&mut stream)) => waited,
            _ = self.signal.cancelled() => return Ok(()),
        };
        let Ok(read) = waited else {
            // It said nothing in the time it had: nothing to answer, and nothing kept open for it.
            return Ok(());
        };
        let Some(head) = read? else {
            return refuse(&mut stream, 400, "bad-request").await;
        };
        // Who's asking: this computer's own loopback address, from a page this server served.
        let mine = [format!("127.0.0.1:{}", self.port), format!("localhost:{}", self.port)];
        if !head.get("host").is_some_and(|host| mine.iter().any(|known| known == host)) {
            return refuse(&mut stream, 403, "forbidden").await;
        }
        // The panel in a device is in a file, and a browser says of a file only that it is from nowhere. So may any page be,
        // in a sandboxed frame: what is from nowhere gets the socket alone, and only for the token it says itself. The
        // cookie, which a browser adds whoever asks, is not asked for there.
        let origin = head.get("origin");
        let from_nowhere = matches!(origin, Some("null" | "file://"));
        if let Some(origin) = origin {
            let allowed = mine.iter().any(|known| origin == format!("http://{known}"));
            if !allowed && !(from_nowhere && head.upgrades() && head.path == "/ws") {
                return refuse(&mut stream, 403, "forbidden").await;
            }
        }
        if head.method == "GET" && same_secret(&head.path, &self.picture.path) {
            // One that finds another panel here asks for the session: the other is asked at once whether it is there.
            let busy = self.panel.get();
            if busy {
                self.wanted.notify_one();
            }
            return serve_page(&mut stream, self.port, "image/svg+xml", &self.picture.svg(busy)).await;
        }
        let in_url = head.query_token().map(str::to_string);
        // Whatever the request carries, one that matches is enough. A browser keeps a cookie per host and not per
        // port, so the Kumi before this one, or a page on another port of this computer, may have left a cookie of its
        // own: it shadows nothing, since the address this run's endpoint file carries is read too.
        let bearer = head
            .get("authorization")
            .and_then(|value| value.strip_prefix("Bearer ").or_else(|| value.strip_prefix("bearer ")))
            .map(str::to_string);
        let given = bearer.into_iter().chain(in_url.clone()).chain(head.cookies(COOKIE).into_iter().filter(|_| !from_nowhere));
        if !given.into_iter().any(|given| same_secret(&given, &self.token)) {
            return refuse(&mut stream, 401, "unauthorized").await;
        }
        if head.upgrades() {
            if head.path != "/ws" {
                return refuse(&mut stream, 404, "not-found").await;
            }
            return self.take_panel(stream, head).await;
        }
        if head.method != "GET" {
            return refuse(&mut stream, 405, "method-not-allowed").await;
        }
        // The page takes its token out of the URL at once: it comes back in a cookie this server set, so nothing the
        // panel keeps, shows or links carries it.
        if head.path == "/" && in_url.is_some() {
            return keep_token(&mut stream, &self.token).await;
        }
        match head.path.as_str() {
            // Whether another panel holds the session is said here too: a browser keeps from its page what an upgrade was
            // refused with, and all the panel could say of a 409 is that no server is running.
            "/health" if self.panel.get() => {
                self.wanted.notify_one();
                serve_page(&mut stream, self.port, "application/json", "{\"ok\":true,\"busy\":true}").await
            }
            "/health" => serve_page(&mut stream, self.port, "application/json", "{\"ok\":true}").await,
            "/" | "/index.html" => match self.panel_file("index.html") {
                Some((kind, body)) => serve_bytes(&mut stream, self.port, kind, &body).await,
                None => serve_page(&mut stream, self.port, "text/html; charset=utf-8", PLACEHOLDER).await,
            },
            path => match path.strip_prefix("/assets/").and_then(|name| self.panel_file(&format!("assets/{name}"))) {
                Some((kind, body)) => serve_bytes(&mut stream, self.port, kind, &body).await,
                None => refuse(&mut stream, 404, "not-found").await,
            },
        }
    }
    fn panel_file(&self, path: &str) -> Option<(&'static str, Vec<u8>)> {
        panel_file(self.files.as_deref(), path)
    }
    /// The WebSocket the panel drives the session over: one at a time.
    async fn take_panel(self: Rc<Self>, mut stream: TcpStream, head: Head) -> Result<(), RuntimeError> {
        let Some(key) = head.get("sec-websocket-key").map(str::to_string) else {
            return refuse(&mut stream, 400, "bad-request").await;
        };
        if self.panel.get() {
            self.wanted.notify_one();
            return refuse(&mut stream, 409, "busy").await;
        }
        self.panel.set(true);
        // A panel that left mid-answer left that answer under way as far as this server knew: the next panel asked
        // for nothing, so nothing of its own is ending.
        self.panels.set(self.panels.get() + 1);
        self.asked.set(0);
        self.answering.set(false);
        self.used.set(None);
        let answer = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            derive_accept_key(key.as_bytes())
        );
        if let Err(error) = stream.write_all(answer.as_bytes()).await {
            self.panel.set(false);
            return Err(io(error));
        }
        // What the socket itself will hold: a frame far past what a panel may send is refused by the socket, before
        // it is read into memory. A little over [`MAX_MESSAGE`], so a message just over the limit is still answered in
        // words rather than dropping the panel.
        let mut held = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default();
        held.max_message_size = Some(MAX_MESSAGE + 64 * 1024);
        held.max_frame_size = Some(MAX_MESSAGE + 64 * 1024);
        let socket = WebSocketStream::from_raw_socket(stream, Role::Server, Some(held)).await;
        let result = self.clone().talk(socket).await;
        self.panel.set(false);
        result
    }
    /// `message` as it goes to the panel: what Kumi says of its own names the panel's ways, not its screen's commands.
    fn wire(&self, mut message: ServerMessage) -> String {
        if let ServerMessage::Error { message: said, .. }
        | ServerMessage::ModelFailed { message: said, .. }
        | ServerMessage::Model { note: Some(said), .. } = &mut message
        {
            *said = models::panel_words(said, &self.login);
        }
        serde_json::to_string(&message).unwrap_or_default()
    }
    /// The panel's turn at the session: its messages in, the session's events out, until it goes or Kumi ends.
    async fn talk(self: Rc<Self>, socket: WebSocketStream<TcpStream>) -> Result<(), RuntimeError> {
        let (mut sending, mut asking) = socket.split();
        // Sending to a panel that has stopped reading fills the socket and then waits. Without a limit on that wait
        // the asking below never comes round, so a wedged panel mid-answer would hold the session for as long as Kumi
        // runs — the very thing the asking is for. A panel that can't take a message in two askings is gone.
        let patience = std::time::Duration::from_millis(self.heartbeat_ms.saturating_mul(2).max(200));
        // With another panel asking for the session it is given less: a quarter of a heartbeat to answer, or to take what
        // is being sent. A browser answers for its page, so a panel that is there does so at once, however busy it is.
        let soon = std::time::Duration::from_millis((self.heartbeat_ms / 4).max(50));
        let wanted = &self.wanted;
        let say = async |sending: &mut futures::stream::SplitSink<WebSocketStream<TcpStream>, Message>, message: Message| -> bool {
            tokio::select! {
                biased;
                sent = tokio::time::timeout(patience, sending.send(message)) => sent.is_ok_and(|sent| sent.is_ok()),
                _ = async { wanted.notified().await; tokio::time::sleep(soon).await } => false,
            }
        };
        let (heard, woken) = (self.heard.clone(), self.woken.clone());
        // Nothing the panel before it left behind is this panel's to hear.
        heard.borrow_mut().clear();
        // The panel hears what it needs before it asks: the model answering, what's in focus, and that Kumi is here.
        let ready = ServerMessage::Ready {
            model: self.session.models().and_then(|models| models.current.model),
            focus: self.focus.borrow().as_ref().and_then(protocol::FocusView::of),
            daemon: true,
            start: Some(self.command.clone()),
            login: Some(self.login.clone()),
            using: self.model_in_use(),
        };
        if !say(&mut sending, Message::Text(serde_json::to_string(&ready).unwrap_or_default().into())).await {
            return Ok(());
        }
        // A panel that went without its socket closing is still asked, and what it holds is given back when it stops
        // answering: the next panel would otherwise be told one is open somewhere else, for ever.
        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(self.heartbeat_ms));
        ticker.tick().await;
        let mut asked_if_there = false;
        // By when it has to have said something, once another panel asked for the session.
        let mut answer_by: Option<tokio::time::Instant> = None;
        loop {
            let next = heard.borrow_mut().pop_front();
            if let Some(message) = next {
                let text = self.wire(message);
                if !say(&mut sending, Message::Text(text.into())).await {
                    break;
                }
                continue;
            }
            // In this order: what the panel said is read before it is judged silent, since both can be waiting here after a
            // long answer.
            tokio::select! {
                biased;
                _ = self.signal.cancelled() => break,
                asked = asking.next() => {
                    // Whatever it says, it is there.
                    asked_if_there = false;
                    answer_by = None;
                    match asked {
                        None | Some(Err(_)) | Some(Ok(Message::Close(_))) => break,
                        Some(Ok(Message::Text(text))) => {
                            if text.len() > MAX_MESSAGE {
                                for said in self.unsent("that message is too long for Kumi's panel") {
                                    let text = self.wire(said);
                                    let _ = say(&mut sending, Message::Text(text.into())).await;
                                }
                                continue;
                            }
                            for message in self.answer(&text).await {
                                let text = self.wire(message);
                                if !say(&mut sending, Message::Text(text.into())).await {
                                    return Ok(());
                                }
                            }
                        }
                        Some(Ok(_)) => continue,
                    }
                }
                _ = woken.notified() => continue,
                _ = async { tokio::time::sleep_until(answer_by.unwrap_or_else(tokio::time::Instant::now)).await }, if answer_by.is_some() => break,
                _ = wanted.notified(), if answer_by.is_none() => {
                    answer_by = Some(tokio::time::Instant::now() + soon);
                    if !say(&mut sending, Message::Ping(Vec::new().into())).await {
                        break;
                    }
                }
                _ = ticker.tick() => {
                    if asked_if_there {
                        // It was asked and said nothing: it is gone, whatever its socket says.
                        break;
                    }
                    asked_if_there = true;
                    if !say(&mut sending, Message::Ping(Vec::new().into())).await {
                        break;
                    }
                }
            }
        }
        // A panel that isn't reading doesn't hear a goodbye either, and is waited for no longer than one that is asked for
        // the session: it is given back whether or not it hears it.
        let _ = tokio::time::timeout(soon, sending.close()).await;
        Ok(())
    }
    /// The files a prompt carried, written where this run keeps them: the panel sends bytes, and the session takes
    /// files, so they are written under Kumi's home, owner-only, with names of this server's own making. Nothing the
    /// panel says becomes a path.
    fn keep_attachments(&self, attached: &[protocol::PanelAttachment]) -> Result<Vec<Attachment>, RuntimeError> {
        use base64::Engine;
        if attached.len() > MAX_FILES {
            return Err(RuntimeError::plain(format!("One message takes up to {MAX_FILES} files.")));
        }
        let mut kept = Vec::new();
        let mut total = 0usize;
        for (n, file) in attached.iter().enumerate() {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(file.data_base64.as_bytes())
                .map_err(|_| RuntimeError::plain(format!("Kumi couldn't read \"{}\" as it was sent.", file.name)))?;
            total += bytes.len();
            if total > MAX_ATTACHED {
                return Err(RuntimeError::plain(format!("Those files come to more than {} MB together.", MAX_ATTACHED / (1024 * 1024))));
            }
            // The panel's name is shown, never used as a path: the file this run writes is named by this run.
            let shown = file.name.trim();
            let shown = if shown.is_empty() { format!("file {}", n + 1) } else { shown.to_string() };
            let ending = std::path::Path::new(&shown).extension().and_then(|end| end.to_str()).unwrap_or("bin");
            let ending: String = ending.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
            let path = self.attachments.join(format!("{}-{n}.{}", now_name(), if ending.is_empty() { "bin".into() } else { ending }));
            write_private_bytes(&path, &bytes)?;
            kept.push(Attachment {
                path: path.display().to_string(),
                name: shown,
                media_type: file.mime.clone(),
                bytes: bytes.len() as u64,
            });
        }
        self.trim_attachments();
        Ok(kept)
    }
    /// Keeps what prompts carried under [`MAX_KEPT_BYTES`], oldest first. A turn reads its own files while it runs, so
    /// what goes is what earlier turns were given.
    fn trim_attachments(&self) {
        let Ok(entries) = std::fs::read_dir(&self.attachments) else { return };
        let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let data = entry.metadata().ok()?;
                data.is_file().then_some(())?;
                Some((data.modified().ok()?, data.len(), entry.path()))
            })
            .collect();
        let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
        if total <= MAX_KEPT_BYTES {
            return;
        }
        files.sort_by_key(|(at, _, _)| *at);
        for (_, size, path) in files {
            if total <= MAX_KEPT_BYTES {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(size);
            }
        }
    }
    /// One panel message: what it asks of the session, and what the panel hears back.
    async fn answer(self: &Rc<Self>, text: &str) -> Vec<ServerMessage> {
        let asked: ClientMessage = match serde_json::from_str(text) {
            Ok(asked) => asked,
            // Only the start of what it couldn't read: the message may be megabytes of a file, and all of it would
            // otherwise come back inside the error.
            Err(error) => {
                let why = error.to_string();
                let short: String = why.chars().take(160).collect();
                let short = if short.len() < why.len() { format!("{short}…") } else { short };
                // It may have been a prompt.
                return self.unsent(format!("Kumi's panel said something it doesn't know: {short}"));
            }
        };
        // Focus is this server's own: it keeps what the session last said.
        if let ClientMessage::Focus {} = asked {
            return vec![ServerMessage::Focus { focus: self.focus.borrow().as_ref().and_then(protocol::FocusView::of) }];
        }
        // Nor are the models: a service may take its time to list them, and a choice waits for the one before it.
        match &asked {
            ClientMessage::Models { refresh } => {
                self.show_models(*refresh);
                return vec![];
            }
            ClientMessage::Model { model } => {
                self.choose_model(model.clone());
                return vec![];
            }
            _ => {}
        }
        let Some(request) = asked.as_op() else {
            return vec![ServerMessage::refused("Kumi's panel can't ask for that")];
        };
        // A prompt isn't waited for: its words come as events, and the panel may cancel meanwhile.
        if let ClientMessage::Prompt { text, attachments } = &asked {
            let kept = match self.keep_attachments(attachments) {
                Ok(kept) => kept,
                Err(why) => return self.unsent(why.message()),
            };
            self.asked.set(self.asked.get() + 1);
            let panel = self.panels.get();
            let submit = op::Submit { input: text.clone(), pinned: None, attachments: kept, references: vec![] };
            let serving = self.clone();
            tell_now(
                async move {
                    let refused = serving.session.send(submit.into()).await.err();
                    serving.answered(panel, refused);
                }
                .boxed_local(),
            );
            return vec![];
        }
        let reply = match self.session.send(request).await {
            Ok(reply) => reply,
            Err(error) => {
                return vec![ServerMessage::Error { kind: protocol::error_kind(error.kumi().map(|e| e.kind)), message: error.message() }]
            }
        };
        match (asked, reply) {
            (ClientMessage::History { limit }, Reply::TakeBackPlan(requests)) => {
                let mut rows: Vec<protocol::HistoryRow> = requests
                    .iter()
                    .rev()
                    .flat_map(|request| request.changes.iter().rev())
                    .map(|change| protocol::HistoryRow {
                        id: change.id.clone(),
                        summary: change.title.clone(),
                        undoable: change.state == kumi_types::contracts::ChangeState::Applied,
                        at: kumi_common::time::iso_string(change.at),
                    })
                    .collect();
                if let Some(limit) = limit {
                    rows.truncate(limit as usize);
                }
                vec![ServerMessage::History { rows }]
            }
            // An undo says what it did by the row it changed: the panel asks for the rows again.
            (ClientMessage::Undo { .. }, _) | (ClientMessage::Cancel {}, _) => vec![],
            _ => vec![],
        }
    }
}

/// Reads a request's head, up to [`MAX_HEAD`]: None when it never ends or the connection goes first.
async fn read_head(stream: &mut TcpStream) -> Result<Option<Head>, RuntimeError> {
    let mut read = Vec::new();
    let mut byte = [0u8; 1024];
    while !read.windows(4).any(|window| window == b"\r\n\r\n") {
        if read.len() > MAX_HEAD {
            return Ok(None);
        }
        match stream.read(&mut byte).await.map_err(io)? {
            0 => return Ok(None),
            got => read.extend_from_slice(&byte[..got]),
        }
    }
    let text = String::from_utf8_lossy(&read).to_string();
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target)) = (first.next(), first.next()) else { return Ok(None) };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers = lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    Ok(Some(Head { method: method.to_string(), path: path.to_string(), query: query.to_string(), headers }))
}

/// One of the panel's own files, by its path inside the panel's folder. A name with a separator, a parent step or
/// anything but plain letters, digits, dots, dashes and underscores is no file of the panel's.
fn panel_file(files: Option<&Path>, path: &str) -> Option<(&'static str, Vec<u8>)> {
    let (folder, name) = path.split_once('/').map_or((None, path), |(folder, name)| (Some(folder), name));
    let plain = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if !plain(name) || name.starts_with('.') || folder.is_some_and(|folder| folder != "assets") {
        return None;
    }
    let kind = match name.rsplit_once('.').map(|(_, end)| end) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };
    // A folder given at the start comes first, so a checkout's freshly built panel is what it serves; otherwise
    // the files this binary carries.
    if let Some(panel) = files {
        let file = folder.map_or_else(|| panel.join(name), |folder| panel.join(folder).join(name));
        if let Ok(bytes) = std::fs::read(file) {
            return Some((kind, bytes));
        }
    }
    let wanted = folder.map_or_else(|| name.to_string(), |folder| format!("{folder}/{name}"));
    built::PANEL.iter().find(|(named, _)| *named == wanted).map(|(_, bytes)| (kind, bytes.to_vec()))
}

/// A page from this server: its own files only, and the panel may reach nothing else from it.
async fn serve_page(stream: &mut TcpStream, port: u16, kind: &str, body: &str) -> Result<(), RuntimeError> {
    serve_bytes(stream, port, kind, body.as_bytes()).await
}

/// The same, for a file read from the panel's folder.
async fn serve_bytes(stream: &mut TcpStream, port: u16, kind: &str, body: &[u8]) -> Result<(), RuntimeError> {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nContent-Security-Policy: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len(),
        csp(port)
    );
    stream.write_all(head.as_bytes()).await.map_err(io)?;
    stream.write_all(body).await.map_err(io)?;
    stream.flush().await.map_err(io)
}

/// A refusal, as the contract words it: one name, and nothing about what was wrong with the token.
async fn refuse(stream: &mut TcpStream, status: u16, error: &str) -> Result<(), RuntimeError> {
    let name = match status {
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        405 => "Method Not Allowed",
        409 => "Conflict",
        _ => "Not Found",
    };
    let body = format!("{{\"error\":\"{error}\"}}");
    let head = format!(
        "HTTP/1.1 {status} {name}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await.map_err(io)?;
    stream.write_all(body.as_bytes()).await.map_err(io)?;
    stream.flush().await.map_err(io)
}

/// The page that keeps the token goes on to the panel's own address, with nothing else on it.
const ONWARD: &str = "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>Kumi</title><meta http-equiv=\"refresh\" content=\"0; url=/\"></head></html>\n";

/// The page's token, taken out of the URL and kept in a cookie of this server's own, then the page itself. A page goes
/// on to it rather than a redirect: the device's browser comes here from a file, a redirect would still count as that
/// file's, and a browser sends a Strict cookie only where its own site asks.
async fn keep_token(stream: &mut TcpStream, token: &str) -> Result<(), RuntimeError> {
    let answer = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nSet-Cookie: {COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/\r\nContent-Security-Policy: default-src 'none'; base-uri 'none'\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{ONWARD}",
        ONWARD.len()
    );
    stream.write_all(answer.as_bytes()).await.map_err(io)?;
    stream.flush().await.map_err(io)
}

/// The panel's files this binary carries, for a caller that wants to know whether one was built into it.
pub fn carried() -> &'static [(&'static str, &'static [u8])] {
    built::PANEL
}

/// What `kumi serve --ui` prints for its host: where the panel is, without the token (that's the endpoint file's).
pub fn started(ui: &Ui) -> String {
    format!("kumi serve --ui: http://127.0.0.1:{} ({})", ui.port, ui.endpoint.display())
}
