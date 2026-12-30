//! Native CLI dispatch and session binding: production stores, I/O and model controller.
use kumi::{
    cli::{help, run, CliIo},
    input::{ByteListener, TerminalInput},
    tui::tty::TtyOutput,
};
use kumi_daw_ableton::app::AbletonFactory;
use kumi_daw_ableton::create_inference_only_integration;
use kumi_types::system::Env;
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
#[derive(Default)]
struct Input {
    tty: bool,
    raw: Cell<bool>,
    data: RefCell<Option<ByteListener>>,
    end: RefCell<Option<Rc<dyn Fn()>>>,
    ready: tokio::sync::Notify,
}
impl TerminalInput for Input {
    fn is_tty(&self) -> bool {
        self.tty
    }
    fn is_raw(&self) -> bool {
        self.raw.get()
    }
    fn set_raw_mode(&self, v: bool) -> std::io::Result<()> {
        self.raw.set(v);
        Ok(())
    }
    fn resume(&self, f: ByteListener) {
        *self.data.borrow_mut() = Some(f);
        self.ready.notify_one();
    }
    fn pause(&self) {
        self.data.borrow_mut().take();
    }
    fn on_end(&self, f: Rc<dyn Fn()>) {
        *self.end.borrow_mut() = Some(f)
    }
}
impl Input {
    async fn wait_ready(&self) {
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while self.data.borrow().is_none() {
                self.ready.notified().await;
            }
        })
        .await
        .expect("CLI did not register its input listener");
    }
    fn write(&self, s: &str) {
        let f = self.data.borrow().clone().expect("wait for the CLI input listener before writing");
        f(s.as_bytes())
    }
    fn end(&self) {
        let f = self.end.borrow().clone();
        if let Some(f) = f {
            f()
        }
    }
}
#[derive(Default)]
struct Output(RefCell<String>, tokio::sync::Notify);
impl TtyOutput for Output {
    fn is_tty(&self) -> bool {
        false
    }
    fn columns(&self) -> Option<i32> {
        None
    }
    fn rows(&self) -> Option<i32> {
        None
    }
    fn write(&self, s: &str) {
        self.0.borrow_mut().push_str(s);
        self.1.notify_one();
    }
}
struct Fixture {
    folder: tempfile::TempDir,
    input: Rc<Input>,
    out: Rc<Output>,
    err: Rc<Output>,
    env: Env,
}
impl Fixture {
    fn new(tty: bool) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let env = Env::from([
            ("KUMI_HOME".into(), folder.path().display().to_string()),
            ("KUMI_NO_UPDATE_CHECK".into(), "1".into()),
            ("KUMI_UI".into(), "plain".into()),
            ("KUMI_REMOTE_SCRIPTS_DIR".into(), folder.path().join("Remote Scripts").display().to_string()),
        ]);
        Self { folder, input: Rc::new(Input { tty, ..Default::default() }), out: Rc::default(), err: Rc::default(), env }
    }
    fn io(&self, args: &[&str]) -> CliIo {
        let mut io = CliIo::new(self.input.clone(), self.out.clone(), self.err.clone(), self.env.clone());
        io.args = args.iter().map(|s| s.to_string()).collect();
        io
    }
    fn settings(&self, value: Value) {
        std::fs::write(self.folder.path().join("settings.json"), serde_json::to_vec(&value).unwrap()).unwrap();
    }
    fn output(&self) -> String {
        self.out.0.borrow().clone()
    }
    async fn wait_output(&self, text: &str) {
        let received = tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while !self.out.0.borrow().contains(text) {
                self.out.1.notified().await;
            }
        })
        .await;
        assert!(received.is_ok(), "missing {text:?}; stdout: {}; stderr: {}", self.output(), self.err.0.borrow());
    }
}
fn unused_factory() -> AbletonFactory {
    AbletonFactory(Rc::new(|_| panic!("this command must not create an Ableton integration")))
}
macro_rules! case {
    ($name:ident,$body:expr) => {
        #[tokio::test(flavor = "current_thread")]
        async fn $name() {
            tokio::task::LocalSet::new().run_until($body).await;
        }
    };
}
// `kumi export` with nothing kept says what to do in the words of the DAW asked for (--daw), else the producer's.
case!(with_nothing_kept_kumi_export_says_so_in_the_daws_words, async {
    let f = Fixture::new(false);
    for (args, place) in
        [(&["export"][..], "a Set"), (&["--daw", "reaper", "export"], "a project"), (&["--daw", "renoise", "export"], "a song")]
    {
        f.err.0.borrow_mut().clear();
        assert_eq!(run(f.io(args), unused_factory()).await, 1, "{args:?}");
        let said = f.err.0.borrow().clone();
        assert!(said.contains(&format!("talk with Kumi about {place} first.")), "{args:?}: {said}");
    }
});

