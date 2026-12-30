// state.ts — the panel's head, with no DOM in it. Messages and gestures go in; the next state and the
// frames that should go out come back. `node --test` drives this file directly (test/panel.test.mjs).
import { merged, rowsOf, saidOfChange, saidOfFailure, settled, stepped } from "./models.ts";
import type { Models, Step as MenuStep } from "./models.ts";
import type { Back } from "./return.ts";
import type {
  Attachment,
  ClientMessage,
  CloseReason,
  Focus,
  HistoryRow,
  ServerMessage,
  Transport,
} from "./transport.ts";

/** The command that starts the server, until a Kumi has said how this very one is started. */
export const START_COMMAND = "kumi --panel";

export type ServerStatus = "connecting" | "running" | "not-running" | "unauthorized" | "busy" | "lost";

/** The command that signs Kumi in, until a Kumi has said its own. */
export const LOGIN_COMMAND = "kumi login";

export interface ThreadRow {
  id: string;
  /** Who says it; a "note" is the panel's own word on what happened there. */
  role: "you" | "kumi" | "note";
  text: string;
}

export interface ActionRow {
  /** The action's id from `action.started` / `action.done`, or the change id on a history row. */
  id: string;
  summary: string;
  status: "running" | "done" | "cancelled";
  undoable: boolean;
  /** The id `undo` takes. Null when the action cannot be undone: never invented. */
  change: string | null;
  undoing: boolean;
  at: string | null;
}

export interface PanelError {
  kind: string;
  message: string;
}

/** What the producer asked, while its answer isn't over. */
export interface Asked {
  /** Its row in the thread. */
  row: string;
  text: string;
  attachments: Attachment[];
  /** Whether anything came back for it. Until then nobody knows that Kumi got it. */
  heard: boolean;
}

export interface PanelState extends Models {
  server: ServerStatus;
  focus: Focus | null;
  /** What was last said of another model. It is the thread's once something is asked after it. */
  switched: string;
  /** The command that signs this Kumi in, and whether the producer says they did: not looked yet, looking, or not found. */
  login: string;
  signIn: "no" | "looking" | "not-found";
  thread: ThreadRow[];
  actions: ActionRow[];
  /** Assistant text that has arrived but whose turn has not finished. */
  streaming: string | null;
  inflight: boolean;
  cancelled: boolean;
  error: PanelError | null;
  /** What there is to say of the way back to the device's page, once the server is gone. */
  back: Back | null;
  /** The command that starts Kumi again, as the Kumi that was there last said it. */
  start: string;
  /** Attach was pressed where it can't be used: why is shown until something is asked. */
  attachOff: boolean;
  /** The prompts whose answers aren't over, the oldest first: the one Kumi is answering. */
  asked: Asked[];
  /** What was asked when the link closed and Kumi may never have got: the producer's again, for the text box. */
  unsent: Pick<Asked, "text" | "attachments"> | null;
}

/** Everything the producer can do, plus what the link reports. */
export type Action =
  | { kind: "open" }
  | { kind: "close"; reason: CloseReason }
  | { kind: "back"; back: Back }
  | { kind: "message"; message: ServerMessage }
  | { kind: "submit"; text: string; attachments: Attachment[] }
  | { kind: "attach-off" }
  | { kind: "cancel" }
  | { kind: "undo"; change: string }
  | { kind: "history"; limit?: number }
  | { kind: "signed-in" }
  | { kind: "menu-open" }
  | { kind: "menu-close" }
  | { kind: "menu-more" }
  | { kind: "menu-find"; find: string }
  | { kind: "menu-step"; step: MenuStep }
  | { kind: "choose"; model: string };

export interface Step {
  state: PanelState;
  outbox: ClientMessage[];
}

export function initialState(): PanelState {
  return {
    server: "connecting",
    focus: null,
    using: null,
    services: [],
    listed: false,
    menu: null,
    choosing: null,
    switched: "",
    login: LOGIN_COMMAND,
    signIn: "no",
    thread: [],
    actions: [],
    streaming: null,
    inflight: false,
    cancelled: false,
    error: null,
    back: null,
    start: START_COMMAND,
    attachOff: false,
    asked: [],
    unsent: null,
  };
}

