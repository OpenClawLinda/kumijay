//! `kumi --panel`: the producer's own session, served to the panel inside their DAW.
//!
//! The panel is a front end like the screen, so it needs what the screen has: the producer's model, their sign-in,
//! their settings and their kept conversations. `kumi serve` reads none of those on purpose (it is a runtime for
//! another agent's host), so the panel's server is started from here, where a session is built the way `kumi` itself
//! builds one. What it serves, and who may reach it, is [`crate::serve::ui`]'s.
use crate::{
    cli::CliIo,
    config::{load_inference_config, load_settings_file, read_settings},
    serve::ui::{self, UiOptions},
    session::{add_credentials, build_session, secrets, Recipe},
};
use kumi_agent::core::contracts::SessionEvent;
use kumi_agent::core::protocol::{op, SessionHandle};
use kumi_ai::auth::store::{open_credential_store, unprotected_notice, unsupported_notice};
use kumi_common::abort::Signal;
use kumi_daw::io::Answers;
use kumi_types::errors::RuntimeError;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
};

/// Where the panel's own files are: the ones built into this checkout, else the ones beside an installed Kumi. None
/// when neither is there, and then the server serves its own page saying so.
pub fn panel_files(env: &kumi_types::system::Env) -> Option<PathBuf> {
    let beside_kumi = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|folder| folder.join("panel")));
    let in_checkout = env.get("KUMI_PANEL_DIR").map(PathBuf::from);
    [in_checkout, beside_kumi].into_iter().flatten().find(|folder| folder.join("index.html").is_file())
}

/// Where `kumi panel device` builds the devices: Kumi's own folder, so the producer finds them again without asking Live,
/// and every Kumi of theirs builds them from the page of their own home.
pub fn device_folder(env: &kumi_types::system::Env) -> PathBuf {
    PathBuf::from(crate::config::kumi_dir(env)).join("devices")
}

/// `kumi panel device [--install]`: the Max for Live devices that show the panel inside Live, built for this machine —
/// they read the page this Kumi writes at a fixed path — and, with `--install`, put where Live's Browser lists the
/// producer's own devices. Both are made before either is written, so one that can't be made leaves everything as it was.
pub async fn device(io: &CliIo, install: bool) -> Result<i32, RuntimeError> {
    use crate::daw::panel_device::{devices, install_folder, library_folder};
    let env = &io.env;
    let page = PathBuf::from(crate::config::kumi_dir(env)).join(ui::DEVICE_PAGE);
    let devices =
        devices(&page).map_err(|broken| RuntimeError::plain(format!("Kumi couldn't build the panel's devices:\n{}", broken.join("\n"))))?;
    // They can be opened before Kumi ever serves the panel.
    ui::leave_waiting_page(Path::new(&crate::config::kumi_dir(env))).await?;
    let built = device_folder(env);
    let mut said = format!("Kumi's devices for Live are in {}:\n", built.display());
    let made = put_devices(&devices, &built, "its own folder")
        .map_err(|unable| RuntimeError::plain(if install { format!("{unable} Nothing was put in your User Library.") } else { unable }))?;
    for (device, fresh) in devices.iter().zip(made) {
        said += &format!("  {}: {}{}.\n", device.name, device.does, if fresh { "" } else { " (already the one Kumi makes)" });
    }
    said += "Kumi Panel is now the window; the panel on the device itself, which had that name, is now Kumi Panel Strip.\n";
    said += "Only one panel can be connected at a time, so use one of them.\n";
    io.out.write(&said);
    if !install {
        io.out.write(&format!(
            "Run this with --install to put them in your User Library's {} folder, where Live's Browser lists them.\n",
            library_folder()
        ));
        return Ok(0);
    }
    let Some(library) = install_folder(env) else {
        io.out.write(&format!(
            "Kumi couldn't find Live's User Library on this computer, so it left them where they are. Copy them into your User Library's {} folder (Live's Settings → Library shows where the library is), or open Live once so it makes one and run this again with --install.\n",
            library_folder()
        ));
        return Ok(0);
    };
    let (mut put, mut had) = (Vec::new(), Vec::new());
    for (device, fresh) in devices.iter().zip(put_devices(&devices, &library, "your User Library").map_err(RuntimeError::plain)?) {
        if fresh { &mut put } else { &mut had }.push(device.name);
    }
    let (put, had) = (put.join(" and "), had.join(" and "));
    io.out.write(&match (put.as_str(), had.as_str()) {
        (put, "") => format!("Kumi put {put} in your User Library: {}.\n", library.display()),
        ("", had) => format!("Kumi already had {had} in your User Library: {}.\n", library.display()),
        (put, had) => format!("Kumi put {put} in your User Library: {}. It already had {had} there.\n", library.display()),
    });
    io.out.write(&format!(
        "In Live's Browser they're under User Library → {}, and they show what `kumi --panel` (or /panel in Kumi) serves.\n",
        library_folder().replace('/', " → ")
    ));
    Ok(0)
}