case!(help_version_errors_and_checkout_commands, async {
    let f = Fixture::new(false);
    assert_eq!(run(f.io(&["--version"]), unused_factory()).await, 0);
    assert_eq!(f.output(), format!("Kumi {}\n", kumi::KUMI_VERSION));
    assert!(f.err.0.borrow().is_empty());
    assert!(!f.folder.path().join("settings.json").exists());
    f.out.0.borrow_mut().clear();
    assert_eq!(run(f.io(&["--help"]), unused_factory()).await, 0);
    assert_eq!(f.output(), help(false));
    assert!(f.output().contains("cargo build --release --workspace"));
    assert!(!f.output().contains("npm"));
    assert!(!f.output().contains("Node"));
    assert!(help(true).contains("kumi update --rollback"));
    assert!(!help(false).contains("update --rollback"));
    // Help leads with kumi itself, which connects to the DAW the producer opens, whichever it is: no option to learn.
    // kumi bridge is Live's way by hand, and --daw keeps Kumi to one DAW.
    let installed = help(true);
    let first: Vec<&str> = installed.lines().skip_while(|l| *l != "First run:").skip(1).take_while(|l| !l.is_empty()).collect();
    assert!(
        first[0].starts_with("  kumi ") && first[0].contains("Sign in, then open your DAW (Live, REAPER or Renoise), before or after Kumi"),
        "{installed}"
    );
    assert!(first.iter().any(|l| l.starts_with("  kumi bridge") && l.contains("Or, with Live closed:")), "{installed}");
    assert!(
        first.iter().any(|l| l.starts_with("  kumi --daw live|reaper|renoise ") && l.contains("Work with that DAW only")),
        "{installed}"
    );
    for asked in [&["-h"][..], &["help"], &["help", "bridge"], &["model", "--help"]] {
        f.out.0.borrow_mut().clear();
        assert_eq!(run(f.io(asked), unused_factory()).await, 0, "{asked:?}");
        assert_eq!(f.output(), help(false), "{asked:?}");
    }
    assert_eq!(run(f.io(&["--unknown"]), unused_factory()).await, 1);
    assert_eq!(f.err.0.borrow().as_str(), "Kumi: No option called --unknown; cargo run -p kumi -- --help lists the commands.\n");
    f.err.0.borrow_mut().clear();
    assert_eq!(run(f.io(&["udpate"]), unused_factory()).await, 1);
    assert!(f.err.0.borrow().contains("No command called udpate (did you mean update?); cargo run -p kumi -- --help lists the commands."));
    f.out.0.borrow_mut().clear();
    assert_eq!(run(f.io(&["update", "--rollback"]), unused_factory()).await, 1);
    assert!(f.output().contains("Check out the commit you want with git, then run: cargo build --release --workspace"));
    f.out.0.borrow_mut().clear();
    assert_eq!(run(f.io(&["uninstall"]), unused_factory()).await, 1);
    assert!(f.output().contains("your files are in ~/.kumi"));
});
case!(model_command_preserves_existing_settings_and_reports_environment_override, async {
    let mut f = Fixture::new(false);
    let before = json!({"model":"anthropic/claude-sonnet-5-5","effort":"high","panelTab":"history","updateCheck":false,"libraryFolders":["/music/library"],"modelServers":[{"name":"Studio","baseURL":"http://127.0.0.1:1234/v1","apiKey":"studio-private-token"}],"voice":{"send":true,"language":"ja","microphone":"Scarlett 2i2 USB"}});
    f.settings(before.clone());
    assert_eq!(run(f.io(&["model"]), unused_factory()).await, 0);
    assert!(f.output().contains("Model: anthropic/claude-sonnet-5-5."));
    f.out.0.borrow_mut().clear();
    f.env.insert("KUMI_MODEL".into(), "ollama/qwen3:8b".into());
    assert_eq!(run(f.io(&["model", "openai-codex/gpt-6-astra"]), unused_factory()).await, 0);
    assert_eq!(f.output(), "Model set to openai-codex/gpt-6-astra.\nKUMI_MODEL=ollama/qwen3:8b currently overrides it.\n");
    let saved: Value = serde_json::from_slice(&std::fs::read(f.folder.path().join("settings.json")).unwrap()).unwrap();
    for key in ["effort", "panelTab", "updateCheck", "libraryFolders", "modelServers", "voice"] {
        assert_eq!(saved[key], before[key], "{key}");
    }
    assert_eq!(saved["model"], "openai-codex/gpt-6-astra");
});
case!(sign_in_choice_non_tty_and_invalid_choice, async {
    let f = Fixture::new(false);
    assert_eq!(run(f.io(&["login"]), unused_factory()).await, 1);
    assert!(f.err.0.borrow().contains("login <provider>, with provider one of openai-codex, anthropic, openai, opencode."));
    let f = Fixture::new(true);
    let task = tokio::task::spawn_local(run(f.io(&["login"]), unused_factory()));
    f.input.wait_ready().await;
    assert!(f.output().contains("How do you want to sign in?"));
    assert!(f.output().contains("Choose 1–4:"));
    f.input.write("1.5\n");
    assert_eq!(task.await.unwrap(), 1);
    assert!(f.output().ends_with("Nothing chosen; nothing changed.\n"));
    assert!(!f.folder.path().join("auth.json").exists());
});
case!(existing_credentials_remain_usable_and_logout_keeps_other_providers, async {
    use kumi_ai::auth::store::{open_credential_store, CredentialStore};
    let f = Fixture::new(false);
    let auth = f.folder.path().join("auth.json");
    std::fs::write(&auth,serde_json::to_vec(&json!({"version":1,"credentials":{"anthropic":{"type":"api-key","key":"sk-ant-saved-private-000000"},"openai":{"type":"api-key","key":"sk-saved-private-000000"}}})).unwrap()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&auth, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let original = std::fs::read(&auth).unwrap();
    assert_eq!(run(f.io(&["auth"]), unused_factory()).await, 0);
    assert!(!f.output().contains("sk-ant-saved"));
    assert_eq!(std::fs::read(&auth).unwrap(), original);
    let store = open_credential_store(&auth);
    assert!(store.get("anthropic").await.unwrap().is_some());
    assert_eq!(run(f.io(&["logout", "anthropic"]), unused_factory()).await, 0);
    assert!(store.get("anthropic").await.unwrap().is_none());
    assert!(store.get("openai").await.unwrap().is_some());
});
case!(inference_only_reports_missing_signin_and_closes_pipe_without_live, async {
    let f = Fixture::new(false);
    f.settings(json!({"model":"anthropic/claude-sonnet-5-5","updateCheck":false,"modelCatalog":false,"libraryFolders":[]}));
    let task = tokio::task::spawn_local(run(f.io(&["--inference-only"]), unused_factory()));
    f.input.wait_ready().await;
    f.input.write("hello\n");
    f.wait_output("Not signed in to Anthropic").await;
    f.input.write("/status\n/quit\n");
    f.input.end();
    assert_eq!(tokio::time::timeout(std::time::Duration::from_secs(10), task).await.unwrap().unwrap(), 0);
    assert!(f.output().contains("Kumi"), "{}", f.output());
    assert!(f.output().contains("Kumi closed"));
    assert!(f.err.0.borrow().is_empty());
    assert!(!f.input.raw.get());
});
case!(live_binding_passes_callbacks_and_stores_to_native_session, async {
    let mut f = Fixture::new(false);
    let config = f.folder.path().join("bridge.json");
    std::fs::write(&config, "{}").unwrap();
    f.env.insert("KUMI_BRIDGE_CONFIG".into(), config.display().to_string());
    f.settings(json!({"model":"anthropic/claude-sonnet-5-5","updateCheck":false,"modelCatalog":false}));
    let called = Rc::new(Cell::new(false));
    let mark = called.clone();
    let judged = Rc::new(RefCell::new(None));
    let tell = judged.clone();
    let factory = AbletonFactory(Rc::new(move |options: kumi_daw_ableton::AbletonOptions| {
        mark.set(true);
        *tell.borrow_mut() = options.on_judge.clone();
        assert!(options.bridge_config.is_some());
        assert!(options.project_store.is_some());
        assert!(options.restore_file.as_ref().unwrap().ends_with("audition-restore.json"));
        assert!(
            options.on_focus.is_some()
                && options.on_pointed.is_some()
                && options.on_transport.is_some()
                && options.on_change.is_some()
                && options.on_action.is_some()
                && options.on_watch.is_some()
                && options.on_catch_up.is_some()
                && options.on_audition.is_some()
                && options.on_judge.is_some()
        );
        let connection = options.on_connection;
        create_inference_only_integration(Rc::new(move |state| connection(state, None)))
    }));
    let task = tokio::task::spawn_local(run(f.io(&["--bridge-config", config.to_str().unwrap()]), factory));
    f.input.wait_ready().await;
    // The judge's rounds reach the session (the loop's decisions) and the screen.
    let on_judge = judged.borrow().clone().expect("the judge's callback");
    on_judge(judged_round());
    f.wait_output("[judged] Round 1 · loudness").await;
    f.wait_output("[judged]   kept: loudness improved").await;
    f.input.write("/quit\n");
    f.input.end();
    assert_eq!(tokio::time::timeout(std::time::Duration::from_secs(10), task).await.unwrap().unwrap(), 0);
    assert!(called.get());
    assert!(f.err.0.borrow().is_empty());
});
fn judged_round() -> kumi_listening::round::Round {
    use kumi_listening::round::{Round, RoundKind};
    Round {
        round: 1,
        kind: RoundKind::Judged,
        heard: "the mix, bars 1–9".into(),
        target: Some("Loudness".into()),
        change: None,
        changes: vec![],
        rows: vec![],
        kept: Some(true),
        why: Some("loudness improved".into()),
        rebalanced: None,
        listener: None,
        problems: vec![],
        next: None,
        met: false,
        listens: 2,
        elapsed_ms: 0,
    }
}
case!(a_database_that_cant_open_leaves_notes_in_their_files_and_says_so, async {
    let f = Fixture::new(false);
    f.settings(json!({"model":"anthropic/claude-sonnet-5-5","updateCheck":false,"modelCatalog":false,"libraryFolders":[]}));
    let memory = f.folder.path().join("memory.json");
    std::fs::write(
        &memory,
        r#"{"version":1,"notes":[{"id":"p1","text":"Mixes on headphones","at":1000},{"id":"p2","text":"Likes short reverbs","at":2000}]}"#,
    )
    .unwrap();
    // Not a database this Kumi can open.
    let database = f.folder.path().join("kumi.db");
    std::fs::write(&database, "not a database").unwrap();
    let task = tokio::task::spawn_local(run(f.io(&["--inference-only"]), unused_factory()));
    f.input.wait_ready().await;
    f.wait_output("Your notes, techniques and lessons stay in their files this time").await;
    // Kumi refuses commands while it gets ready: ask until it answers.
    let answered = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while !f.output().contains("[memory] About you") {
            f.input.write("/memory\n");
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
    })
    .await;
    assert!(answered.is_ok(), "{}", f.output());
    f.wait_output("[memory] About you: p1 Mixes on headphones · p2 Likes short reverbs").await;
    f.input.write("/forget p1\n");
    f.wait_output("[memory] Forgot: Mixes on headphones").await;
    f.input.write("/memory\n");
    f.wait_output("[memory] About you: p2 Likes short reverbs").await;
    f.input.write("/quit\n");
    f.input.end();
    assert_eq!(tokio::time::timeout(std::time::Duration::from_secs(10), task).await.unwrap().unwrap(), 0);
    let kept: Value = serde_json::from_slice(&std::fs::read(&memory).unwrap()).unwrap();
    assert_eq!(kept["notes"].as_array().unwrap().len(), 1, "the file was written");
    assert_eq!(std::fs::read(&database).unwrap(), b"not a database", "and not the database");
    assert!(!f.folder.path().join("kumi.db-wal").exists());
});
case!(continue_and_resume_in_live_leave_another_daws_conversation_to_that_daw, async {
    // Review L4: the newest conversation is REAPER's; Live's -c takes up Live's, and -r of REAPER's says whose it is.
    use kumi_agent::ConversationStore;
    let f = Fixture::new(false);
    f.settings(json!({"model":"anthropic/claude-sonnet-5-5","updateCheck":false,"modelCatalog":false,"libraryFolders":[]}));
    let (set, project) = ("a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1", "reaper-b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2");
    let said = |text: &str, at: i64| -> kumi_agent::SavedConversation {
        serde_json::from_value(json!({"savedAt":at,"checkpoint":{"version":1,"messages":[{"role":"user","content":text},{"role":"assistant","content":"done"}]}}))
            .unwrap()
    };
    let store = kumi_agent::core::conversations::create_conversation_store_in(
        f.folder.path().join("projects"),
        None,
        kumi::daw::registry::places(),
    );
    store.save(set, "mv66me0m3fa91c", &said("make the bass wider", 1)).await.unwrap();
    store.save(project, "mv66zz0m3fa91c", &said("Mix notes for the song", 2)).await.unwrap();
    drop(store);
    assert_eq!(run(f.io(&["-r", "mv66zz0m3fa91c", "--inference-only"]), unused_factory()).await, 1);
    let err = f.err.0.borrow().clone();
    assert!(
        err.contains("“Mix notes for the song” is about a REAPER project: cargo run -p kumi -- --daw reaper -r mv66zz0m3fa91c carries it on in REAPER."),
        "{err}"
    );
    let task = tokio::task::spawn_local(run(f.io(&["-c", "--inference-only"]), unused_factory()));
    f.input.wait_ready().await;
    f.wait_output("Back to your conversation").await;
    f.input.write("/status\n");
    f.wait_output("Conversation: make the bass wider · mv66me0m3fa91c").await;
    f.input.write("/quit\n");
    f.input.end();
    assert_eq!(tokio::time::timeout(std::time::Duration::from_secs(10), task).await.unwrap().unwrap(), 0);
});
case!(continue_and_resume_take_up_a_kept_conversation_or_say_why_not, async {
    use kumi_agent::ConversationStore;
    let f = Fixture::new(false);
    f.settings(json!({"model":"anthropic/claude-sonnet-5-5","updateCheck":false,"modelCatalog":false,"libraryFolders":[]}));
    let (a, b) = ("a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1", "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2");
    let said = |text: &str, at: i64| -> kumi_agent::SavedConversation {
        serde_json::from_value(json!({"savedAt":at,"checkpoint":{"version":1,"messages":[{"role":"user","content":text},{"role":"assistant","content":"done"}]}}))
            .unwrap()
    };
    let store = kumi_agent::create_conversation_store(f.folder.path().join("projects"));
    store.save(a, "mv66me0m3fa91c", &said("make the bass wider", 1)).await.unwrap();
    store.save(b, "mv66zz0m3fa91c", &said("tighten the drums", 2)).await.unwrap();
    store.rename(a, "mv66me0m3fa91c", Some("Bass ideas")).await.unwrap();
    drop(store);
    // A word that names none: said, exit 1, before anything starts.
    assert_eq!(run(f.io(&["-r", "nothing", "--inference-only"]), unused_factory()).await, 1);
    assert!(f.err.0.borrow().contains("No conversation nothing. cargo run -p kumi -- -r lists them."), "{}", f.err.0.borrow());
    // -c: the one had last, in any Set; -r: by its name. /status names it, and the exit says how to come back.
    for (args, title, id) in [
        (vec!["-c", "--inference-only"], "tighten the drums", "mv66zz0m3fa91c"),
        (vec!["-r", "bass", "ideas", "--inference-only"], "Bass ideas", "mv66me0m3fa91c"),
    ] {
        f.out.0.borrow_mut().clear();
        let task = tokio::task::spawn_local(run(f.io(&args), unused_factory()));
        f.input.wait_ready().await;
        f.wait_output("Back to your conversation").await;
        f.input.write("/status\n");
        f.wait_output(&format!("Conversation: {title} · {id}")).await;
        f.input.write("/quit\n");
        f.input.end();
        assert_eq!(tokio::time::timeout(std::time::Duration::from_secs(10), task).await.unwrap().unwrap(), 0);
        assert!(f.output().contains(&format!("Continue this conversation: cargo run -p kumi -- -r {id}")), "{}", f.output());
    }
});

