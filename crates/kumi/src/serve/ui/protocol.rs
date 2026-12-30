//! What the panel and `kumi serve --ui` say to each other, as JSON over one WebSocket.
//!
//! The names are a frozen contract; what fills them comes from events the session already sends
//! ([`kumi_agent::core::contracts::SessionEvent`]). [`ServerMessage::from_event`] is the whole mapping, and the one
//! place to read it.
use kumi_agent::core::contracts::{KernelEvent, LiveFocus, SessionEvent};
use kumi_agent::core::protocol::op;
use kumi_types::errors::FailureKind;
use serde::{Deserialize, Serialize};

/// What the panel asks for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ClientMessage {
    /// A message for the model, with the files the producer added.
    Prompt {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attachments: Vec<PanelAttachment>,
    },
    /// Stop the answer under way.
    Cancel {},
    /// Undo one of Kumi's changes, by the id an `action.done` carried.
    Undo { change: String },
    /// The action rows, newest first, at most `limit` of them.
    History {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<u32>,
    },
    /// The model now, and the ones that can be chosen. `refresh`: asked of the services again, not what this run knows.
    Models {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        refresh: bool,
    },
    /// The model to talk to from the next message, by an id `models` listed.
    Model { model: String },
    /// What the producer is looking at in the DAW.
    Focus {},
}

/// A file the producer added in the panel: its bytes, not a path. The panel is a page, so it has no path to give,
/// and a path from the wire would let whatever reaches this server name any file on the producer's disk. `Debug`
/// leaves the bytes out: they are the producer's own.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelAttachment {
    pub name: String,
    pub mime: String,
    pub data_base64: String,
}

impl std::fmt::Debug for PanelAttachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PanelAttachment").field("name", &self.name).field("mime", &self.mime).finish_non_exhaustive()
    }
}

/// What the producer is looking at, as the panel's header shows it: the kind of thing and its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusView {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl FocusView {
    /// The DAW's own focus as the header's two words. The session's `DawFocus` has a field for each kind of thing;
    /// the panel shows the innermost one it has.
    pub fn of(focus: &LiveFocus) -> Option<FocusView> {
        let named = |kind: &str, name: Option<String>| Some(FocusView { kind: kind.into(), name });
        if let Some(parameter) = &focus.parameter {
            return named("parameter", Some(parameter.name.clone()));
        }
        if let Some(device) = &focus.device {
            return named("device", Some(device.clone()));
        }
        if let Some(clip) = &focus.clip {
            return named("clip", Some(clip.clone()));
        }
        if let Some(scene) = &focus.scene {
            return named("scene", Some(scene.clone()));
        }
        if let Some(track) = &focus.track {
            return named("track", Some(track.name.clone()));
        }
        None
    }
}

/// One of the panel's action rows: what Kumi did, and the change to undo where there is one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryRow {
    pub id: String,
    pub summary: String,
    pub undoable: bool,
    pub at: String,
}

/// What a turn's tokens come to, as the panel shows them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UsageView {
    pub input: f64,
    pub output: f64,
}

/// The model the next message goes to, as the panel names it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelView {
    pub id: String,
    pub name: String,
    /// Its service's short name ("Claude"), or its server's.
    pub service: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// `KUMI_MODEL` chose it: another choice lasts until Kumi closes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
}

/// One service whose models can be chosen: signed in to, or a model server that runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceView {
    pub id: String,
    pub name: String,
    pub state: ServiceState,
    /// The command that signs in to it again, where it refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    pub models: Vec<ModelRow>,
}

/// What came of asking a service for its models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceState {
    /// It hasn't answered yet.
    Reading,
    Listed,
    /// It doesn't take this sign-in any more.
    Refused,
    /// It couldn't be asked, or its answer couldn't be read.
    Unread,
}

/// One model, in its service's own order and by the service's own name for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelRow {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Its service has a newer one of its kind.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub older: bool,
}