/** Whether Kumi has no service to ask, and so wants the producer to sign in. */
export function wantsSignIn(state: PanelState): boolean {
  return state.server === "running" && state.listed && state.services.length === 0;
}

/** Whether the thread has nothing to show and so wants its empty state. */
export function isEmptyThread(state: PanelState): boolean {
  return (
    state.thread.length === 0 &&
    state.streaming === null &&
    state.error === null &&
    !state.attachOff &&
    state.switched === "" &&
    !wantsSignIn(state) &&
    !state.cancelled &&
    state.server !== "not-running" &&
    state.server !== "busy" &&
    state.server !== "unauthorized"
  );
}

/** The thread with the in-flight assistant text folded in, as a finished turn would. */
function foldStreaming(state: PanelState): PanelState {
  if (state.streaming === null || state.streaming.trim() === "") {
    return { ...state, streaming: null };
  }
  return {
    ...state,
    streaming: null,
    thread: [...state.thread, { id: `t${state.thread.length + 1}`, role: "kumi", text: state.streaming }],
  };
}

/** Replace the row with this id, or append it. One action is one row for its whole life. */
function upsertAction(state: PanelState, row: ActionRow): ActionRow[] {
  const index = state.actions.findIndex((existing) => existing.id === row.id);
  if (index === -1) return [...state.actions, row];
  const next = [...state.actions];
  next[index] = row;
  return next;
}

function historyActions(rows: HistoryRow[]): ActionRow[] {
  return rows.map((row) => ({
    id: row.id,
    summary: row.summary,
    status: "done" as const,
    undoable: row.undoable === true,
    change: row.undoable === true ? row.id : null,
    undoing: false,
    at: row.at,
  }));
}

/** The prompts under way once a frame has come: which of them it was about. */
function hear(asked: Asked[], message: ServerMessage): Asked[] {
  const [first, ...rest] = asked;
  if (first === undefined) return asked;
  switch (message.type) {
    case "text.delta":
    case "action.started":
    case "action.done":
      return first.heard ? asked : [{ ...first, heard: true }, ...rest];
    case "turn.done":
      // Said once, when every prompt has its answer.
      return [];
    case "error":
      // One refused while another is answered is the last asked, and no turn.done follows for it.
      return rest.length > 0 ? asked.slice(0, -1) : [{ ...first, heard: true }];
    default:
      return asked;
  }
}

/** The state once the link has closed: what nothing came back for is the producer's again, not something asked. */
function takeBack(state: PanelState): PanelState {
  const lost = state.asked.filter((each) => !each.heard);
  if (lost.length === 0) return { ...state, asked: [] };
  return {
    ...state,
    asked: [],
    thread: state.thread.filter((row) => !lost.some((each) => each.row === row.id)),
    unsent: {
      text: lost.map((each) => each.text).filter((text) => text !== "").join("\n\n"),
      attachments: lost.flatMap((each) => each.attachments),
    },
  };
}