/// A model server on this computer, as llama.cpp's or vLLM's answers: its one model, and every chat answered with
/// `words`, a delta each.
async fn model_server(words: &'static [&'static str]) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { break };
            tokio::spawn(async move {
                // The request's head, then as much body as it says.
                let (mut raw, mut buffer) = (Vec::new(), [0; 8192]);
                let (head_end, length) = loop {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    raw.extend_from_slice(&buffer[..n]);
                    if let Some(end) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&raw[..end]).to_ascii_lowercase();
                        let length = head
                            .lines()
                            .find_map(|line| line.strip_prefix("content-length:").and_then(|n| n.trim().parse::<usize>().ok()))
                            .unwrap_or(0);
                        break (end + 4, length);
                    }
                };
                while raw.len() < head_end + length {
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    raw.extend_from_slice(&buffer[..n]);
                }
                let head = String::from_utf8_lossy(&raw[..head_end]).into_owned();
                let (kind, body) = if head.split_whitespace().nth(1).is_some_and(|path| path.ends_with("/chat/completions")) {
                    let mut body = String::new();
                    for (at, word) in words.iter().enumerate() {
                        let finish = if at + 1 == words.len() { json!("stop") } else { Value::Null };
                        let chunk = json!({"id": "chatcmpl-1", "object": "chat.completion.chunk", "model": "tiny",
                            "choices": [{"index": 0, "delta": {"content": word}, "finish_reason": finish}]});
                        body.push_str(&format!("data: {chunk}\n\n"));
                    }
                    body.push_str("data: [DONE]\n\n");
                    ("text/event-stream", body)
                } else {
                    ("application/json", json!({"object": "list", "data": [{"id": "tiny", "object": "model"}]}).to_string())
                };
                let response =
                    format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    url
}
/// The same production session as the terminal, driven entirely by an async host. The host
/// doesn't need spawn_local, a terminal, or a polling loop on the UI thread.
#[tokio::test]
async fn desktop_streams_an_answer_before_its_reply_and_can_open_again_after_shutdown() {
    use kumi::desktop::{op, open, KernelEvent, Reply, SessionEvent, Target, TurnState, Update};
    let f = Fixture::new(false);
    let url = model_server(&["A low shelf ", "lifts or cuts ", "everything below it."]).await;
    f.settings(json!({"model": "tiny-server/tiny", "modelServers": [{"name": "Tiny Server", "baseURL": url}],
        "updateCheck": false, "modelCatalog": false, "keepAwake": false, "libraryFolders": []}));
    let mut session = open(Target::Chat, f.env.clone()).unwrap();
    assert!(matches!(session.recv().await, Some(Update::Hello { .. })));
    assert!(open(Target::Chat, f.env.clone()).is_err());
    let start = session.post(op::Start {}).unwrap();
    let mut answer = String::new();
    let mut submission = None;
    let mut complete = false;
    loop {
        match session.recv().await.expect("the worker stopped before answering") {
            Update::Reply { id, reply } if id == start => {
                assert!(matches!(reply.unwrap(), Reply::Start(())));
                submission = Some(
                    session
                        .post(op::Submit {
                            input: "What does a low shelf do?".into(),
                            pinned: None,
                            attachments: vec![],
                            references: vec![],
                        })
                        .unwrap(),
                );
            }
            Update::Event(SessionEvent::Kernel(KernelEvent::Text { text })) => answer.push_str(&text),
            Update::Event(SessionEvent::TurnComplete { .. }) => complete = true,
            Update::Reply { id, reply } => {
                assert_eq!(Some(id), submission);
                assert!(matches!(reply.unwrap(), Reply::Submit(())));
                assert!(complete);
                assert_eq!(answer, "A low shelf lifts or cuts everything below it.");
                break;
            }
            Update::Fatal(why) => panic!("{why}"),
            _ => {}
        }
    }
    session.close();
    assert!(session.post(op::Start {}).is_err());
    let mut closed = false;
    loop {
        match session.recv().await.expect("missing shutdown confirmation") {
            Update::Snapshot(snapshot) => closed |= snapshot.status.state == TurnState::Closed,
            Update::Ended { drained } => {
                assert!(drained && closed);
                break;
            }
            Update::Fatal(why) => panic!("{why}"),
            _ => {}
        }
    }
    assert!(session.recv().await.is_none());
    // Invalid settings fail on the worker and free the process slot too.
    let mut bad = f.env.clone();
    bad.insert("KUMI_MODEL".into(), "invalid".into());
    let mut failed = open(Target::Chat, bad).unwrap();
    assert!(matches!(failed.recv().await, Some(Update::Fatal(why)) if why.contains("KUMI_MODEL")));
    assert!(failed.recv().await.is_none());
    let mut again = open(Target::Chat, f.env.clone()).unwrap();
    again.close();
    while let Some(update) = again.recv().await {
        if let Update::Ended { drained } = update {
            assert!(drained);
            return;
        }
    }
    panic!("no shutdown confirmation");
}