/// What the server says. Every name is the contract's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ServerMessage {
    /// The first message on a new socket: the model answering, what's in focus, and that Kumi is running.
    Ready {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        focus: Option<FocusView>,
        daemon: bool,
        /// The command that starts this Kumi again: what a panel shows once it is gone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<String>,
        /// The command that signs it in to a service.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        login: Option<String>,
        /// The model the next message goes to, named as the header shows it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        using: Option<ModelView>,
    },
    /// A piece of the answer as it's written. From `KernelEvent::Text`.
    #[serde(rename = "text.delta")]
    TextDelta { text: String },
    /// Kumi began something. From `KernelEvent::ToolStart`.
    #[serde(rename = "action.started")]
    ActionStarted { id: String, summary: String },
    /// Something Kumi did is finished. From `SessionEvent::Change` (undoable, `change` is its id) or
    /// `KernelEvent::ToolEnd` (nothing to undo, and no id is invented).
    #[serde(rename = "action.done")]
    ActionDone {
        id: String,
        summary: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        change: Option<String>,
        undoable: bool,
    },
    /// The answer ended. From `SessionEvent::TurnComplete`.
    #[serde(rename = "turn.done")]
    TurnDone {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<UsageView>,
    },
    /// The action rows, newest first: the answer to `history`.
    History { rows: Vec<HistoryRow> },
    /// The models: the answer to `models`, sent again as each service answers.
    Models {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        using: Option<ModelView>,
        #[serde(default)]
        services: Vec<ServiceView>,
        /// Every service has answered: with none here, there is none.
        #[serde(default)]
        done: bool,
    },
    /// The model the next message goes to: the answer to `model`, and what `SessionEvent::ModelChanged` says, whoever chose
    /// it. An answer under way ends with the one it began with.
    Model {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        using: Option<ModelView>,
        /// What to know of it (one that can only talk, say).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
    /// The model wasn't changed, or the models couldn't be read (`model` None), and why. Not an `error`, which is about a prompt.
    #[serde(rename = "model.failed")]
    ModelFailed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        kind: String,
        message: String,
        /// The one still in use.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        using: Option<ModelView>,
    },
    /// What the producer is looking at: the answer to `focus`, and what `SessionEvent::Focus` says as it changes.
    Focus {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        focus: Option<FocusView>,
    },
    /// Something went wrong, in the session's own words. From `SessionEvent::Error`, and from a request this server
    /// couldn't carry out.
    Error { kind: String, message: String },
}

/// The contract's three kinds, from the session's own.
pub fn error_kind(kind: Option<FailureKind>) -> String {
    match kind {
        Some(FailureKind::Auth) => "auth",
        Some(FailureKind::Network) => "network",
        _ => "internal",
    }
    .into()
}

impl ServerMessage {
    /// A session event as the panel hears it, or None for an event the panel has no use for.
    pub fn from_event(event: &SessionEvent) -> Option<ServerMessage> {
        Some(match event {
            SessionEvent::Kernel(KernelEvent::Text { text }) => ServerMessage::TextDelta { text: text.clone() },
            SessionEvent::Kernel(KernelEvent::ToolStart { id, name }) => {
                ServerMessage::ActionStarted { id: id.clone(), summary: name.clone() }
            }
            SessionEvent::Kernel(KernelEvent::ToolEnd { id, name, .. }) => {
                ServerMessage::ActionDone { id: id.clone(), summary: name.clone(), change: None, undoable: false }
            }
            SessionEvent::Change { change } => ServerMessage::ActionDone {
                id: change.id.clone(),
                summary: change.title.clone(),
                change: Some(change.id.clone()),
                undoable: true,
            },
            SessionEvent::TurnComplete { result, .. } => ServerMessage::TurnDone {
                usage: result.usage.as_ref().map(|usage| UsageView { input: usage.input_tokens, output: usage.output_tokens }),
            },
            SessionEvent::Error { message, kind, .. } => ServerMessage::Error { kind: error_kind(*kind), message: message.clone() },
            SessionEvent::Focus { focus } => ServerMessage::Focus { focus: focus.as_ref().and_then(FocusView::of) },
            _ => return None,
        })
    }
    /// What a request that couldn't be carried out is answered with.
    pub fn refused(why: impl Into<String>) -> ServerMessage {
        ServerMessage::Error { kind: "internal".into(), message: why.into() }
    }
}

impl ClientMessage {
    /// The session request this message is, for the ones that are one request and nothing else.
    pub fn as_op(&self) -> Option<kumi_agent::core::protocol::Op> {
        Some(match self {
            // A prompt's files are written down first, which the server does ([`Serving::answer`]), so the op it
            // becomes is made there rather than here.
            ClientMessage::Prompt { text, .. } => {
                op::Submit { input: text.clone(), pinned: None, attachments: vec![], references: vec![] }.into()
            }
            ClientMessage::Cancel {} => op::Cancel {}.into(),
            ClientMessage::Undo { change } => op::Undo { id: Some(change.clone()) }.into(),
            ClientMessage::History { .. } => op::TakeBackPlan {}.into(),
            ClientMessage::Model { model } => op::ChooseModel { model: model.clone() }.into(),
            // More than one request, which the server makes ([`Serving::show_models`]).
            ClientMessage::Models { .. } => return None,
            ClientMessage::Focus {} => return None,
        })
    }
}
