// transport.ts — the one place the panel touches the network, and the fake that stands in for it.
//
// The wire: JSON text frames over one WebSocket on 127.0.0.1, every frame carrying
// `type`. Nothing here fetches anything but the panel's own origin.

import type { Kumi } from "./inside.ts";

/** What the producer is looking at, as the server describes it. */
export interface Focus {
  kind: string;
  name: string;
}

/** A file squeezed into a `prompt` frame. Images and files both ride along as base64. */
export interface Attachment {
  name: string;
  mime: string;
  dataBase64: string;
}

export type ClientMessage =
  | { type: "prompt"; text: string; attachments?: Attachment[] }
  | { type: "cancel" }
  | { type: "undo"; change: string }
  | { type: "history"; limit: number }
  | { type: "models"; refresh?: boolean }
  | { type: "model"; model: string }
  | { type: "focus" };

/** The model the next message goes to. */
export interface ModelView {
  id: string;
  name: string;
  /** Its service's short name ("Claude"). */
  service: string;
  effort?: string;
  /** KUMI_MODEL chose it. */
  pinned?: boolean;
}

export interface ModelRow {
  id: string;
  name: string;
  detail?: string;
  /** Its service has a newer one of its kind. */
  older?: boolean;
}

/** A service signed in to, or a model server that runs, and its models in its own order. */
export interface Service {
  id: string;
  name: string;
  state: "reading" | "listed" | "refused" | "unread";
  /** The command that signs in to it again, where it refused. */
  login?: string;
  models: ModelRow[];
}

export interface HistoryRow {
  id: string;
  summary: string;
  undoable: boolean;
  at: string;
}

export type ServerMessage =
  | { type: "ready"; model?: string; using?: ModelView; focus?: Focus; daemon?: boolean; start?: string; login?: string }
  | { type: "text.delta"; text: string }
  | { type: "action.started"; id: string; summary: string }
  | { type: "action.done"; id: string; summary: string; change?: string; undoable: boolean }
  | { type: "turn.done"; usage?: { input: number; output: number } }
  | { type: "history"; rows: HistoryRow[] }
  | { type: "models"; using?: ModelView; services: Service[]; done: boolean }
  | { type: "model"; using?: ModelView; note?: string }
  | { type: "model.failed"; model?: string; kind: string; message: string; using?: ModelView }
  | { type: "focus"; focus: Focus }
  | { type: "error"; kind: string; message: string };

/** Why the link went down. The panel shows a different face for each. */
export type CloseReason = "not-running" | "unauthorized" | "busy" | "lost" | "closed";

/** How long a panel waits before it asks again whether the one that is open somewhere else has closed. */
const BUSY_MS = 2000;
/** And the first time, before it says so: a panel that was just reloaded or cut off may only be finding its own last session. */
const OWN_MS = 500;
/** How often, and how many times, a server that doesn't answer or give a session is asked again before it's called gone. */
const RETRY_MS = 1000;
const TRIES = 5;
/** How long a server has to answer. One on this computer does at once. */
const ANSWER_MS = 3000;

export interface TransportHandlers {
  onOpen(): void;
  onClose(reason: CloseReason): void;
  onMessage(message: ServerMessage): void;
}

export interface Transport {
  open(handlers: TransportHandlers): void;
  send(message: ClientMessage): void;
  close(): void;
}

/**
 * The real link: probe `/health` so "Kumi isn't running" and "Kumi said no" stay different states,
 * then upgrade the same origin to a WebSocket. Kumi serves one panel at a time, and a browser doesn't say
 * why an upgrade failed, so `/health` says that too, and a panel that finds another one open asks again
 * until it has closed. A link that drops is looked for at the same address for a few seconds, and then the
 * server is gone: Kumi takes another port when it starts again. The token never appears here: `kumi serve --ui` set it
 * as an HttpOnly cookie, and the browser sends it on the upgrade.
 * In a device the panel is in a file, which has no cookie and is told nothing by a server: the page it is in says where
 * Kumi is, and how to see whether it is there.
 */
export class WebSocketTransport implements Transport {
  private socket: WebSocket | null = null;
  private handlers: TransportHandlers | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private failed = 0;
  private asked = false;
  private waiting = false;
  private closed = false;
  private readonly kumi: Kumi | null;

  constructor(kumi: Kumi | null = null) {
    this.kumi = kumi;
  }

  open(handlers: TransportHandlers): void {
    this.handlers = handlers;
    void this.connect();
  }

  send(message: ClientMessage): void {
    if (this.socket === null || this.socket.readyState !== WebSocket.OPEN) return;
    this.socket.send(JSON.stringify(message));
  }

  close(): void {
    this.closed = true;
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
    const socket = this.socket;
    this.socket = null;
    if (socket !== null) socket.close();
  }

  private endpoint(): string {
    if (this.kumi !== null) return this.kumi.ws;
    const page = window.location;
    const scheme = page.protocol === "https:" ? "wss:" : "ws:";
    return `${scheme}//${page.host}/ws`;
  }