case!(print_answers_one_request_and_ends, async {
    let f = Fixture::new(false);
    let url = model_server(&["A low shelf ", "lifts or cuts ", "everything below it."]).await;
    f.settings(json!({"model": "tiny-server/tiny", "modelServers": [{"name": "Tiny Server", "baseURL": url}],
        "updateCheck": false, "modelCatalog": false, "libraryFolders": []}));
    let ask = |json: bool| {
        let mut args = vec!["-p", "What does a low shelf do?", "--inference-only"];
        if json {
            args.push("--json");
        }
        tokio::time::timeout(std::time::Duration::from_secs(30), run(f.io(&args), unused_factory()))
    };
    assert_eq!(ask(false).await.expect("kumi -p ends"), 0, "stdout: {}; stderr: {}", f.output(), f.err.0.borrow());
    assert_eq!(f.output(), "A low shelf lifts or cuts everything below it.\n");
    assert!(f.err.0.borrow().is_empty(), "{}", f.err.0.borrow());
    // Each event the session sends, a JSON line each.
    f.out.0.borrow_mut().clear();
    assert_eq!(ask(true).await.expect("kumi -p --json ends"), 0, "stderr: {}", f.err.0.borrow());
    let events: Vec<Value> = f.output().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let words: String = events.iter().filter(|e| e["type"] == "text").map(|e| e["text"].as_str().unwrap()).collect();
    assert_eq!(words, "A low shelf lifts or cuts everything below it.");
    let ends: Vec<&Value> = events.iter().filter(|e| e["type"] == "turn-complete").map(|e| &e["result"]["stopReason"]).collect();
    assert_eq!(ends, [&json!("completed")]);
});
// With no model chosen Kumi takes the first there is, and says which: every front end hears it (`kumi -p --json` prints it).
case!(the_model_kumi_chooses_itself_is_said, async {
    let f = Fixture::new(false);
    let url = model_server(&["Done."]).await;
    f.settings(json!({"modelServers": [{"name": "Tiny Server", "baseURL": url}], "updateCheck": false, "modelCatalog": false,
        "libraryFolders": []}));
    let ask = run(f.io(&["-p", "hello", "--inference-only", "--json"]), unused_factory());
    assert_eq!(tokio::time::timeout(std::time::Duration::from_secs(30), ask).await.expect("kumi -p ends"), 0, "{}", f.err.0.borrow());
    let events: Vec<Value> = f.output().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let said: Vec<&Value> = events.iter().filter(|e| e["type"] == "model-changed").collect();
    assert_eq!(said, [&json!({"type": "model-changed", "model": "tiny-server/tiny", "fast": false})], "{events:?}");
});
case!(print_says_what_went_wrong_and_how_to_use_it, async {
    let f = Fixture::new(false);
    f.settings(json!({"model": "anthropic/claude-sonnet-5-5", "updateCheck": false, "modelCatalog": false, "libraryFolders": []}));
    assert_eq!(run(f.io(&["-p", "hello", "--inference-only"]), unused_factory()).await, 1);
    assert_eq!(f.output(), "");
    assert!(f.err.0.borrow().contains("Not signed in to Anthropic"), "{}", f.err.0.borrow());
    for (args, said) in [
        (&["-p"][..], "-p \"<request>\" [--json]"),
        (&["-p", "hello", "-r"], "With -p, say which conversation"),
        (&["--json"], "No option called --json"),
    ] {
        f.err.0.borrow_mut().clear();
        assert_eq!(run(f.io(args), unused_factory()).await, 1, "{args:?}");
        assert!(f.err.0.borrow().contains(said), "{args:?}: {}", f.err.0.borrow());
    }
});

