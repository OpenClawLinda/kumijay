//! Process-level startup checks: exercise the shipped entrypoint and existing data schema.
use std::process::{Command, Output, Stdio};
fn run(home: &std::path::Path, args: &[&str], installed: bool) -> Output {
    command(home, args, installed).output().unwrap()
}
fn command(home: &std::path::Path, args: &[&str], installed: bool) -> Command {
    command_of(env!("CARGO_BIN_EXE_kumi").as_ref(), home, args, installed)
}
fn command_of(kumi: &std::path::Path, home: &std::path::Path, args: &[&str], installed: bool) -> Command {
    let mut command = Command::new(kumi);
    command.args(args).stdin(Stdio::null()).env("KUMI_HOME", home).env("KUMI_NO_UPDATE_CHECK", "1").env("KUMI_UI", "plain");
    for name in [
        "KUMI_MODEL",
        "KUMI_SETTINGS_FILE",
        "KUMI_AUTH_FILE",
        "KUMI_BRIDGE_CONFIG",
        "AI_GATEWAY_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "OPENCODE_API_KEY",
        "LM_API_TOKEN",
    ] {
        command.env_remove(name);
    }
    if installed {
        command.env("KUMI_INSTALLED", "1");
    } else {
        command.env_remove("KUMI_INSTALLED");
    }
    command
}
#[test]
fn native_entrypoint_serves_version_help_and_errors() {
    let home = tempfile::tempdir().unwrap();
    let version = run(home.path(), &["--version"], false);
    assert!(version.status.success(), "{}", String::from_utf8_lossy(&version.stderr));
    assert_eq!(String::from_utf8_lossy(&version.stdout), format!("Kumi {}\n", kumi::KUMI_VERSION));
    assert!(version.stderr.is_empty());
    for installed in [false, true] {
        let help = run(home.path(), &["--help"], installed);
        assert!(help.status.success());
        assert_eq!(String::from_utf8_lossy(&help.stdout), kumi::cli::help(installed));
        assert!(help.stderr.is_empty());
    }
    let invalid = run(home.path(), &["--unknown"], false);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&invalid.stderr).starts_with("Kumi:"));
    assert!(!home.path().join("settings.json").exists());
    assert!(!home.path().join("auth.json").exists());
}
#[test]
fn native_process_reads_existing_settings_and_credentials_without_rewriting_them() {
    let home = tempfile::tempdir().unwrap();
    let settings=br#"{"model":"anthropic/claude-sonnet-5-5","effort":"high","libraryFolders":[],"updateCheck":false,"voice":{"language":"ja","send":true}}"#;
    let auth = br#"{"version":1,"credentials":{"anthropic":{"type":"api-key","key":"sk-ant-existing-private-fixture-0000"}}}"#;
    std::fs::write(home.path().join("settings.json"), settings).unwrap();
    let auth_file = home.path().join("auth.json");
    std::fs::write(&auth_file, auth).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&auth_file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let model = run(home.path(), &["model"], true);
    assert!(model.status.success(), "{}", String::from_utf8_lossy(&model.stderr));
    assert!(String::from_utf8_lossy(&model.stdout).contains("anthropic/claude-sonnet-5-5"));
    let providers = run(home.path(), &["auth"], true);
    assert!(providers.status.success(), "{}", String::from_utf8_lossy(&providers.stderr));
    assert!(String::from_utf8_lossy(&providers.stdout).contains("anthropic     API key saved in Kumi"));
    assert!(!String::from_utf8_lossy(&providers.stdout).contains("sk-ant-existing"));
    assert_eq!(std::fs::read(home.path().join("settings.json")).unwrap(), settings);
    assert_eq!(std::fs::read(auth_file).unwrap(), auth);
}
/// Settings and a sign-in from a Kumi that has a provider this one doesn't: this one starts, and says so in plain words.
#[test]
fn a_model_and_sign_in_of_another_kumi_stop_nothing_and_are_said() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("settings.json"), br#"{"model":"other-plan/some-model","updateCheck":false}"#).unwrap();
    let auth_file = home.path().join("auth.json");
    let auth = br#"{"version":1,"credentials":{"other-plan":{"type":"oauth","access":"private-access","refresh":"private-refresh","expires":1,"accountId":"a"}}}"#;
    std::fs::write(&auth_file, auth).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&auth_file, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
    for args in [&["--inference-only", "-p", "hello"][..], &["doctor"]] {
        let ran = run(home.path(), args, true);
        let said = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
        assert!(said.contains("This Kumi doesn't support the sign-in saved for other-plan, so it isn't used."), "{args:?}: {said}");
        assert!(!said.contains("private-") && !said.contains("panicked"), "{args:?}: {said}");
    }
    assert_eq!(std::fs::read(auth_file).unwrap(), auth);
}
/// A KUMI_HOME that isn't a full path makes no panel device, as the rest of Kumi refuses one for its settings. Run in a
/// folder of its own, so a Kumi that did write there leaves nothing in the checkout.
#[test]
fn a_kumi_home_that_is_not_a_full_path_makes_no_panel_device_and_says_so() {
    let started_in = tempfile::tempdir().unwrap();
    let made = command("kumi-home".as_ref(), &["panel", "device"], false).current_dir(started_in.path()).output().unwrap();
    let said = String::from_utf8_lossy(&made.stderr);
    assert_eq!(made.status.code(), Some(1), "stdout: {}", String::from_utf8_lossy(&made.stdout));
    assert!(said.contains("couldn't build the panel's devices") && said.contains("KUMI_HOME"), "{said}");
    assert_eq!(said.matches("isn't a full path").count(), 1, "said once, not once a device: {said}");
    assert!(made.stdout.is_empty(), "neither device is said to be made: {}", String::from_utf8_lossy(&made.stdout));
    assert!(std::fs::read_dir(started_in.path()).unwrap().next().is_none(), "nothing was written where Kumi was started");
}
/// A write that stops partway, as on a full disk (here, at a limit on a file's size that only the smaller device fits
/// under), leaves the file that was there as it was and nothing of the new one, and Kumi says which device it couldn't put.
#[cfg(unix)]
#[test]
fn a_device_half_written_is_taken_away_and_the_one_it_was_to_replace_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (home, library) = (dir.path().join(".kumi"), dir.path().join("User Library/Kumi/Audio Effects"));
    let prefs = dir.path().join("Library/Preferences/Ableton/Live 12.4.15");
    std::fs::create_dir_all(&prefs).unwrap();
    std::fs::create_dir_all(&library).unwrap();
    let place =
        format!(r#"<UserLibrary><ProjectName Value="User Library" /><ProjectPath Value="{}" /></UserLibrary>"#, dir.path().display());
    std::fs::write(prefs.join("Library.cfg"), place).unwrap();
    std::fs::write(library.join("Kumi Panel.amxd"), "an older Kumi's").unwrap();
    let limited = |args: &[&str]| {
        let kumi = env!("CARGO_BIN_EXE_kumi");
        // Of 512 bytes each. A write past it is refused rather than ending Kumi, as a full disk refuses one.
        let shell = r#"trap '' XFSZ; ulimit -f 16; exec "$0" "$@""#;
        let mut command = command_of("/bin/sh".as_ref(), &home, &[&["-c", shell, kumi], args].concat(), false);
        command.env("HOME", dir.path()).env("KUMI_PROCESSES", "none").output().unwrap()
    };
    let names = |folder: &std::path::Path| {
        let mut names: Vec<String> =
            std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    // Kumi's own folder first.
    let made = limited(&["panel", "device"]);
    let said = String::from_utf8_lossy(&made.stderr).into_owned();
    assert_eq!(made.status.code(), Some(1), "{said}");
    assert!(said.contains(" Kumi Panel: not put there: ") && said.contains(" Kumi Panel Strip: put there."), "{said}");
    assert!(!said.contains("older one"), "there was none: {said}");
    assert_eq!(names(&home.join("devices")), ["Kumi Panel Strip.amxd"]);
    // Then the library, with both built.
    assert!(command(&home, &["panel", "device"], false).output().unwrap().status.success());
    let made = limited(&["panel", "device", "--install"]);
    let said = String::from_utf8_lossy(&made.stderr).into_owned();
    assert_eq!(made.status.code(), Some(1), "{said}");
    assert!(said.contains("in your User Library (") && said.contains(" Kumi Panel Strip: put there."), "{said}");
    assert!(said.contains(" Kumi Panel: not put there: ") && said.contains(", and the older one is still there."), "{said}");
    assert_eq!(names(&library), ["Kumi Panel Strip.amxd", "Kumi Panel.amxd"]);
    assert_eq!(std::fs::read_to_string(library.join("Kumi Panel.amxd")).unwrap(), "an older Kumi's");
}
/// `kumi --panel` starts its session before it serves it, so the first prompt gets that session's own answer (here, that no
/// model is chosen) rather than a refusal that nothing was started.
#[cfg(unix)]
#[tokio::test]
async fn the_panels_first_prompt_reaches_a_started_session() {
    use futures::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join(".kumi");
    let mut panel = command(&home, &["--panel"], false)
        .env("HOME", dir.path())
        .env("KUMI_REMOTE_SCRIPTS_DIR", dir.path().join("scripts"))
        .env("KUMI_PROCESSES", "none")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let address = loop {
        if let Ok(said) = std::fs::read(home.join("ui.json")) {
            break serde_json::from_slice::<serde_json::Value>(&said).unwrap();
        }
        assert!(panel.try_wait().unwrap().is_none(), "the panel ended before it served");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    };
    let stream = tokio::net::TcpStream::connect(("127.0.0.1", address["port"].as_u64().unwrap() as u16)).await.unwrap();
    let (mut socket, _) = tokio_tungstenite::client_async(address["ws"].as_str().unwrap(), stream).await.unwrap();
    socket.send(Message::Text(r#"{"type":"prompt","text":"hello"}"#.into())).await.unwrap();
    let mut heard = Vec::new();
    while !heard.iter().any(|said: &serde_json::Value| said["type"] == "turn.done") {
        match tokio::time::timeout(std::time::Duration::from_secs(20), socket.next()).await {
            Ok(Some(Ok(Message::Text(text)))) => heard.push(serde_json::from_str(&text).unwrap()),
            Ok(Some(Ok(_))) => {}
            other => panic!("the prompt was never answered: {other:?} after {heard:?}"),
        }
    }
    let _ = panel.kill();
    let _ = panel.wait();
    let error = heard.iter().find(|said| said["type"] == "error").unwrap_or_else(|| panic!("no word of why: {heard:?}"));
    assert!(error["message"].as_str().unwrap().contains("Choose a model"), "{heard:?}");
}
/// A model server for one program: it lists `models`, answers every request in a word, and keeps which model each asked for.
#[cfg(unix)]
fn models_server(models: &'static [&'static str]) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let keep = asked.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let (Ok(mut socket), keep) = (socket, keep.clone()) else { continue };
            std::thread::spawn(move || {
                let (mut raw, mut buffer) = (Vec::new(), [0; 8192]);
                let body = loop {
                    let Ok(n @ 1..) = socket.read(&mut buffer) else { return };
                    raw.extend_from_slice(&buffer[..n]);
                    let text = String::from_utf8_lossy(&raw).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let length =
                        head.lines().find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok());
                    if body.len() >= length.unwrap_or(0) {
                        break body.to_string();
                    }
                };
                let (kind, said) = match serde_json::from_str::<serde_json::Value>(&body) {
                    Ok(request) => {
                        keep.lock().unwrap().push(request["model"].as_str().unwrap_or_default().to_string());
                        let chunk = serde_json::json!({"id": "c", "object": "chat.completion.chunk", "model": request["model"],
                            "choices": [{"index": 0, "delta": {"content": "Done."}, "finish_reason": "stop"}]});
                        ("text/event-stream", format!("data: {chunk}\n\ndata: [DONE]\n\n"))
                    }
                    Err(_) => {
                        let models: Vec<_> = models.iter().map(|id| serde_json::json!({"id": id, "object": "model"})).collect();
                        ("application/json", serde_json::json!({"object": "list", "data": models}).to_string())
                    }
                };
                let head =
                    format!("HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", said.len());
                let _ = socket.write_all(format!("{head}{said}").as_bytes());
            });
        }
    });
    (url, asked)
}
/// The whole way: a model chosen in the panel is the one its service is asked for from the next prompt, and the one the next
/// Kumi starts with.
#[cfg(unix)]
#[tokio::test]
async fn a_model_chosen_in_the_panel_answers_the_next_prompt() {
    use futures::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join(".kumi");
    let (url, asked) = models_server(&["kick", "snare"]);
    std::fs::create_dir_all(&home).unwrap();
    let settings = serde_json::json!({"model": "tiny-server/kick", "modelServers": [{"name": "Tiny Server", "baseURL": url}],
        "updateCheck": false, "modelCatalog": false, "libraryFolders": []});
    std::fs::write(home.join("settings.json"), settings.to_string()).unwrap();
    let mut panel = command(&home, &["--panel"], false)
        .env("HOME", dir.path())
        .env("KUMI_REMOTE_SCRIPTS_DIR", dir.path().join("scripts"))
        .env("KUMI_PROCESSES", "none")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let address = loop {
        if let Ok(said) = std::fs::read(home.join("ui.json")) {
            break serde_json::from_slice::<serde_json::Value>(&said).unwrap();
        }
        assert!(panel.try_wait().unwrap().is_none(), "the panel ended before it served");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    };
    let stream = tokio::net::TcpStream::connect(("127.0.0.1", address["port"].as_u64().unwrap() as u16)).await.unwrap();
    let (mut socket, _) = tokio_tungstenite::client_async(address["ws"].as_str().unwrap(), stream).await.unwrap();
    // Each message, and what the panel then waits for.
    for (says, until) in [
        (r#"{"type":"prompt","text":"one"}"#, "turn.done"),
        (r#"{"type":"models"}"#, "models"),
        (r#"{"type":"model","model":"tiny-server/snare"}"#, "model"),
        (r#"{"type":"prompt","text":"two"}"#, "turn.done"),
    ] {
        socket.send(Message::Text(says.into())).await.unwrap();
        loop {
            match tokio::time::timeout(std::time::Duration::from_secs(20), socket.next()).await {
                Ok(Some(Ok(Message::Text(text)))) => {
                    let said: serde_json::Value = serde_json::from_str(&text).unwrap();
                    assert!(said["type"] != "error" && said["type"] != "model.failed", "{says}: {said}");
                    if said["type"] == until && said["done"] != false {
                        break;
                    }
                }
                Ok(Some(Ok(_))) => {}
                other => panic!("{says}: nothing more came: {other:?}"),
            }
        }
    }
    let _ = panel.kill();
    let _ = panel.wait();
    assert_eq!(*asked.lock().unwrap(), ["kick", "snare"]);
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(home.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved["model"], "tiny-server/snare");
}
/// A decaying tone, as a 16-bit mono WAV: a hit `kumi design` can read without a decoder.
fn hit(path: &std::path::Path, hz: f64) {
    let (rate, samples) = (44_100u32, 22_050u32);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + samples * 2).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    for (value, width) in [(16u32, 4), (1, 2), (1, 2), (rate, 4), (rate * 2, 4), (2, 2), (16, 2)] {
        bytes.extend_from_slice(&value.to_le_bytes()[..width]);
    }
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(samples * 2).to_le_bytes());
    for n in 0..samples {
        let t = n as f64 / rate as f64;
        bytes.extend_from_slice(&((0.7 * (std::f64::consts::TAU * hz * t).sin() * (-t * 8.0).exp() * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, bytes).unwrap();
}
#[test]
fn kumi_design_renders_a_request_headless_and_refuses_in_json() {
    let home = tempfile::tempdir().unwrap();
    let (low, high) = (home.path().join("Low.wav"), home.path().join("High.wav"));
    hit(&low, 98.0);
    hit(&high, 1500.0);
    let request = serde_json::json!({"op": "fuse", "mode": "loop", "seed": 3, "options": {"bpm": 100, "bars": 1},
        "sources": [{"file": low, "name": "Low"}, {"file": high}]})
    .to_string();
    let render = |out: &std::path::Path| {
        let done = run(home.path(), &["design", "--json", &request, "--out", out.to_str().unwrap()], false);
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        serde_json::from_slice::<serde_json::Value>(&done.stdout).unwrap()
    };
    let (first, second) = (home.path().join("one.wav"), home.path().join("two.wav"));
    let answer = render(&first);
    assert_eq!(answer["seed"], 3);
    assert_eq!(answer["duration"], 2.4, "one bar at 100 BPM");
    assert!(answer.get("artifact_id").is_none() && !answer.to_string().contains(home.path().to_str().unwrap()), "no paths come back");
    render(&second);
    assert!(std::fs::read(&first).unwrap() == std::fs::read(&second).unwrap(), "the same request and seed, the same bytes");
    // A refusal is a JSON line too, and nothing is written.
    let bad = serde_json::json!({"op": "stack", "sources": [{"file": low}]}).to_string();
    let none = home.path().join("none.wav");
    let refused = run(home.path(), &["design", "--json", &bad, "--out", none.to_str().unwrap()], false);
    assert_eq!(refused.status.code(), Some(1));
    let said: serde_json::Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert!(said["error"].as_str().unwrap().contains("2 or more"), "{said}");
    assert!(!none.exists());
    assert!(!home.path().join("settings.json").exists(), "no settings read or written");
}

/// The built `kumi` gives its release to the crates under it as it starts (`kumi_types::version::set`), so a provider
/// hears it in the user agent: here the doctor asking a model server on this computer (OLLAMA_HOST), never kumi-types'
/// stand-in for a program that didn't set it.
#[test]
fn the_built_kumi_says_its_release_in_its_user_agent() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (heads, seen) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let (mut head, mut buffer) = (Vec::new(), [0u8; 4096]);
            while !head.windows(4).any(|end| end == b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => head.extend_from_slice(&buffer[..n]),
                }
            }
            // Kept before it's answered: the doctor can't end, and the heads be read, before this one is in.
            if heads.send(String::from_utf8_lossy(&head).to_ascii_lowercase()).is_err() {
                return;
            }
            let body = br#"{"version":"0.12.0","models":[]}"#;
            let answer =
                format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(answer.as_bytes()).and_then(|()| stream.write_all(body));
        }
    });
    let home = tempfile::tempdir().unwrap();
    let mut doctor = command(home.path(), &["doctor"], false);
    doctor.env("OLLAMA_HOST", address.to_string()).env("NO_PROXY", "*");
    for proxy in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "https_proxy", "http_proxy", "all_proxy", "no_proxy"] {
        doctor.env_remove(proxy);
    }
    let ran = doctor.output().unwrap();
    let heads: Vec<String> = seen.try_iter().collect();
    let agent = format!("\r\nuser-agent: kumi/{} (", kumi::KUMI_VERSION);
    assert!(!heads.is_empty(), "the doctor asked the model server nothing: {}", String::from_utf8_lossy(&ran.stdout));
    assert!(heads.iter().all(|head| head.contains(&agent)), "{heads:?}");
    assert!(!heads.iter().any(|head| head.contains(kumi_types::version::UNSET)), "{heads:?}");
}

