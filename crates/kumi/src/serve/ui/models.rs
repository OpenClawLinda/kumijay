//! The panel's models: what the producer may choose from, and the one they chose.
//!
//! Lists come from the services themselves and may take as long as those do, so nothing here is waited for by the socket
//! that asked ([`tell_now`]): each answer is queued for the panel as it comes, and Stop is heard meanwhile.
use super::protocol::{self, ModelRow, ModelView, ServerMessage, ServiceState, ServiceView};
use super::Serving;
use futures::FutureExt;
use kumi_agent::core::protocol::{op, tell_now};
use kumi_ai::providers::models::older_models;
use kumi_types::errors::FailureKind;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

/// What the server keeps of the panel's models.
#[derive(Default)]
pub(super) struct Models {
    /// Which ask for the lists is the newest: an older one still reading says no more.
    asks: Cell<u64>,
    /// Every model a panel was shown. It chooses among these, and nothing else reaches the session.
    shown: RefCell<HashSet<String>>,
    /// Choices are made one at a time, in the order they were asked, so the last one asked is the one in use.
    choosing: tokio::sync::Mutex<()>,
}

/// Where the panel's own way to another model is, in the words of what Kumi's screen has commands for.
const LIST: &str = "the list at the top right";

/// `said` for whoever reads it in the panel, which has no /model and no /login: Kumi's words name them for its screen.
pub(super) fn panel_words(said: &str, login: &str) -> String {
    let in_list = format!("in {LIST}");
    let kumi = format!("Sign in with /login in Kumi, or: {} login", *kumi_types::command::KUMI);
    // The command stands for itself until the end: a path may have anything in it, a folder called "model" too.
    const COMMAND: &str = "\0";
    [
        (kumi.as_str(), format!("Sign in from a terminal: {COMMAND}")),
        ("Choose a fallback model (/model), another model, or", format!("Choose another model {in_list}, or")),
        ("/model chooses one that can", format!("Choose one that can {in_list}")),
        ("/model chooses it", format!("choose it {in_list}")),
        ("with /model", in_list.clone()),
        (": type /model", format!(" {in_list}")),
        ("/model", LIST.into()),
        ("with /login", format!("with this in a terminal: {COMMAND}")),
        ("/login", COMMAND.into()),
    ]
    .iter()
    .fold(said.to_string(), |said, (from, to)| instead(&said, from, to))
    .replace(COMMAND, login)
}

/// `said` with `to` wherever it says `from` by itself, not as a piece of a path or of a longer word.
fn instead(said: &str, from: &str, to: &str) -> String {
    let part = |c: char| c.is_alphanumeric() || "/_-".contains(c);
    let (mut out, mut rest) = (String::new(), said);
    while let Some(at) = rest.find(from) {
        let (before, after) = (&rest[..at], &rest[at + from.len()..]);
        let mut next = after.chars();
        let goes_on = match next.next() {
            Some('.') => next.next().is_some_and(part),
            Some(c) => part(c),
            None => false,
        };
        let came = before.chars().next_back().or(out.chars().next_back());
        let alone = !goes_on && !(from.starts_with(part) && came.is_some_and(|c| part(c) || "~.".contains(c)));
        out.push_str(before);
        out.push_str(if alone { to } else { from });
        rest = after;
    }
    out + rest
}

/// A list being put together, as each service answers.
struct Listing {
    serving: Rc<Serving>,
    panel: u64,
    ask: u64,
    refresh: bool,
    services: RefCell<Vec<ServiceView>>,
}

impl Listing {
    /// The list as far as it's read.
    fn show(&self, done: bool) {
        if self.serving.models.asks.get() != self.ask {
            return;
        }
        let services = self.services.borrow().clone();
        self.serving.queue_for(self.panel, ServerMessage::Models { using: self.serving.model_in_use(), services, done });
    }
    /// Reads one service's models and shows them.
    async fn read(&self, id: &str) {
        let answer = self.serving.session.op(op::Models { provider: id.into(), refresh: self.refresh }).await;
        let (state, models) = match answer {
            Ok(models) => {
                let older: HashSet<String> = older_models(&models).into_iter().map(|model| model.id.clone()).collect();
                let rows = models.iter().map(|model| ModelRow {
                    id: model.id.clone(),
                    name: model.name.clone(),
                    detail: Some(crate::models::detail(model)).filter(|detail| !detail.is_empty()),
                    older: older.contains(&model.id),
                });
                (ServiceState::Listed, rows.collect())
            }
            Err(error) if error.kumi().is_some_and(|error| error.kind == FailureKind::Auth) => (ServiceState::Refused, vec![]),
            Err(_) => (ServiceState::Unread, vec![]),
        };
        self.serving.models.shown.borrow_mut().extend(models.iter().map(|model: &ModelRow| model.id.clone()));
        if let Some(service) = self.services.borrow_mut().iter_mut().find(|service| service.id == id) {
            (service.state, service.models) = (state, models);
            // A model server's key isn't one Kumi signs in with.
            let cloud = self.serving.session.cloud_provider(id).is_some();
            service.login = (state == ServiceState::Refused && cloud).then(|| format!("{} {id}", self.serving.login));
        }
        self.show(false);
    }
}