case!(print_answers_through_a_daws_bridge_too, async {
    let mut f = Fixture::new(false);
    let url = model_server(&["Done: ", "the kick is 2 dB louder."]).await;
    let config = f.folder.path().join("bridge.json");
    std::fs::write(&config, "{}").unwrap();
    f.env.insert("KUMI_BRIDGE_CONFIG".into(), config.display().to_string());
    f.settings(json!({"model": "tiny-server/tiny", "modelServers": [{"name": "Tiny Server", "baseURL": url}],
        "updateCheck": false, "modelCatalog": false, "libraryFolders": []}));
    // The DAW's integration as the app makes it, over a bridge that's here.
    let made = Rc::new(Cell::new(false));
    let mark = made.clone();
    let factory = AbletonFactory(Rc::new(move |options: kumi_daw_ableton::AbletonOptions| {
        mark.set(true);
        assert!(options.bridge_config.is_some());
        let connection = options.on_connection;
        create_inference_only_integration(Rc::new(move |state| connection(state, None)))
    }));
    let args = ["-p", "make the kick louder", "--bridge-config", config.to_str().unwrap()];
    let code = tokio::time::timeout(std::time::Duration::from_secs(30), run(f.io(&args), factory)).await.expect("kumi -p ends");
    assert_eq!(code, 0, "stdout: {}; stderr: {}", f.output(), f.err.0.borrow());
    assert!(made.get(), "the DAW's integration was made");
    assert_eq!(f.output(), "Done: the kick is 2 dB louder.\n");
});