/// The same release in the bridge's handshake (MCP clientInfo): `kumi serve` connecting to REAPER starts the host beside
/// its own program, here a stand-in beside a link to the built `kumi` that keeps the first line it's sent.
#[cfg(unix)]
#[test]
fn the_built_kumi_says_its_release_in_the_bridges_handshake() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    // The build makes this folder: tests run from an archive on another machine (Extended's) start without it.
    std::fs::create_dir_all(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let (bin, user, transport, state) =
        (dir.path().join("bin"), dir.path().join("user"), dir.path().join("transport"), dir.path().join("plugin/state"));
    for folder in [&bin, &user, &transport, state.parent().unwrap()] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let kumi = bin.join("kumi");
    if std::fs::hard_link(env!("CARGO_BIN_EXE_kumi"), &kumi).is_err() {
        std::fs::copy(env!("CARGO_BIN_EXE_kumi"), &kumi).unwrap();
    }
    let host = bin.join("daw-mcp-server");
    std::fs::write(&host, "#!/bin/sh\nIFS= read -r line\nprintf '%s\\n' \"$line\" > \"${0%/*}/handshake.json\"\n").unwrap();
    std::fs::set_permissions(&host, std::fs::Permissions::from_mode(0o700)).unwrap();
    // Kumi's extension in REAPER, as its receipt in the runtime's Kumi home says.
    let receipt = transport.join("bridges/reaper/install-receipt.json");
    std::fs::create_dir_all(receipt.parent().unwrap()).unwrap();
    let plugins = dir.path().join("REAPER/UserPlugins");
    std::fs::write(
        &receipt,
        serde_json::json!({
            "schema": daw_bridge::lifecycle::RECEIPT_SCHEMA, "daw": "reaper", "status": "installed",
            "target": plugins.join("reaper_kumi.so"), "reference": plugins.join("kumi-bridge-reference.json"),
            "generation": null, "version": null, "sha256": null, "updatedMs": 0,
        })
        .to_string(),
    )
    .unwrap();
    let mut serve = Command::new(&kumi)
        .args(["serve", "--stdio", "--state-dir"])
        .arg(&state)
        .arg("--kumi-home")
        .arg(&transport)
        .args(["--daw", "reaper"])
        .env("HOME", &user)
        .env("KUMI_HOME", user.join(".kumi"))
        .env("KUMI_PROCESSES", "none")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut to = serve.stdin.take().unwrap();
    let (lines, from) = std::sync::mpsc::channel();
    let stdout = serve.stdout.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if lines.send(serde_json::from_str::<serde_json::Value>(&line).unwrap()).is_err() {
                return;
            }
        }
    });
    let answer = |to: &mut std::process::ChildStdin, message: serde_json::Value| {
        writeln!(to, "{message}").unwrap();
        let id = message["id"].clone();
        loop {
            let said = from.recv_timeout(std::time::Duration::from_secs(30)).expect("an answer");
            if said["id"] == id {
                return said;
            }
        }
    };
    let initialize =
        serde_json::json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}});
    answer(&mut to, serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": initialize}));
    writeln!(to, "{}", serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).unwrap();
    let connect = serde_json::json!({"name": "connect", "arguments": {}});
    let connected = answer(&mut to, serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": connect}));
    drop(to);
    let _ = serve.wait();
    let line = std::fs::read_to_string(bin.join("handshake.json")).unwrap_or_else(|_| panic!("no host started: {connected}"));
    let handshake: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(handshake["method"], "initialize", "{handshake}");
    assert_eq!(handshake["params"]["clientInfo"], serde_json::json!({"name": "kumi", "version": kumi::KUMI_VERSION}));
}

/// Live's bridge, as far as a session starting asks it: it keeps what it was sent, and answers with an empty Set.
/// It can undo, as Live's does: what Kumi keeps to undo with is what still runs after a session that is never let go.
#[cfg(unix)]
const BRIDGE: &str = r#"#!/bin/sh
while IFS= read -r line; do
  printf '%s\n' "$line" >> "${0%/*}/asked"
  case "$line" in
    *'"method":"initialize"'*)
      version=${line#*'"protocolVersion":"'}
      said='{"protocolVersion":"'${version%%'"'*}'","capabilities":{"tools":{}},"serverInfo":{"name":"stand-in","version":"1"}}' ;;
    *'"method":"tools/list"'*)
      tools=
      for tool in live_status live_discover live_undo; do tools="$tools${tools:+,}{\"name\":\"$tool\",\"inputSchema\":{\"type\":\"object\"}}"; done
      said='{"tools":['$tools']}' ;;
    *'"method":"tools/call"'*)
      kind=${line#*'"kind":"'} items=
      case "$kind" in set*) items='{"ref":"7:set:0","objectIdentity":"song","name":"Set","tempo":120,"playing":false,"position":0}' ;; esac
      set='{"connected":true,"adapter":"remote-script","environment":{"liveVersion":"12.0"},"epoch":7,"kind":"'${kind%%'"'*}'","items":['$items'],"revision":"r1","truncated":false}'
      said='{"content":[],"structuredContent":'$set'}' ;;
    *) continue ;;
  esac
  id=${line#*'"id":'}
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "${id%%[,\}]*}" "$said"
done
"#;

/// `kumi --panel` with Live's bridge set up: ctrl+c closes its session before Kumi ends, so nothing is left running for
/// the shutdown's watchdog to end instead. The bridge is connected as it comes: Kumi starts the one beside its
/// own program, here a stand-in beside a link to the built `kumi`. With none connected a session holds little that runs on
/// after it, and that hid this.
#[cfg(unix)]
#[test]
fn ctrl_c_ends_the_panel_with_nothing_left_running() {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let kumi = bin.join("kumi");
    if std::fs::hard_link(env!("CARGO_BIN_EXE_kumi"), &kumi).is_err() {
        std::fs::copy(env!("CARGO_BIN_EXE_kumi"), &kumi).unwrap();
    }
    let host = bin.join("ableton-mcp-server");
    std::fs::write(&host, BRIDGE).unwrap();
    std::fs::set_permissions(&host, std::fs::Permissions::from_mode(0o700)).unwrap();
    let (home, scripts) = (dir.path().join(".kumi"), dir.path().join("scripts/AbletonMcpBridge"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&scripts).unwrap();
    // Live, as far as the bridge's configuration names it: a port that takes a connection and says nothing.
    let live = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let config = dir.path().join("bridge-config.json");
    let said = serde_json::json!({"version": 2, "server": {"command": host, "args": ["--config", config]},
        "bridge": {"host": "127.0.0.1", "port": live.local_addr().unwrap().port()}});
    std::fs::write(&config, said.to_string()).unwrap();
    std::fs::write(scripts.join("bridge-reference.json"), serde_json::json!({"config": config}).to_string()).unwrap();
    let mut panel = command_of(&kumi, &home, &["--panel"], false)
        .env("HOME", dir.path())
        .env("KUMI_REMOTE_SCRIPTS_DIR", dir.path().join("scripts"))
        .env("KUMI_DAW", "live")
        .env("KUMI_PROCESSES", "none")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The page is the last thing written before it serves.
    while !home.join("panel.html").exists() {
        assert!(panel.try_wait().unwrap().is_none(), "the panel ended before it served");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // It says where it serves once it does: ctrl+c after that is a producer's.
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(panel.stdout.as_mut().unwrap()), &mut line).unwrap();
    assert!(line.contains("served on 127.0.0.1"), "{line}");
    let page = home.join("panel.html");
    assert!(line.contains(&format!("The device in your DAW opens {} to show it;", page.display())), "{line}");
    // The bridge was started and is connected: Kumi asks how Live is only once it has answered with its tools.
    let asked = std::fs::read_to_string(bin.join("asked")).expect("the bridge was started");
    assert!(asked.contains(r#""name":"live_status""#), "{asked}");
    // A browser opens a connection ahead of needing it, and says nothing on it: that holds nothing up either.
    let address: serde_json::Value = serde_json::from_slice(&std::fs::read(home.join("ui.json")).unwrap()).unwrap();
    let port = address["port"].as_u64().unwrap() as u16;
    let _idle = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    // One asked after it and answered: the server has taken the idle one by then.
    let mut asked = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    std::io::Write::write_all(&mut asked, format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes()).unwrap();
    std::io::Read::read_to_end(&mut asked, &mut Vec::new()).unwrap();
    assert!(Command::new("kill").args(["-INT", &panel.id().to_string()]).status().unwrap().success());
    let ended = panel.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&ended.stderr), "");
    assert_eq!(ended.status.code(), Some(0));
    assert!(!home.join("ui.json").exists(), "its address went with it");
    let page = std::fs::read_to_string(home.join("panel.html")).unwrap();
    assert!(page.contains("Waiting for Kumi") && !page.contains("127.0.0.1"), "the device's page waits for the next Kumi: {page}");
}

/// `kumi --panel` in a home, ended with the test however that ends.
#[cfg(unix)]
struct Panel(std::process::Child);
#[cfg(unix)]
impl Drop for Panel {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[cfg(unix)]
impl Panel {
    /// Waits until it says it serves (true), or has ended without (false).
    fn serves(&mut self) -> bool {
        let said = std::io::BufReader::new(self.0.stdout.as_mut().unwrap());
        std::io::BufRead::lines(said).any(|line| line.unwrap().contains("served on 127.0.0.1"))
    }
    /// What it said as it was refused, once it has ended.
    fn refused(mut self) -> String {
        assert!(!self.serves(), "a second Kumi serves the same home");
        let mut said = String::new();
        std::io::Read::read_to_string(self.0.stderr.as_mut().unwrap(), &mut said).unwrap();
        assert_eq!(self.0.wait().unwrap().code(), Some(1), "{said}");
        said
    }
    fn signal(&self, name: &str) {
        assert!(Command::new("kill").args([name, &self.0.id().to_string()]).status().unwrap().success());
    }
    fn close(mut self) {
        self.signal("-INT");
        assert!(self.0.wait().unwrap().success());
    }
}
/// One started in `home` as a producer does, with nothing of this machine's in it.
#[cfg(unix)]
fn panel_in(home: &std::path::Path) -> Panel {
    let child = command(home, &["--panel"], false)
        .env("HOME", home.parent().unwrap())
        .env("KUMI_REMOTE_SCRIPTS_DIR", home.parent().unwrap().join("scripts"))
        .env("KUMI_PROCESSES", "none")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    Panel(child.unwrap())
}
/// The port ui.json and panel.html name, which is one run's.
#[cfg(unix)]
fn named(home: &std::path::Path) -> u64 {
    let said: serde_json::Value = serde_json::from_slice(&std::fs::read(home.join("ui.json")).unwrap()).unwrap();
    let port = said["port"].as_u64().unwrap();
    let page = std::fs::read_to_string(home.join("panel.html")).unwrap();
    assert!(page.contains(&format!("127.0.0.1:{port}/")), "the two files name one run");
    port
}

/// The page the devices open says how to start the very Kumi that made them: "kumi" alone may be another on the PATH. An
/// installed one is started by its launcher.
#[test]
fn the_devices_page_names_the_kumi_that_made_them() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join(".kumi");
    let me = env!("CARGO_BIN_EXE_kumi");
    let launcher = home.join("bin").join(if cfg!(windows) { "kumi.cmd" } else { "kumi" }).display().to_string();
    for (installed, program) in [(false, me), (true, launcher.as_str())] {
        let _ = std::fs::remove_file(home.join("panel.html"));
        assert!(run(&home, &["panel", "device"], installed).status.success());
        let page = std::fs::read_to_string(home.join("panel.html")).unwrap();
        let shown = page.split_once("<code>").and_then(|(_, rest)| rest.split_once("</code>")).map(|(shown, _)| shown);
        // As a shell takes it: a checkout in the home folder is shown with ~.
        let program = if cfg!(windows) { program.to_string() } else { kumi::install::typed(program) };
        assert_eq!(shown, Some(format!("{program} --panel").as_str()), "installed: {installed}");
    }
}

/// One Kumi serves the panel from a home, however close together two are started: the look at what is there and the
/// writing over it are one step.
#[cfg(unix)]
#[test]
fn of_two_panels_started_at_once_one_serves_and_the_other_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join(".kumi");
    for _ in 0..5 {
        let (mut first, mut second) = (panel_in(&home), panel_in(&home));
        let (serving, refused) = match (first.serves(), second.serves()) {
            (true, false) => (first, second),
            (false, true) => (second, first),
            both => panic!("one of them serves: {both:?}"),
        };
        let (port, said) = (named(&home), refused.refused());
        assert!(said.contains("Kumi's panel is already on"), "{said}");
        assert_ne!(port, 0);
        serving.close();
    }
}

/// The panel's lock file can be another account's, when Kumi was once run with sudo: Kumi says which file, and how to have
/// it back, wherever it needs it.
#[cfg(unix)]
#[test]
fn a_lock_file_kumi_cant_open_is_named_with_what_to_do() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join(".kumi");
    std::fs::create_dir(&home).unwrap();
    let lock = home.join("panel.lock");
    std::fs::write(&lock, "").unwrap();
    std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o400)).unwrap();
    let asked = |args: &[&str]| {
        let mut command = command(&home, args, false);
        let ended = command.env("HOME", dir.path()).env("KUMI_PROCESSES", "none").output().unwrap();
        assert_eq!(ended.status.code(), Some(1), "{args:?}");
        String::from_utf8(ended.stderr).unwrap()
    };
    for args in [&["--panel"][..], &["panel", "device"]] {
        let said = asked(args);
        assert!(said.contains(&format!("Kumi couldn't open {}", lock.display())), "{args:?}: {said}");
        assert!(said.contains("run with sudo") && said.contains("sudo chown -R $USER ~/.kumi"), "{args:?}: {said}");
    }
    // Anything else in the way is named as well, and isn't put down to sudo.
    std::fs::remove_file(&lock).unwrap();
    std::fs::create_dir(&lock).unwrap();
    let said = asked(&["--panel"]);
    assert!(said.contains(&format!("Kumi couldn't open {}", lock.display())) && !said.contains("sudo"), "{said}");
}