impl Serving {
    /// The model the next message goes to, named as the panel shows it.
    pub(super) fn model_in_use(&self) -> Option<ModelView> {
        let now = self.session.models()?.current;
        let id = now.model?;
        let service = now.provider.unwrap_or_default();
        Some(ModelView {
            name: now.name.unwrap_or_else(|| id.split_once('/').map_or(id.as_str(), |(_, name)| name).into()),
            service: match self.session.cloud_provider(&service) {
                Some(provider) => provider.row().short_name.into(),
                None => self.session.provider_name(&service),
            },
            effort: now.effort.map(|effort| effort.as_str().into()),
            pinned: now.pinned,
            id,
        })
    }
    /// Queues `message` for `panel`, unless it has gone.
    fn queue_for(&self, panel: u64, message: ServerMessage) {
        if self.panel.get() && self.panels.get() == panel {
            self.queue([Some(message), None]);
        }
    }
    /// Shows the panel the models of every service signed in to, and of the model servers that run: at once with what's
    /// still being read, then again as each answers, and a last time with `done`.
    pub(super) fn show_models(self: &Rc<Self>, refresh: bool) {
        let ask = self.models.asks.get() + 1;
        self.models.asks.set(ask);
        let (serving, panel) = (self.clone(), self.panels.get());
        tell_now(
            async move {
                let providers = match serving.session.op(op::Providers {}).await {
                    Ok(providers) => providers,
                    Err(error) => {
                        let kind = protocol::error_kind(error.kumi().map(|e| e.kind));
                        let using = serving.model_in_use();
                        return serving.queue_for(panel, ServerMessage::ModelFailed { model: None, kind, message: error.message(), using });
                    }
                };
                let signed_in: Vec<_> = providers.iter().filter(|provider| provider.signed_in).map(|provider| provider.id).collect();
                let reading =
                    |id: String, name: String| ServiceView { id, name, state: ServiceState::Reading, login: None, models: vec![] };
                let listing = Listing {
                    panel,
                    ask,
                    refresh,
                    services: RefCell::new(signed_in.iter().map(|id| reading(id.to_string(), id.row().short_name.into())).collect()),
                    serving: serving.clone(),
                };
                listing.show(false);
                let cloud = futures::future::join_all(signed_in.iter().map(|id| listing.read(id.as_str())));
                let local = async {
                    let servers = serving.session.op(op::LocalModels {}).await.unwrap_or_default();
                    let running: Vec<_> = servers.into_iter().filter(|server| server.running).collect();
                    listing.services.borrow_mut().extend(running.iter().map(|server| reading(server.id.clone(), server.name.clone())));
                    futures::future::join_all(running.iter().map(|server| listing.read(&server.id))).await;
                };
                futures::future::join(cloud, local).await;
                listing.show(true);
            }
            .boxed_local(),
        );
    }
    /// The model the producer chose in the panel, from the next message. The panel hears which is in use now either way:
    /// the new one, or the one before with why.
    pub(super) fn choose_model(self: &Rc<Self>, model: String) {
        let (serving, panel) = (self.clone(), self.panels.get());
        tell_now(
            async move {
                let failed = |kind: String, message: String| {
                    let using = serving.model_in_use();
                    serving.queue_for(panel, ServerMessage::ModelFailed { model: Some(model.clone()), kind, message, using });
                };
                if !serving.models.shown.borrow().contains(&model) {
                    return failed(protocol::error_kind(None), "That model isn't in Kumi's list any more.".into());
                }
                let _turn = serving.models.choosing.lock().await;
                match serving.session.op(op::ChooseModel { model: model.clone() }).await {
                    Ok(note) => serving.queue_for(panel, ServerMessage::Model { using: serving.model_in_use(), note }),
                    Err(error) => failed(protocol::error_kind(error.kumi().map(|e| e.kind)), error.message()),
                }
            }
            .boxed_local(),
        );
    }
}