/// The panel's two devices, in the order Kumi names them.
const PANEL_DEVICES: [&str; 2] = ["Kumi Panel", "Kumi Panel Strip"];

/// Every page address in a device's file, its window's boxes among them.
fn page_addresses(bytes: &[u8]) -> Vec<url::Url> {
    fn texts(patcher: &serde_json::Value, found: &mut Vec<String>) {
        for item in patcher["boxes"].as_array().into_iter().flatten().map(|item| &item["box"]) {
            found.extend(item["text"].as_str().map(str::to_string));
            texts(&item["patcher"], found);
        }
    }
    let device = kumi_daw_ableton::devices::amxd::decode_amxd(bytes).expect("Live reads a device Kumi built");
    assert_eq!(device.kind, kumi_daw_ableton::devices::amxd::DeviceType::AudioEffect);
    let mut found = Vec::new();
    texts(&device.patcher["patcher"], &mut found);
    found
        .iter()
        .flat_map(|text| text.split(' '))
        .filter(|word| word.starts_with("file:"))
        .map(|word| url::Url::parse(word).unwrap())
        .collect()
}

/// A computer Live has been opened on: its own record of where the producer's User Library is, as Live writes it when it
/// starts. The folder in that library Kumi's devices go in.
fn with_user_library(f: &mut Fixture) -> std::path::PathBuf {
    let home = f.folder.path().to_path_buf();
    let (prefs, key) = if cfg!(windows) {
        (home.join("AppData/Roaming/Ableton/Live 12.4.15/Preferences"), "APPDATA")
    } else {
        (home.join("Library/Preferences/Ableton/Live 12.4.15"), "HOME")
    };
    f.env.insert("HOME".into(), home.display().to_string());
    let roaming = if cfg!(windows) { home.join("AppData/Roaming") } else { home.clone() };
    f.env.insert(key.into(), roaming.display().to_string());
    std::fs::create_dir_all(&prefs).unwrap();
    std::fs::write(
        prefs.join("Library.cfg"),
        format!(
            r#"<?xml version="1.0"?><Ableton><ContentLibrary><UserLibrary><LibraryProject Id="0"><ProjectName Value="User Library" /><ProjectPath Value="{}" /></LibraryProject></UserLibrary></ContentLibrary></Ableton>"#,
            home.display()
        ),
    )
    .unwrap();
    home.join("User Library").join("Kumi").join("Audio Effects")
}

/// What is in a folder, by name.
fn files_in(folder: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let entries = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap());
    entries.map(|entry| (entry.file_name().into_string().unwrap(), std::fs::read(entry.path()).unwrap())).collect()
}