function onMessage(state: PanelState, message: ServerMessage): Step {
  switch (message.type) {
    case "ready":
      return {
        state: {
          ...state,
          server: "running",
          using: message.using ?? null,
          focus: message.focus ?? state.focus,
          start: message.start ?? state.start,
          login: message.login ?? state.login,
          error: null,
          cancelled: false,
        },
        outbox: [],
      };

    case "text.delta":
      return {
        state: {
          ...state,
          streaming: (state.streaming ?? "") + message.text,
          inflight: true,
        },
        outbox: [],
      };

    case "action.started":
      return {
        state: {
          ...state,
          inflight: true,
          actions: upsertAction(state, {
            id: message.id,
            summary: message.summary,
            status: "running",
            undoable: false,
            change: null,
            undoing: false,
            at: null,
          }),
        },
        outbox: [],
      };

    case "action.done": {
      // The change id is kept only when the action says it can be undone; an action that cannot
      // never invents one.
      const undoable = message.undoable === true;
      const change = undoable && typeof message.change === "string" ? message.change : null;
      return {
        state: {
          ...state,
          actions: upsertAction(state, {
            id: message.id,
            summary: message.summary,
            status: "done",
            undoable,
            change,
            undoing: false,
            at: null,
          }),
        },
        outbox: [],
      };
    }

    case "turn.done":
      return { state: { ...foldStreaming(state), inflight: false }, outbox: [] };

    case "history":
      return {
        state: { ...state, actions: historyActions(Array.isArray(message.rows) ? message.rows : []) },
        outbox: [],
      };

    case "models": {
      const services = merged(state.services, message.services);
      const signIn = message.done && state.signIn === "looking" ? (services.length === 0 ? "not-found" : "no") : state.signIn;
      const now = { ...state, using: message.using ?? null, services, listed: message.done || state.listed, signIn } as const;
      return { state: settled(now), outbox: [] };
    }

    case "model": {
      const using = message.using ?? null;
      const chosen = state.choosing !== null;
      const now = { ...state, using, choosing: null, menu: chosen ? null : state.menu };
      if (using === null) return { state: settled(now), outbox: [] };
      if (using.id !== state.using?.id) {
        const about = { answering: state.inflight, talked: state.thread.length > 0, chosen, note: message.note };
        now.switched = saidOfChange(state.using, using, about);
      } else if (message.note !== undefined && now.switched !== "" && !now.switched.endsWith(message.note)) {
        // The session says it changed, and then its answer to the choice comes with what to know of it.
        now.switched = `${now.switched} ${message.note}`;
      }
      return { state: settled(now), outbox: [] };
    }

    case "model.failed": {
      const using = message.using ?? null;
      const wrong = saidOfFailure(state, message.model, message.message, using);
      const now = { ...state, using, choosing: null, signIn: "no" } as const;
      if (state.menu !== null) return { state: settled({ ...now, menu: { ...state.menu, wrong } }), outbox: [] };
      return { state: { ...now, error: { kind: "model", message: wrong } }, outbox: [] };
    }

    case "focus":
      return { state: { ...state, focus: message.focus }, outbox: [] };

    case "error":
      // What went wrong, and only that: the server follows it with turn.done where it ended the answer. A prompt
      // refused while another is answered ends nothing, and the producer must still be able to stop that one.
      // An undo it refused can be pressed again.
      return {
        state: {
          ...state,
          error: { kind: message.kind, message: message.message },
          actions: state.actions.map((row) => (row.undoing ? { ...row, undoing: false } : row)),
        },
        outbox: [],
      };

    default:
      return { state, outbox: [] };
  }
}

function onClose(state: PanelState, reason: CloseReason): Step {
  switch (reason) {
    case "not-running":
    case "busy":
      return {
        state: { ...foldStreaming(state), server: reason, inflight: false, error: null },
        outbox: [],
      };
    case "unauthorized":
      return {
        state: {
          ...foldStreaming(state),
          server: "unauthorized",
          inflight: false,
          error: {
            kind: "auth",
            message: "The panel's token is stale. Reopen it from the url in ui.json.",
          },
        },
        outbox: [],
      };
    case "lost":
      return {
        state: {
          ...foldStreaming(state),
          server: "lost",
          inflight: false,
          error: { kind: "network", message: "The connection to Kumi dropped. Trying again…" },
        },
        outbox: [],
      };
    case "closed":
      return { state: { ...foldStreaming(state), server: "lost", inflight: false }, outbox: [] };
    default:
      return { state, outbox: [] };
  }
}