  /** What the server says of itself: nothing there, not this panel's to ask, another panel open, or free. */
  private async probe(): Promise<"not-running" | "unauthorized" | "busy" | "free"> {
    if (this.kumi !== null) {
      const { kumi } = this;
      const seen = await new Promise<"free" | "busy" | "gone">((then) => kumi.look(then));
      return seen === "gone" ? "not-running" : seen;
    }
    let health: Response;
    const patience = new AbortController();
    const timer = setTimeout(() => patience.abort(), ANSWER_MS);
    try {
      health = await fetch(`${window.location.origin}/health`, {
        cache: "no-store",
        credentials: "same-origin",
        signal: patience.signal,
      });
    } catch {
      return "not-running";
    } finally {
      clearTimeout(timer);
    }
    if (health.status === 401) return "unauthorized";
    if (!health.ok) return "not-running";
    // Any program may have the port a Kumi left; only Kumi's says this.
    const said = (await health.json().catch(() => null)) as { ok?: unknown; busy?: unknown } | null;
    if (said?.ok !== true) return "not-running";
    return said.busy === true ? "busy" : "free";
  }

  private again(after: number): void {
    this.timer = setTimeout(() => void this.connect(), after);
  }

  private async connect(): Promise<void> {
    const found = await this.probe();
    if (this.closed) return;
    if (found === "busy") {
      if (!this.asked) {
        this.asked = true;
        this.again(OWN_MS);
        return;
      }
      // Said once, however long the wait.
      if (!this.waiting) this.handlers?.onClose("busy");
      this.waiting = true;
      this.failed = 0;
      this.again(BUSY_MS);
      return;
    }
    if (found === "free" && this.failed < TRIES) {
      this.dial();
      return;
    }
    if (found === "not-running") {
      this.failed += 1;
      if (this.failed < TRIES) {
        this.again(RETRY_MS);
        return;
      }
    }
    this.asked = false;
    this.waiting = false;
    this.failed = 0;
    this.handlers?.onClose(found === "free" ? "not-running" : found);
  }

  private dial(): void {
    let socket: WebSocket;
    try {
      socket = new WebSocket(this.endpoint());
    } catch {
      this.handlers?.onClose("not-running");
      return;
    }
    this.socket = socket;
    let opened = false;

    socket.addEventListener("open", () => {
      opened = true;
      this.failed = 0;
      this.asked = false;
      this.waiting = false;
      this.handlers?.onOpen();
    });
    socket.addEventListener("message", (event: MessageEvent) => {
      const message = parseServerMessage(event.data);
      if (message !== null) this.handlers?.onMessage(message);
    });
    socket.addEventListener("close", () => {
      this.socket = null;
      if (opened) {
        this.handlers?.onClose("lost");
        if (!this.closed) void this.connect();
      } else if (!this.closed) {
        // Another panel may have been let in since the probe: asked again, the server says so.
        this.failed += 1;
        if (this.failed === 1) void this.connect();
        else this.again(RETRY_MS);
      }
    });
    // An error is always followed by close, which is where the reason is decided.
    socket.addEventListener("error", () => undefined);
  }
}

/** Parses one frame, or answers null when it isn't a message this panel knows. */
export function parseServerMessage(data: unknown): ServerMessage | null {
  let parsed: unknown = data;
  if (typeof data === "string") {
    try {
      parsed = JSON.parse(data);
    } catch {
      return null;
    }
  }
  if (typeof parsed !== "object" || parsed === null) return null;
  const frame = parsed as { type?: unknown };
  if (typeof frame.type !== "string") return null;
  return parsed as ServerMessage;
}

/**
 * A transport with no socket: it records what the panel says and replays what a server would have
 * said. The tests drive the state machine through this, and `?mock=1` plays a script through it so
 * the panel can be looked at without a server.
 */
export class FakeTransport implements Transport {
  readonly sent: ClientMessage[] = [];
  private handlers: TransportHandlers | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;

  open(handlers: TransportHandlers): void {
    this.handlers = handlers;
  }

  send(message: ClientMessage): void {
    this.sent.push(message);
  }

  close(): void {
    this.stop();
  }

  /** The frame the panel sent last, which is what an assertion almost always wants. */
  lastSent(): ClientMessage | undefined {
    return this.sent[this.sent.length - 1];
  }

  /** Hand the panel a live link, as a server answering the upgrade would. */
  openNow(): void {
    this.handlers?.onOpen();
  }

  /** Take the link away, with the reason a real socket would have given. */
  fail(reason: CloseReason): void {
    this.handlers?.onClose(reason);
  }

  /** Deliver one frame. */
  emit(message: ServerMessage): void {
    this.handlers?.onMessage(message);
  }

  /**
   * Play frames in order, one every `gapMs`, so a scripted panel looks alive. Nothing is delivered
   * before the link opens.
   */
  play(script: readonly ServerMessage[], gapMs = 420): void {
    this.stop();
    if (script.length === 0) return;
    const waiting = [...script];
    const tick = (): void => {
      const next = waiting.shift();
      if (next === undefined) {
        this.timer = null;
        return;
      }
      this.emit(next);
      this.timer = setTimeout(tick, gapMs);
    };
    this.timer = setTimeout(tick, gapMs);
  }

  /** Forget any script still waiting. */
  stop(): void {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
  }
}