/// Writes the devices in `folder`, which the producer knows as `place`, and says of each whether it differed from what was
/// there. One that can't be written doesn't keep the other from being, and then what is said is what became of each: in
/// sentences, since an error is shown on one line.
fn put_devices(devices: &[crate::daw::panel_device::Device], folder: &Path, place: &str) -> Result<Vec<bool>, String> {
    let mut fresh = Vec::new();
    let mut said = format!("Kumi couldn't put both devices in {place} ({}).", folder.display());
    for device in devices {
        let path = folder.join(format!("{}.amxd", device.name));
        let became = match write_device(&path, &device.bytes) {
            Ok(differed) => {
                fresh.push(differed);
                if differed { "put there" } else { "already there" }.to_string()
            }
            Err(error) => format!("not put there: {error}{}", if path.is_file() { ", and the older one is still there" } else { "" }),
        };
        said += &format!(" {}: {became}.", device.name);
    }
    if fresh.len() == devices.len() {
        Ok(fresh)
    } else {
        Err(said)
    }
}

/// Writes `bytes` at `path`, whole or not at all, and says whether it differed from what was there: a device that is
/// already this one keeps its file as it is, and one that can't be written leaves nothing of itself.
fn write_device(path: &Path, bytes: &[u8]) -> std::io::Result<bool> {
    if std::fs::read(path).is_ok_and(|current| current == bytes) {
        return Ok(false);
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let staged = PathBuf::from(format!("{}.{}.tmp", path.display(), std::process::id()));
    let written = std::fs::write(&staged, bytes).and_then(|()| std::fs::rename(&staged, path));
    if written.is_err() {
        // Whatever of it reached the disk: a full one stops the write partway.
        let _ = std::fs::remove_file(&staged);
    }
    written.map(|()| true)
}

/// How long the session has to close, as the screen and `kumi -p` give it: quitting never waits on the network.
const CLOSING: std::time::Duration = std::time::Duration::from_secs(6);

/// Builds the producer's session, serves the panel from it, and waits until Kumi is stopped.
pub async fn run(io: &CliIo) -> Result<i32, RuntimeError> {
    let env = io.env.clone();
    // The DAW the producer works with, as a session picks it: the panel lives in it.
    let (provider, _) = crate::daw::chosen(crate::config::take_daw(&io.args, &env).ok().and_then(|(_, asked)| asked), &env);
    crate::daw::work_with(provider.id());
    let bridge = provider.bridge_config(&env);
    let inference = load_inference_config(&env)?;
    let settings_file = load_settings_file(&env)?;
    let settings = read_settings(&settings_file);
    let mut secrets = secrets(&env);
    add_credentials(&inference, &mut secrets).await;
    let unsupported = unsupported_notice(&open_credential_store(&inference.auth_file)).await;
    let recipe = Recipe {
        daw: provider.id(),
        env: env.clone(),
        inference,
        settings_file,
        settings,
        keeps: bridge.is_some(),
        taken_up: None,
        secrets,
        learn: bridge.is_some(),
        full_screen: false,
        progress_updates: false,
        absent_words: None,
        bridge: Arc::new(Mutex::new(bridge)),
    };
    // The session says its events here; they reach the panel once its server is up, which is before the session has
    // anything to say (nothing is asked of it until a panel sends a prompt).
    let sink: Rc<RefCell<Option<Rc<dyn Fn(SessionEvent)>>>> = Rc::default();
    let emit: Rc<dyn Fn(SessionEvent)> = {
        let sink = sink.clone();
        Rc::new(move |event| {
            let said = sink.borrow().clone();
            if let Some(said) = said {
                said(event);
            }
        })
    };
    let (built, notice) = build_session(recipe, Answers::default(), emit).await?;
    for message in [notice, unprotected_notice(), unsupported].into_iter().flatten() {
        io.out.write(&format!("{message}\n"));
    }
    let (cancel, _guard) = crate::cli::native::interrupt_signal(io);
    let signal = kumi_common::abort::any([cancel]);
    // A session takes nothing it is asked until its `Start` is answered: the screen posts one before its first
    // prompt, and the panel drives the same session, so it is started here, before the server that prompts it.
    if let Err(error) = built.session.op(op::Start {}).await {
        let message = format!("Kumi couldn't start: {}", error.message());
        let _ = built.session.send(op::Close {}.into()).await;
        if let Some(ending) = built.ending {
            ending.await;
        }
        return Err(RuntimeError::plain(message));
    }
    let started = ui::start(UiOptions {
        session: built.session.clone(),
        home: PathBuf::from(crate::config::kumi_dir(&env)),
        panel: panel_files(&env),
        heartbeat_ms: None,
        signal: signal.clone(),
    })
    .await;
    // A session built and then left is a session still running: one that can't serve is closed here, so the refusal is
    // the last thing said rather than the first of several.
    let served = match started {
        Ok(served) => served,
        Err(error) => {
            let _ = built.session.send(kumi_agent::core::protocol::op::Close {}.into()).await;
            if let Some(ending) = built.ending {
                ending.await;
            }
            return Err(error);
        }
    };
    {
        let served = served.clone();
        *sink.borrow_mut() = Some(Rc::new(move |event| served.say(&event)));
    }
    // The address carries the token, so it goes in the files in Kumi's folder and nowhere else: this says only which of
    // them the device opens.
    io.out.write(&format!(
        "Kumi's panel is served on 127.0.0.1:{}. The device in your DAW opens {} to show it; close Kumi to stop serving.\n",
        served.port,
        served.page.display()
    ));
    signal.cancelled().await;
    served.stop();
    // What the session says goes nowhere now. Left pointing at the server, which holds the session, it would hold the
    // session for ever, and its bridge's connection with it.
    sink.take();
    // Closed before what it ends with, as every front end does: a session only left goes on watching the DAW and holding
    // its bridge, and the shutdown's watchdog ends Kumi instead.
    let failed = match tokio::time::timeout(CLOSING, built.session.op(op::Close {})).await {
        Ok(Ok(())) => None,
        Ok(Err(error)) => Some(error.message()),
        Err(_) => Some("Kumi couldn't finish closing. Check that your conversation was saved.".into()),
    };
    if let Some(ending) = built.ending {
        ending.await;
    }
    match failed {
        Some(why) => Err(RuntimeError::plain(why)),
        None => Ok(0),
    }
}

/// `/panel` in the screen: this very session served to the panel in the producer's DAW, started and stopped while Kumi
/// runs. One server at a time; starting again while it serves says where to look instead of taking another port.
pub fn serving(session: Rc<dyn SessionHandle>, env: kumi_types::system::Env) -> crate::tui::app::PanelControl {
    // The screen keeps the session's one listener, so what the session says reaches the panel through `heard` below
    // rather than by this server taking the listener away from the screen.
    let served: Rc<RefCell<Option<Rc<ui::Ui>>>> = Rc::default();
    let start = {
        let (served, session, env) = (served.clone(), session, env);
        Rc::new(move || {
            let (served, session, env) = (served.clone(), session.clone(), env.clone());
            Box::pin(async move {
                let signal = Signal::new();
                let ui = ui::start(UiOptions {
                    session: session.clone(),
                    home: PathBuf::from(crate::config::kumi_dir(&env)),
                    panel: panel_files(&env),
                    heartbeat_ms: None,
                    signal,
                })
                .await?;
                let line = where_to_look(&ui);
                *served.borrow_mut() = Some(ui);
                Ok(line)
            }) as futures::future::LocalBoxFuture<'static, Result<String, RuntimeError>>
        }) as Rc<dyn Fn() -> futures::future::LocalBoxFuture<'static, Result<String, RuntimeError>>>
    };
    let stop = {
        let served = served.clone();
        Rc::new(move || {
            let ui = served.borrow_mut().take();
            match ui {
                Some(ui) => {
                    ui.stop();
                    true
                }
                None => false,
            }
        }) as Rc<dyn Fn() -> bool>
    };
    let serving = {
        let served = served.clone();
        Rc::new(move || served.borrow().as_ref().map(|ui| where_to_look(ui))) as Rc<dyn Fn() -> Option<String>>
    };
    let heard = {
        let served = served.clone();
        Rc::new(move |event: &SessionEvent| {
            let ui = served.borrow().clone();
            if let Some(ui) = ui {
                ui.say(event);
            }
        }) as Rc<dyn Fn(&SessionEvent)>
    };
    crate::tui::app::PanelControl { start, stop, serving, heard }
}

/// What the producer is told: the port and the page the device opens, never the address (it carries the token).
fn where_to_look(ui: &ui::Ui) -> String {
    format!("Kumi is on 127.0.0.1:{}; the panel's device opens {}. /panel stop ends it.", ui.port, ui.page.display())
}