/** The reducer. Pure: the same state and action always give the same step. */
export function reduce(state: PanelState, action: Action): Step {
  switch (action.kind) {
    case "open":
      return {
        state: { ...state, server: "running", error: null, back: null },
        outbox: [
          { type: "history", limit: 20 },
          { type: "models" },
        ],
      };

    case "close":
      return onClose({ ...takeBack(state), menu: null, choosing: null, signIn: "no" }, action.reason);

    case "back":
      return { state: { ...state, back: action.back }, outbox: [] };

    case "message":
      return onMessage({ ...state, asked: hear(state.asked, action.message) }, action.message);

    case "submit": {
      const text = action.text.trim();
      const attachments = action.attachments;
      if (text === "" && attachments.length === 0) return { state, outbox: [] };
      // With no link to carry it no answer would ever come, and Stop would show for ever.
      if (state.server !== "running") return { state, outbox: [] };
      // Kumi's screen has a command for the list, which its words and its guide name.
      if (text === "/model" && attachments.length === 0) return reduce(state, { kind: "menu-open" });
      // What Kumi has said so far of an answer still under way stays, above what is asked now.
      const folded = foldStreaming(state).thread;
      const thread =
        state.switched === "" ? folded : [...folded, { id: `t${folded.length + 1}`, role: "note" as const, text: state.switched }];
      const row = `t${thread.length + 1}`;
      const prompt: ClientMessage =
        attachments.length === 0
          ? { type: "prompt", text }
          : { type: "prompt", text, attachments };
      return {
        state: {
          ...state,
          thread: [...thread, { id: row, role: "you", text }],
          asked: [...state.asked, { row, text, attachments, heard: false }],
          unsent: null,
          attachOff: false,
          switched: "",
          streaming: null,
          inflight: true,
          cancelled: false,
          error: null,
        },
        outbox: [prompt],
      };
    }

    case "attach-off":
      return { state: { ...state, attachOff: true }, outbox: [] };

    case "cancel": {
      if (!state.inflight) return { state, outbox: [{ type: "cancel" }] };
      const folded = foldStreaming(state);
      return {
        state: {
          ...folded,
          inflight: false,
          cancelled: true,
          // Stopped: none of it is wanted any more.
          asked: [],
          actions: folded.actions.map((row) =>
            row.status === "running" ? { ...row, status: "cancelled" as const } : row,
          ),
        },
        outbox: [{ type: "cancel" }],
      };
    }

    case "undo": {
      const change = action.change;
      if (change === "") return { state, outbox: [] };
      return {
        state: {
          ...state,
          actions: state.actions.map((row) =>
            row.change === change ? { ...row, undoing: true } : row,
          ),
        },
        outbox: [{ type: "undo", change }],
      };
    }

    case "history":
      return {
        state,
        outbox: [{ type: "history", limit: action.limit ?? 20 }],
      };

    case "signed-in":
      return { state: { ...state, signIn: "looking" }, outbox: [{ type: "models", refresh: true }] };

    case "menu-open":
      if (state.server !== "running" || state.menu !== null) return { state, outbox: [] };
      return {
        state: settled({ ...state, menu: { all: false, find: "", at: null, wrong: "" } }),
        outbox: [{ type: "models" }],
      };

    case "menu-close":
      return { state: { ...state, menu: null }, outbox: [] };

    case "menu-more":
      if (state.menu === null) return { state, outbox: [] };
      return { state: settled({ ...state, menu: { ...state.menu, all: !state.menu.all } }), outbox: [] };

    case "menu-find":
      if (state.menu === null) return { state, outbox: [] };
      return { state: settled({ ...state, menu: { ...state.menu, find: action.find } }), outbox: [] };

    case "menu-step":
      if (state.menu === null) return { state, outbox: [] };
      return { state: { ...state, menu: { ...state.menu, at: stepped(state, action.step) } }, outbox: [] };

    case "choose": {
      // One at a time, and only what the list shows.
      if (state.menu === null || state.choosing !== null || !rowsOf(state).some(({ id }) => id === action.model)) {
        return { state, outbox: [] };
      }
      if (action.model === state.using?.id) return { state: { ...state, menu: null }, outbox: [] };
      return {
        state: { ...state, choosing: action.model, menu: { ...state.menu, at: action.model, wrong: "" } },
        outbox: [{ type: "model", model: action.model }],
      };
    }

    default:
      return { state, outbox: [] };
  }
}

export interface Controller {
  getState(): PanelState;
  subscribe(listener: (state: PanelState) => void): () => void;
  dispatch(action: Action): void;
}

/**
 * Binds the reducer to a transport: every state change is applied, every frame it asks for is sent,
 * and every listener hears the new state once.
 */
export function createController(transport: Transport): Controller {
  let state = initialState();
  const listeners = new Set<(state: PanelState) => void>();

  const publish = (): void => {
    for (const listener of [...listeners]) listener(state);
  };

  const dispatch = (action: Action): void => {
    const step = reduce(state, action);
    state = step.state;
    for (const message of step.outbox) transport.send(message);
    publish();
  };

  transport.open({
    onOpen: () => dispatch({ kind: "open" }),
    onClose: (reason) => dispatch({ kind: "close", reason }),
    onMessage: (message) => dispatch({ kind: "message", message }),
  });

  return {
    getState: () => state,
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    dispatch,
  };
}