/// A Kumi too busy to answer still has the panel. One that was killed doesn't, and leaves nothing in the way.
#[cfg(unix)]
#[test]
fn a_frozen_kumi_keeps_the_panel_and_a_killed_one_doesnt() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join(".kumi");
    let mut frozen = panel_in(&home);
    assert!(frozen.serves());
    let port = named(&home);
    let page = std::fs::read(home.join("panel.html")).unwrap();
    frozen.signal("-STOP");
    let said = panel_in(&home).refused();
    assert!(said.contains("Kumi's panel is already on"), "{said}");
    assert_eq!(named(&home), port);
    // Nor do the devices, made meanwhile, touch what is a running Kumi's.
    assert!(run(&home, &["panel", "device"], false).status.success());
    assert_eq!(std::fs::read(home.join("panel.html")).unwrap(), page);

    drop(frozen);
    // The page it left sends the device to a port nobody is on, or anybody: made now, the devices get one that waits.
    assert!(run(&home, &["panel", "device"], false).status.success());
    let page = std::fs::read_to_string(home.join("panel.html")).unwrap();
    assert!(page.contains("Waiting for Kumi") && !page.contains("127.0.0.1"), "{page}");
    let mut next = panel_in(&home);
    assert!(next.serves(), "and a new one serves");
    named(&home);
    next.close();
}