// The devices can be opened in Live before Kumi has ever served the panel: its page is there from the start, and waits.
case!(making_the_panels_devices_leaves_the_page_they_read, async {
    let f = Fixture::new(false);
    let page = f.folder.path().join("panel.html");
    assert_eq!(run(f.io(&["panel", "device"]), unused_factory()).await, 0, "stderr: {}", f.err.0.borrow());
    let said = std::fs::read_to_string(&page).expect("the page the devices read");
    assert!(said.contains("Waiting for Kumi"), "{said}");
    let beside = std::fs::read_dir(f.folder.path())
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().file_name().to_string_lossy().contains("panel.html"));
    assert_eq!(beside.count(), 1, "and nothing half written beside it");
    // The page of a Kumi that serves the panel now is that Kumi's: made again, the devices leave it as it is. One holds
    // the panel's lock for as long as it runs.
    let lock = std::fs::File::create(f.folder.path().join(kumi::serve::ui::PANEL_LOCK)).unwrap();
    lock.try_lock().unwrap();
    std::fs::write(&page, "a running Kumi's page").unwrap();
    assert_eq!(run(f.io(&["panel", "device"]), unused_factory()).await, 0);
    assert_eq!(std::fs::read_to_string(&page).unwrap(), "a running Kumi's page");
    lock.unlock().unwrap();
    // An older one holds none, but is there: it answers on the port it wrote, or at least takes the call.
    let older = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let endpoint = serde_json::json!({"version": 1, "port": older.local_addr().unwrap().port()});
    std::fs::write(f.folder.path().join("ui.json"), endpoint.to_string()).unwrap();
    assert_eq!(run(f.io(&["panel", "device"]), unused_factory()).await, 0);
    assert_eq!(std::fs::read_to_string(&page).unwrap(), "a running Kumi's page");
    // Killed, it leaves a page that sends the device to a port nobody is on: the waiting page takes its place.
    drop(older);
    assert_eq!(run(f.io(&["panel", "device"]), unused_factory()).await, 0);
    assert_eq!(std::fs::read_to_string(&page).unwrap(), said);
});

case!(the_panels_two_devices_are_built_where_kumi_keeps_them_and_it_says_how_to_put_them_in_live, async {
    let f = Fixture::new(false);
    assert_eq!(run(f.io(&["panel", "device"]), unused_factory()).await, 0, "stderr: {}", f.err.0.borrow());
    let folder = f.folder.path().join("devices");
    assert_eq!(
        f.output(),
        format!(
            "Kumi's devices for Live are in {}:\n  \
             Kumi Panel: its Open Kumi button shows the panel in a window of its own.\n  \
             Kumi Panel Strip: shows the panel on the device itself, in less room.\n\
             Kumi Panel is now the window; the panel on the device itself, which had that name, is now Kumi Panel Strip.\n\
             Only one panel can be connected at a time, so use one of them.\n\
             Run this with --install to put them in your User Library's Kumi/Audio Effects folder, where Live's Browser lists them.\n",
            folder.display()
        )
    );
    let built = files_in(&folder);
    assert_eq!(
        built.keys().collect::<Vec<_>>(),
        ["Kumi Panel Strip.amxd", "Kumi Panel.amxd"],
        "both, and nothing half-written beside them"
    );
    // Each opens this home's page, the one `kumi --panel` writes while it serves: the window's when it loads and on Reload.
    let page = f.folder.path().join("panel.html");
    let opened = |name: &str| page_addresses(&built[name]).iter().map(|address| address.to_file_path().unwrap()).collect::<Vec<_>>();
    assert_eq!(opened("Kumi Panel.amxd"), [page.clone(), page.clone()]);
    assert_eq!(opened("Kumi Panel Strip.amxd"), [page]);
    // Built again, they are already the ones Kumi makes, and it says so rather than pretending to have written them.
    f.out.0.borrow_mut().clear();
    assert_eq!(run(f.io(&["panel", "device"]), unused_factory()).await, 0);
    assert_eq!(f.output().matches(" (already the one Kumi makes).\n").count(), 2, "{}", f.output());
    assert_eq!(files_in(&folder), built);
});

case!(installing_the_panels_devices_puts_both_where_live_lists_the_producers_own_and_touches_nothing_else, async {
    let mut f = Fixture::new(false);
    let library = with_user_library(&mut f);
    assert_eq!(kumi_daw_ableton::panel_device::library_folder(), "Kumi/Audio Effects", "with Kumi Ears and the devices Kumi builds");
    // What is there already: the Kumi Panel an older Kumi put there, a test device, and one of the producer's own.
    std::fs::create_dir_all(&library).unwrap();
    std::fs::write(library.join("Kumi Panel.amxd"), "the panel device of an older Kumi").unwrap();
    std::fs::write(library.join("Kumi Panel Test C.amxd"), "a test device").unwrap();
    std::fs::write(library.join("My Echo.amxd"), "the producer's own").unwrap();
    assert_eq!(run(f.io(&["panel", "device", "--install"]), unused_factory()).await, 0, "stderr: {}", f.err.0.borrow());
    let said = f.output();
    assert!(said.contains(&format!("\nKumi put Kumi Panel and Kumi Panel Strip in your User Library: {}.\n", library.display())), "{said}");
    assert!(said.contains("Only one panel can be connected at a time"), "{said}");
    assert!(said.contains("under User Library → Kumi → Audio Effects"), "{said}");
    assert!(!said.contains("Run this with --install"), "{said}");
    // What it put there is what it built, over the older one; the rest is as it was.
    let (installed, built) = (files_in(&library), files_in(&f.folder.path().join("devices")));
    assert_eq!(
        installed.keys().collect::<Vec<_>>(),
        ["Kumi Panel Strip.amxd", "Kumi Panel Test C.amxd", "Kumi Panel.amxd", "My Echo.amxd"]
    );
    for name in PANEL_DEVICES.map(|name| format!("{name}.amxd")) {
        assert_eq!(installed[&name], built[&name], "{name}");
    }
    assert_eq!(installed["Kumi Panel Test C.amxd"], b"a test device");
    assert_eq!(installed["My Echo.amxd"], b"the producer's own");
    // Again: both are there. Then with one gone: it alone is put back.
    f.out.0.borrow_mut().clear();
    assert_eq!(run(f.io(&["panel", "device", "--install"]), unused_factory()).await, 0);
    assert!(
        f.output().contains(&format!("\nKumi already had Kumi Panel and Kumi Panel Strip in your User Library: {}.\n", library.display())),
        "{}",
        f.output()
    );
    std::fs::remove_file(library.join("Kumi Panel Strip.amxd")).unwrap();
    f.out.0.borrow_mut().clear();
    assert_eq!(run(f.io(&["panel", "device", "--install"]), unused_factory()).await, 0);
    let expected = format!("\nKumi put Kumi Panel Strip in your User Library: {}. It already had Kumi Panel there.\n", library.display());
    assert!(f.output().contains(&expected), "{}", f.output());
    assert_eq!(files_in(&library), installed);
});

/// Puts a folder where a device's file would go, so that file can't be written, and the others can.
fn block(folder: &std::path::Path, device: &str) {
    std::fs::create_dir_all(folder.join(format!("{device}.amxd")).join("in the way")).unwrap();
}

/// The files in a folder, by name; what stands in the way of one isn't a file.
fn file_names(folder: &std::path::Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap());
    let mut names: Vec<String> =
        entries.filter(|entry| entry.path().is_file()).map(|entry| entry.file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

case!(a_device_that_cannot_be_put_in_the_user_library_is_said_with_what_was_and_fails, async {
    for (blocked, other) in [("Kumi Panel Strip", "Kumi Panel"), ("Kumi Panel", "Kumi Panel Strip")] {
        let mut f = Fixture::new(false);
        let library = with_user_library(&mut f);
        block(&library, blocked);
        // The first time the other is put there; the second it is already. Neither time does it say the blocked one was.
        for became in ["put there", "already there"] {
            f.out.0.borrow_mut().clear();
            f.err.0.borrow_mut().clear();
            assert_eq!(run(f.io(&["panel", "device", "--install"]), unused_factory()).await, 1, "{blocked}, stdout: {}", f.output());
            let said = f.err.0.borrow().clone();
            assert!(
                said.contains(&format!("Kumi couldn't put both devices in your User Library ({}). Kumi Panel: ", library.display())),
                "{said}"
            );
            assert!(said.contains(&format!(" {other}: {became}.")), "{said}");
            assert!(said.contains(&format!(" {blocked}: not put there: ")), "{said}");
            // Kumi's own folder has both, and it says so; nothing on the screen says the library does.
            assert!(f.output().starts_with("Kumi's devices for Live are in "), "{}", f.output());
            assert!(!f.output().contains("in your User Library: ") && !f.output().contains("In Live's Browser they're"), "{}", f.output());
            assert_eq!(file_names(&library), [format!("{other}.amxd")], "nothing half-written is left beside it");
        }
        assert_eq!(files_in(&f.folder.path().join("devices")).len(), 2);
    }
});

case!(a_device_that_cannot_be_built_in_kumis_folder_is_said_with_what_was_and_goes_no_further, async {
    let mut f = Fixture::new(false);
    let library = with_user_library(&mut f);
    let folder = f.folder.path().join("devices");
    block(&folder, "Kumi Panel Strip");
    for (args, library_said) in [(&["panel", "device"][..], false), (&["panel", "device", "--install"], true)] {
        f.err.0.borrow_mut().clear();
        assert_eq!(run(f.io(args), unused_factory()).await, 1, "stdout: {}", f.output());
        let said = f.err.0.borrow().clone();
        assert!(said.contains(&format!("Kumi couldn't put both devices in its own folder ({}). Kumi Panel: ", folder.display())), "{said}");
        assert!(said.contains(" Kumi Panel Strip: not put there: "), "{said}");
        assert_eq!(said.contains("Nothing was put in your User Library."), library_said, "{said}");
        assert_eq!(f.output(), "", "nothing says the devices are there");
        assert_eq!(file_names(&folder), ["Kumi Panel.amxd"]);
        assert!(!library.exists(), "nothing was put in the library");
    }
});

case!(with_no_user_library_the_panels_devices_stay_put_and_the_way_to_put_them_there_is_said, async {
    let mut f = Fixture::new(false);
    // A computer Live has never started on: no Library.cfg names a User Library, and Kumi must not guess one.
    f.env.insert("HOME".into(), f.folder.path().join("home").display().to_string());
    f.env.insert("APPDATA".into(), f.folder.path().join("home").display().to_string());
    assert_eq!(run(f.io(&["panel", "device", "--install"]), unused_factory()).await, 0, "stderr: {}", f.err.0.borrow());
    let folder = f.folder.path().join("devices");
    assert!(!f.folder.path().join("User Library").exists(), "nothing was guessed into a User Library");
    assert!(f.output().starts_with(&format!("Kumi's devices for Live are in {}:\n", folder.display())), "{}", f.output());
    assert!(f.output().contains("Kumi couldn't find Live's User Library on this computer"), "{}", f.output());
    assert!(f.output().contains("Copy them into your User Library's Kumi/Audio Effects folder"), "{}", f.output());
    assert_eq!(files_in(&folder).len(), 2);
});
