"use strict";
(() => {
  var __defProp = Object.defineProperty;
  var __defNormalProp = (obj, key, value) => key in obj ? __defProp(obj, key, { enumerable: true, configurable: true, writable: true, value }) : obj[key] = value;
  var __publicField = (obj, key, value) => __defNormalProp(obj, typeof key !== "symbol" ? key + "" : key, value);

  // src/face.ts
  var SHORT_FACE = "(max-height: 319px)";
  function newestAction(actions) {
    if (actions.length === 0) return -1;
    return actions[actions.length - 1]?.at === null ? actions.length - 1 : 0;
  }
  function stayAtNewest(box, stays, newest) {
    let staying = true;
    let size = "";
    const sized = () => `${box.clientWidth} ${box.clientHeight} ${box.scrollHeight}`;
    const show = () => {
      if (stays() && staying) box.scrollTop = newest();
      size = sized();
    };
    let fitting;
    for (const hand of ["wheel", "pointerdown", "touchstart", "keydown"]) {
      box.addEventListener(
        hand,
        () => {
          clearTimeout(fitting);
          fitting = void 0;
        },
        { passive: true }
      );
    }
    window.addEventListener("resize", () => {
      clearTimeout(fitting);
      fitting = setTimeout(() => {
        fitting = void 0;
        show();
      }, FITTING_MS);
    });
    box.addEventListener("scroll", () => {
      if (fitting !== void 0 || size !== sized()) {
        show();
        return;
      }
      staying = Math.abs(Math.min(newest(), box.scrollHeight - box.clientHeight) - box.scrollTop) <= 2;
    });
    new ResizeObserver(show).observe(box);
    return {
      show,
      /** Wherever they had scrolled to: there is something new to see. */
      showAgain: () => {
        staying = true;
        show();
      }
    };
  }
  var FITTING_MS = 300;
  function fitInput(input, short) {
    if (!short) {
      input.style.height = "";
      return;
    }
    input.style.height = "0";
    input.style.height = `${input.scrollHeight + input.offsetHeight - input.clientHeight}px`;
  }

  // src/transport.ts
  var BUSY_MS = 2e3;
  var OWN_MS = 500;
  var RETRY_MS = 1e3;
  var TRIES = 5;
  var ANSWER_MS = 3e3;
  var WebSocketTransport = class {
    constructor(kumi = null) {
      __publicField(this, "socket", null);
      __publicField(this, "handlers", null);
      __publicField(this, "timer", null);
      __publicField(this, "failed", 0);
      __publicField(this, "asked", false);
      __publicField(this, "waiting", false);
      __publicField(this, "closed", false);
      __publicField(this, "kumi");
      this.kumi = kumi;
    }
    open(handlers) {
      this.handlers = handlers;
      void this.connect();
    }
    send(message) {
      if (this.socket === null || this.socket.readyState !== WebSocket.OPEN) return;
      this.socket.send(JSON.stringify(message));
    }
    close() {
      this.closed = true;
      if (this.timer !== null) clearTimeout(this.timer);
      this.timer = null;
      const socket = this.socket;
      this.socket = null;
      if (socket !== null) socket.close();
    }
    endpoint() {
      if (this.kumi !== null) return this.kumi.ws;
      const page = window.location;
      const scheme = page.protocol === "https:" ? "wss:" : "ws:";
      return `${scheme}//${page.host}/ws`;
    }
    /** What the server says of itself: nothing there, not this panel's to ask, another panel open, or free. */
    async probe() {
      if (this.kumi !== null) {
        const { kumi } = this;
        const seen = await new Promise((then) => kumi.look(then));
        return seen === "gone" ? "not-running" : seen;
      }
      let health;
      const patience = new AbortController();
      const timer = setTimeout(() => patience.abort(), ANSWER_MS);
      try {
        health = await fetch(`${window.location.origin}/health`, {
          cache: "no-store",
          credentials: "same-origin",
          signal: patience.signal
        });
      } catch {
        return "not-running";
      } finally {
        clearTimeout(timer);
      }
      if (health.status === 401) return "unauthorized";
      if (!health.ok) return "not-running";
      const said2 = await health.json().catch(() => null);
      if (said2?.ok !== true) return "not-running";
      return said2.busy === true ? "busy" : "free";
    }
    again(after) {
      this.timer = setTimeout(() => void this.connect(), after);
    }
    async connect() {
      const found = await this.probe();
      if (this.closed) return;
      if (found === "busy") {
        if (!this.asked) {
          this.asked = true;
          this.again(OWN_MS);
          return;
        }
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
    dial() {
      let socket;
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
      socket.addEventListener("message", (event) => {
        const message = parseServerMessage(event.data);
        if (message !== null) this.handlers?.onMessage(message);
      });
      socket.addEventListener("close", () => {
        this.socket = null;
        if (opened) {
          this.handlers?.onClose("lost");
          if (!this.closed) void this.connect();
        } else if (!this.closed) {
          this.failed += 1;
          if (this.failed === 1) void this.connect();
          else this.again(RETRY_MS);
        }
      });
      socket.addEventListener("error", () => void 0);
    }
  };
  function parseServerMessage(data) {
    let parsed = data;
    if (typeof data === "string") {
      try {
        parsed = JSON.parse(data);
      } catch {
        return null;
      }
    }
    if (typeof parsed !== "object" || parsed === null) return null;
    const frame = parsed;
    if (typeof frame.type !== "string") return null;
    return parsed;
  }
  var FakeTransport = class {
    constructor() {
      __publicField(this, "sent", []);
      __publicField(this, "handlers", null);
      __publicField(this, "timer", null);
    }
    open(handlers) {
      this.handlers = handlers;
    }
    send(message) {
      this.sent.push(message);
    }
    close() {
      this.stop();
    }
    /** The frame the panel sent last, which is what an assertion almost always wants. */
    lastSent() {
      return this.sent[this.sent.length - 1];
    }
    /** Hand the panel a live link, as a server answering the upgrade would. */
    openNow() {
      this.handlers?.onOpen();
    }
    /** Take the link away, with the reason a real socket would have given. */
    fail(reason) {
      this.handlers?.onClose(reason);
    }
    /** Deliver one frame. */
    emit(message) {
      this.handlers?.onMessage(message);
    }
    /**
     * Play frames in order, one every `gapMs`, so a scripted panel looks alive. Nothing is delivered
     * before the link opens.
     */
    play(script, gapMs = 420) {
      this.stop();
      if (script.length === 0) return;
      const waiting = [...script];
      const tick = () => {
        const next = waiting.shift();
        if (next === void 0) {
          this.timer = null;
          return;
        }
        this.emit(next);
        this.timer = setTimeout(tick, gapMs);
      };
      this.timer = setTimeout(tick, gapMs);
    }
    /** Forget any script still waiting. */
    stop() {
      if (this.timer !== null) clearTimeout(this.timer);
      this.timer = null;
    }
  };

  // src/models.ts
  var MANY = 8;
  function shortName({ name, service }) {
    return name.startsWith(`${service} `) ? name.slice(service.length + 1) : name;
  }
  function shown({ services, using, menu }) {
    const find = menu?.find.trim().toLowerCase() ?? "";
    const wanted = (service, model) => find === "" ? menu?.all === true || model.older !== true || model.id === using?.id : `${service.name} ${model.name}`.toLowerCase().includes(find);
    return services.map((service) => ({ service, models: service.models.filter((model) => wanted(service, model)) })).filter(({ models }) => find === "" || models.length > 0);
  }
  var rowsOf = (state) => shown(state).flatMap(({ models }) => models);
  function olderOnes({ services, using }) {
    return services.flatMap(({ models }) => models).filter((model) => model.older === true && model.id !== using?.id).length;
  }
  function hasFind(state) {
    return state.menu !== null && (state.menu.find !== "" || rowsOf({ ...state, menu: { ...state.menu, find: "" } }).length > MANY);
  }
  function settled(state) {
    if (state.menu === null) return state;
    const rows = rowsOf(state);
    const at = [state.menu.at, state.using?.id].find((id) => rows.some((row) => row.id === id)) ?? rows[0]?.id ?? null;
    return at === state.menu.at ? state : { ...state, menu: { ...state.menu, at } };
  }
  function stepped(state, step) {
    const rows = rowsOf(state);
    const here = rows.findIndex((row) => row.id === state.menu?.at);
    const to = { next: here + 1, previous: here - 1, first: 0, last: -1 }[step];
    return rows.at(to % rows.length)?.id ?? null;
  }
  function merged(before, now) {
    return now.map((service) => {
      const had = before.find(({ id }) => id === service.id);
      return service.state === "reading" && had !== void 0 ? had : service;
    });
  }
  var sentence = (text) => /[.!?…]$/.test(text.trim()) ? text.trim() : `${text.trim()}.`;
  function saidOfChange(from, to, { answering, talked, chosen, note }) {
    const name = shortName(to);
    if (from === null && answering && !chosen) return `Kumi took ${name} for this answer. You can change it at the top right.`;
    const said2 = [`Kumi talks to ${name} from your next message.`];
    if (answering && from !== null) said2.unshift(`This answer finishes with ${shortName(from)}.`);
    if (talked) said2.push("The conversation goes on.");
    if (chosen && to.pinned === true) said2.push("KUMI_MODEL is set, so this lasts until Kumi closes.");
    if (note !== void 0) said2.push(sentence(note));
    return said2.join(" ");
  }
  function saidOfFailure({ services }, id, why, using) {
    if (id === void 0) return `Kumi couldn't look for your models: ${sentence(why)}`;
    const service = services.find(({ models }) => models.some((model) => model.id === id));
    const name = service?.models.find((model) => model.id === id)?.name ?? id;
    const still = using === null ? "" : ` Kumi still talks to ${shortName(using)}.`;
    return `Couldn't switch to ${shortName({ name, service: service?.name ?? "" })}: ${sentence(why)}${still}`;
  }

  // src/state.ts
  var START_COMMAND = "kumi --panel";
  var LOGIN_COMMAND = "kumi login";
  function initialState() {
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
      unsent: null
    };
  }
  function wantsSignIn(state) {
    return state.server === "running" && state.listed && state.services.length === 0;
  }
  function isEmptyThread(state) {
    return state.thread.length === 0 && state.streaming === null && state.error === null && !state.attachOff && state.switched === "" && !wantsSignIn(state) && !state.cancelled && state.server !== "not-running" && state.server !== "busy" && state.server !== "unauthorized";
  }
  function foldStreaming(state) {
    if (state.streaming === null || state.streaming.trim() === "") {
      return { ...state, streaming: null };
    }
    return {
      ...state,
      streaming: null,
      thread: [...state.thread, { id: `t${state.thread.length + 1}`, role: "kumi", text: state.streaming }]
    };
  }
  function upsertAction(state, row) {
    const index = state.actions.findIndex((existing) => existing.id === row.id);
    if (index === -1) return [...state.actions, row];
    const next = [...state.actions];
    next[index] = row;
    return next;
  }
  function historyActions(rows) {
    return rows.map((row) => ({
      id: row.id,
      summary: row.summary,
      status: "done",
      undoable: row.undoable === true,
      change: row.undoable === true ? row.id : null,
      undoing: false,
      at: row.at
    }));
  }
  function hear(asked, message) {
    const [first, ...rest] = asked;
    if (first === void 0) return asked;
    switch (message.type) {
      case "text.delta":
      case "action.started":
      case "action.done":
        return first.heard ? asked : [{ ...first, heard: true }, ...rest];
      case "turn.done":
        return [];
      case "error":
        return rest.length > 0 ? asked.slice(0, -1) : [{ ...first, heard: true }];
      default:
        return asked;
    }
  }
  function takeBack(state) {
    const lost = state.asked.filter((each) => !each.heard);
    if (lost.length === 0) return { ...state, asked: [] };
    return {
      ...state,
      asked: [],
      thread: state.thread.filter((row) => !lost.some((each) => each.row === row.id)),
      unsent: {
        text: lost.map((each) => each.text).filter((text) => text !== "").join("\n\n"),
        attachments: lost.flatMap((each) => each.attachments)
      }
    };
  }
  function onMessage(state, message) {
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
            cancelled: false
          },
          outbox: []
        };
      case "text.delta":
        return {
          state: {
            ...state,
            streaming: (state.streaming ?? "") + message.text,
            inflight: true
          },
          outbox: []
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
              at: null
            })
          },
          outbox: []
        };
      case "action.done": {
        const undoable = message.undoable === true;
        const change2 = undoable && typeof message.change === "string" ? message.change : null;
        return {
          state: {
            ...state,
            actions: upsertAction(state, {
              id: message.id,
              summary: message.summary,
              status: "done",
              undoable,
              change: change2,
              undoing: false,
              at: null
            })
          },
          outbox: []
        };
      }
      case "turn.done":
        return { state: { ...foldStreaming(state), inflight: false }, outbox: [] };
      case "history":
        return {
          state: { ...state, actions: historyActions(Array.isArray(message.rows) ? message.rows : []) },
          outbox: []
        };
      case "models": {
        const services = merged(state.services, message.services);
        const signIn = message.done && state.signIn === "looking" ? services.length === 0 ? "not-found" : "no" : state.signIn;
        const now = { ...state, using: message.using ?? null, services, listed: message.done || state.listed, signIn };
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
        } else if (message.note !== void 0 && now.switched !== "" && !now.switched.endsWith(message.note)) {
          now.switched = `${now.switched} ${message.note}`;
        }
        return { state: settled(now), outbox: [] };
      }
      case "model.failed": {
        const using = message.using ?? null;
        const wrong = saidOfFailure(state, message.model, message.message, using);
        const now = { ...state, using, choosing: null, signIn: "no" };
        if (state.menu !== null) return { state: settled({ ...now, menu: { ...state.menu, wrong } }), outbox: [] };
        return { state: { ...now, error: { kind: "model", message: wrong } }, outbox: [] };
      }
      case "focus":
        return { state: { ...state, focus: message.focus }, outbox: [] };
      case "error":
        return {
          state: {
            ...state,
            error: { kind: message.kind, message: message.message },
            actions: state.actions.map((row) => row.undoing ? { ...row, undoing: false } : row)
          },
          outbox: []
        };
      default:
        return { state, outbox: [] };
    }
  }
  function onClose(state, reason) {
    switch (reason) {
      case "not-running":
      case "busy":
        return {
          state: { ...foldStreaming(state), server: reason, inflight: false, error: null },
          outbox: []
        };
      case "unauthorized":
        return {
          state: {
            ...foldStreaming(state),
            server: "unauthorized",
            inflight: false,
            error: {
              kind: "auth",
              message: "The panel's token is stale. Reopen it from the url in ui.json."
            }
          },
          outbox: []
        };
      case "lost":
        return {
          state: {
            ...foldStreaming(state),
            server: "lost",
            inflight: false,
            error: { kind: "network", message: "The connection to Kumi dropped. Trying again…" }
          },
          outbox: []
        };
      case "closed":
        return { state: { ...foldStreaming(state), server: "lost", inflight: false }, outbox: [] };
      default:
        return { state, outbox: [] };
    }
  }
  function reduce(state, action) {
    switch (action.kind) {
      case "open":
        return {
          state: { ...state, server: "running", error: null, back: null },
          outbox: [
            { type: "history", limit: 20 },
            { type: "models" }
          ]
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
        if (state.server !== "running") return { state, outbox: [] };
        if (text === "/model" && attachments.length === 0) return reduce(state, { kind: "menu-open" });
        const folded = foldStreaming(state).thread;
        const thread = state.switched === "" ? folded : [...folded, { id: `t${folded.length + 1}`, role: "note", text: state.switched }];
        const row = `t${thread.length + 1}`;
        const prompt = attachments.length === 0 ? { type: "prompt", text } : { type: "prompt", text, attachments };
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
            error: null
          },
          outbox: [prompt]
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
            actions: folded.actions.map(
              (row) => row.status === "running" ? { ...row, status: "cancelled" } : row
            )
          },
          outbox: [{ type: "cancel" }]
        };
      }
      case "undo": {
        const change2 = action.change;
        if (change2 === "") return { state, outbox: [] };
        return {
          state: {
            ...state,
            actions: state.actions.map(
              (row) => row.change === change2 ? { ...row, undoing: true } : row
            )
          },
          outbox: [{ type: "undo", change: change2 }]
        };
      }
      case "history":
        return {
          state,
          outbox: [{ type: "history", limit: action.limit ?? 20 }]
        };
      case "signed-in":
        return { state: { ...state, signIn: "looking" }, outbox: [{ type: "models", refresh: true }] };
      case "menu-open":
        if (state.server !== "running" || state.menu !== null) return { state, outbox: [] };
        return {
          state: settled({ ...state, menu: { all: false, find: "", at: null, wrong: "" } }),
          outbox: [{ type: "models" }]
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
        if (state.menu === null || state.choosing !== null || !rowsOf(state).some(({ id }) => id === action.model)) {
          return { state, outbox: [] };
        }
        if (action.model === state.using?.id) return { state: { ...state, menu: null }, outbox: [] };
        return {
          state: { ...state, choosing: action.model, menu: { ...state.menu, at: action.model, wrong: "" } },
          outbox: [{ type: "model", model: action.model }]
        };
      }
      default:
        return { state, outbox: [] };
    }
  }
  function createController(transport) {
    let state = initialState();
    const listeners = /* @__PURE__ */ new Set();
    const publish = () => {
      for (const listener of [...listeners]) listener(state);
    };
    const dispatch = (action) => {
      const step = reduce(state, action);
      state = step.state;
      for (const message of step.outbox) transport.send(message);
      publish();
    };
    transport.open({
      onOpen: () => dispatch({ kind: "open" }),
      onClose: (reason) => dispatch({ kind: "close", reason }),
      onMessage: (message) => dispatch({ kind: "message", message })
    });
    return {
      getState: () => state,
      subscribe: (listener) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      },
      dispatch
    };
  }

  // src/inside.ts
  var devicesKumi = () => window.kumi ?? null;
  var insideLive = () => devicesKumi() !== null || "max" in window;
  function holdBack() {
    for (const type of ["contextmenu", "dragstart", "dragover", "drop"]) window.addEventListener(type, (event) => event.preventDefault());
    window.addEventListener("keydown", (event) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "p") event.preventDefault();
    });
  }

  // src/draw.ts
  var Written = class {
    constructor(tag, className) {
      __publicField(this, "node");
      __publicField(this, "kids", []);
      this.node = document.createElement(tag);
      this.node.className = className;
    }
    draw(kids) {
      change(this.node, this.kids, kids);
      this.kids = kids;
    }
  };
  function made(kid) {
    if (typeof kid === "string") return document.createTextNode(kid);
    const node = document.createElement(kid.tag);
    if (kid.look !== void 0) node.className = `md-${kid.look}`;
    if (kid.start !== void 0) node.start = kid.start;
    for (const inside of kid.kids) node.appendChild(made(inside));
    return node;
  }
  var same = (a, b) => a.tag === b.tag && a.look === b.look && a.start === b.start;
  function change(node, before, after) {
    for (let n = 0; n < after.length; n += 1) {
      const [was, is] = [before[n], after[n]];
      const there = node.childNodes[n];
      if (was === void 0 || there === void 0) {
        node.appendChild(made(is));
      } else if (typeof was === "string" && typeof is === "string") {
        if (was === is) continue;
        if (is.startsWith(was)) there.appendData(is.slice(was.length));
        else there.data = is;
      } else if (typeof was !== "string" && typeof is !== "string" && same(was, is)) {
        change(there, was.kids, is.kids);
      } else {
        there.replaceWith(made(is));
      }
    }
    for (let extra = before.length; extra > after.length; extra -= 1) node.lastChild?.remove();
  }
  function place(parent, nodes) {
    const stay = new Set(nodes);
    for (const node of [...parent.childNodes]) if (!stay.has(node)) node.remove();
    nodes.forEach((node, n) => {
      const there = parent.childNodes[n] ?? null;
      if (there !== node) parent.insertBefore(node, there);
    });
  }

  // src/markdown.ts
  var DEEPEST = 8;
  var MOST_COLUMNS = 64;
  var LONGEST_ADDRESS = 1e3;
  function markdown(text, open) {
    return blocks(text.replace(/\r\n?/g, "\n").split("\n"), open, 0);
  }
  var mark = (tag, kids) => ({ tag, kids });
  var HEADING = /^ {0,3}(#{1,6})[ \t]+(.*)$/;
  var RULE = /^ {0,3}(?:(?:-[ \t]*){3,}|(?:\*[ \t]*){3,}|(?:_[ \t]*){3,})$/;
  var FENCE = /^([ \t]*)(`{3,}|~{3,})[^`]*$/;
  var ITEM = /^([ \t]*)([-*+]|\d{1,9}[.)])(?:([ \t]+)(.*))?$/;
  var UNDER = /^[ \t]*\|?[ \t:|-]*$/;
  var BEGUN = /^[ \t]*(?:[-*+]{1,2}|\||#{1,6}|`{1,2}|~{1,2})[ \t]*$/;
  var blank = (line) => line.trim() === "";
  function blocks(lines, open, depth) {
    const found = [];
    let at = 0;
    while (at < lines.length) {
      const line = lines[at] ?? "";
      if (blank(line)) {
        at += 1;
        continue;
      }
      if (open && at === lines.length - 1 && BEGUN.test(line)) break;
      const fence = FENCE.exec(line);
      if (fence !== null) {
        at = code(lines, at, fence[1] ?? "", fence[2] ?? "", open, found);
        continue;
      }
      if (RULE.test(line)) {
        found.push(mark("hr", []));
        at += 1;
        continue;
      }
      const heading = HEADING.exec(line);
      if (heading !== null) {
        at += 1;
        const level = Math.min((heading[1] ?? "").length + 1, 6);
        found.push(mark(`h${level}`, inline(unclosed(heading[2] ?? ""), open && at === lines.length, 0)));
        continue;
      }
      if (depth < DEEPEST && ITEM.test(line)) {
        at = list(lines, at, open, depth, found);
        continue;
      }
      const columns = tableAt(lines, at, open);
      if (columns !== null) {
        at = table(lines, at, columns, open, found);
        continue;
      }
      const from = at;
      do
        at += 1;
      while (at < lines.length && !ends(lines, at, open, depth));
      const text = lines.slice(from, at).map((part) => part.trimEnd()).join("\n");
      found.push(mark("p", inline(text, open && at === lines.length, 0)));
    }
    return found;
  }
  function ends(lines, at, open, depth) {
    const line = lines[at] ?? "";
    if (blank(line) || begins(line)) return true;
    if (open && at === lines.length - 1 && BEGUN.test(line)) return true;
    if (depth < DEEPEST && ITEM.exec(line)?.[4]) return true;
    return tableAt(lines, at, open) !== null;
  }
  var begins = (line) => FENCE.test(line) || RULE.test(line) || HEADING.test(line);
  function unclosed(text) {
    const words = text.trimEnd();
    let end = words.length;
    while (words[end - 1] === "#") end -= 1;
    return end < words.length && (end === 0 || /[ \t]/.test(words[end - 1] ?? "")) ? words.slice(0, end).trimEnd() : words;
  }
  function run(line, letter) {
    const text = line.trim();
    for (const each of text) if (each !== letter) return 0;
    return text.length;
  }
  function code(lines, from, indent, fence, open, found) {
    const letter = fence[0] ?? "";
    let at = from + 1;
    while (at < lines.length && run(lines[at] ?? "", letter) < fence.length) at += 1;
    const inside = lines.slice(from + 1, at).map((line) => dedent(line, width(indent)));
    if (open && at === lines.length && run(inside[inside.length - 1] ?? "", letter) > 0) inside.pop();
    found.push(mark("pre", [mark("code", [inside.join("\n")])]));
    return at + 1;
  }
  function width(line) {
    let columns = 0;
    for (const letter of line) {
      if (letter === " ") columns += 1;
      else if (letter === "	") columns += 4;
      else break;
    }
    return columns;
  }
  function dedent(line, columns) {
    let at = 0;
    for (let gone = 0; gone < columns && (line[at] === " " || line[at] === "	"); at += 1) gone += line[at] === "	" ? 4 : 1;
    return line.slice(at);
  }
  function list(lines, from, open, depth, found) {
    const head = ITEM.exec(lines[from] ?? "");
    const ordered = /\d/.test(head?.[2] ?? "");
    const inner = width(head?.[1] ?? "") + 2;
    const items = [];
    let at = from;
    for (; ; ) {
      const item = ITEM.exec(lines[at] ?? "");
      if (item === null || /\d/.test(item[2] ?? "") !== ordered || width(item[1] ?? "") >= inner) break;
      const words = width(item[1] ?? "") + (item[2] ?? "").length + Math.min((item[3] ?? "").length, 4);
      const body = [item[4] ?? ""];
      at += 1;
      while (at < lines.length) {
        const line = lines[at] ?? "";
        if (blank(line)) {
          const next2 = past(lines, at);
          if (next2 === lines.length || width(lines[next2] ?? "") < inner) break;
          while (at < next2) {
            body.push("");
            at += 1;
          }
        } else if (width(line) >= inner) {
          body.push(dedent(line, words));
          at += 1;
        } else if (ITEM.test(line) || begins(line)) {
          break;
        } else {
          body.push(line.trimStart());
          at += 1;
        }
      }
      items.push(mark("li", blocks(body, open && at === lines.length, depth + 1)));
      const next = past(lines, at);
      if (next === lines.length || !ITEM.test(lines[next] ?? "") || RULE.test(lines[next] ?? "")) break;
      if (/\d/.test(ITEM.exec(lines[next] ?? "")?.[2] ?? "") !== ordered) break;
      at = next;
    }
    const made2 = mark(ordered ? "ol" : "ul", items);
    if (ordered) made2.start = Number.parseInt(head?.[2] ?? "1", 10);
    found.push(made2);
    return at;
  }
  function past(lines, at) {
    let next = at;
    while (next < lines.length && blank(lines[next] ?? "")) next += 1;
    return next;
  }
  function tableAt(lines, at, open) {
    const head = lines[at] ?? "";
    if (!head.includes("|")) return null;
    const under = lines[at + 1] ?? "";
    if (!UNDER.test(under)) return null;
    const coming = open && head.trimStart().startsWith("|") && at + 2 >= lines.length;
    const names = cells(head);
    if (names.length > MOST_COLUMNS) return null;
    const stand = under.includes("-") ? cells(under) : [];
    const whole = under.includes("|") || names.length === 1 ? stand.length === names.length : false;
    if (whole && stand.every((cell) => /^:?-+:?$/.test(cell))) {
      return stand.map((cell) => cell.endsWith(":") ? cell.startsWith(":") ? "center" : "right" : "left");
    }
    return coming ? names.map(() => "left") : null;
  }
  function cells(line) {
    let text = line.trim();
    if (text.startsWith("|")) text = text.slice(1);
    const found = [];
    let from = 0;
    for (let at = 0; at < text.length; at += 1) {
      if (text[at] === "\\") at += 1;
      else if (text[at] === "|") {
        found.push(text.slice(from, at).trim());
        from = at + 1;
      }
    }
    if (from < text.length || found.length === 0) found.push(text.slice(from).trim());
    return found;
  }
  function table(lines, from, columns, open, found) {
    const row = (line, tag, last) => {
      const said2 = cells(line);
      const kept = said2.length > columns.length ? [...said2.slice(0, columns.length - 1), said2.slice(columns.length - 1).join(" | ")] : said2;
      return mark(
        "tr",
        kept.map((cell, n) => {
          const made3 = mark(tag, inline(cell, open && last && n === kept.length - 1, 0));
          const stands = columns[n];
          if (stands === "center" || stands === "right") made3.look = stands;
          return made3;
        })
      );
    };
    const head = row(lines[from] ?? "", "th", from >= lines.length - 1);
    const rows = [];
    let at = Math.min(from + 2, lines.length);
    while (at < lines.length && (lines[at] ?? "").includes("|") && !begins(lines[at] ?? "")) {
      if (!(open && at === lines.length - 1 && BEGUN.test(lines[at] ?? ""))) rows.push(row(lines[at] ?? "", "td", at === lines.length - 1));
      at += 1;
    }
    const made2 = mark("div", [mark("table", [mark("thead", [head]), mark("tbody", rows)])]);
    made2.look = "table";
    found.push(made2);
    return at;
  }
  var MARKS = /[\\`*_[<]/g;
  var PUNCTUATION = /[!-/:-@[-`{-~]/;
  var LINE_BREAK = /<br[ \t]{0,8}\/?>/iy;
  var spaceAt = (text, at) => at < 0 || at >= text.length || /\s/.test(text[at] ?? "");
  var wordAt = (text, at) => at >= 0 && at < text.length && /[A-Za-z0-9]/.test(text[at] ?? "");
  function together(text, at) {
    let end = at + 1;
    while (end < text.length && text[end] === text[at]) end += 1;
    return end - at;
  }
  function codeIn(text) {
    const found = /* @__PURE__ */ new Map();
    const runs = /* @__PURE__ */ new Map();
    const order = [];
    for (let at = text.indexOf("`"); at !== -1; ) {
      const size = together(text, at);
      order.push({ at, size });
      const same2 = runs.get(size);
      if (same2 === void 0) runs.set(size, [at]);
      else same2.push(at);
      at = text.indexOf("`", at + size);
    }
    const seen = /* @__PURE__ */ new Map();
    let past2 = 0;
    for (const { at, size } of order) {
      if (at < past2 || text[at - 1] === "\\") continue;
      const same2 = runs.get(size) ?? [];
      let next = seen.get(size) ?? 0;
      while (next < same2.length && (same2[next] ?? 0) <= at) next += 1;
      seen.set(size, next);
      const end = same2[next];
      if (end === void 0) continue;
      found.set(at, { size, end });
      past2 = end + size;
    }
    return found;
  }
  function inline(text, open, depth) {
    const kids = [];
    const say = (more) => {
      if (more === "") return;
      const last = kids.length - 1;
      const before = kids[last];
      if (typeof before === "string") kids[last] = before + more;
      else kids.push(more);
    };
    if (depth >= DEEPEST) {
      say(text);
      return kids;
    }
    const codes = codeIn(text);
    const lastBreak = text.lastIndexOf("\n");
    const endless = /* @__PURE__ */ new Set();
    let bracket = -1;
    const end = (from, letter, size) => {
      const kind = letter + size;
      if (endless.has(kind)) return -1;
      for (let at2 = from; at2 < text.length; at2 += 1) {
        const each = text[at2];
        if (each === "\\") at2 += 1;
        else if (each === "`") {
          const inside = codes.get(at2);
          at2 += inside === void 0 ? together(text, at2) - 1 : inside.end + inside.size - 1 - at2;
        } else if (each === letter) {
          const count = together(text, at2);
          const past2 = at2 + count;
          const closes = count >= size && !(size === 1 && count === 2) && !spaceAt(text, at2 - 1);
          if (closes && !((letter === "_" || size === 1) && wordAt(text, past2))) return past2 - size;
          at2 = past2 - 1;
        }
      }
      endless.add(kind);
      return -1;
    };
    let at = 0;
    while (at < text.length) {
      MARKS.lastIndex = at;
      const next = MARKS.exec(text)?.index ?? text.length;
      const bang = next > at && text[next] === "[" && text[next - 1] === "!";
      say(text.slice(at, bang ? next - 1 : next));
      at = next;
      if (at === text.length) break;
      const letter = text[at] ?? "";
      if (letter === "\\") {
        const kept = text[at + 1] ?? "";
        say(PUNCTUATION.test(kept) ? kept : letter + kept);
        at += 2;
        continue;
      }
      if (letter === "<") {
        LINE_BREAK.lastIndex = at;
        const broken = LINE_BREAK.exec(text);
        say(broken === null ? letter : "\n");
        at += broken === null ? 1 : broken[0].length;
        continue;
      }
      if (letter === "[") {
        if (bracket <= at) bracket = text.indexOf("]", at);
        if (bracket === -1) bracket = text.length;
        const address = text[bracket + 1] === "(" ? addressAt(text, bracket + 2) : null;
        if (address === null) {
          say(bang ? "![" : letter);
          at += 1;
          continue;
        }
        const label = text.slice(at + 1, bracket);
        for (const kid of inline(label, false, depth + 1)) {
          if (typeof kid === "string") say(kid);
          else kids.push(kid);
        }
        if (address.words !== "" && address.words !== label) say(label === "" ? address.words : ` (${address.words})`);
        at = address.end + 1;
        continue;
      }
      if (letter === "`") {
        const inside = codes.get(at);
        const size = inside?.size ?? together(text, at);
        if (inside !== void 0) {
          kids.push(mark("code", [codeWords(text.slice(at + size, inside.end))]));
          at = inside.end + size;
        } else if (open && lastBreak < at) {
          if (at + size < text.length) kids.push(mark("code", [text.slice(at + size)]));
          break;
        } else {
          say(text.slice(at, at + size));
          at += size;
        }
        continue;
      }
      const count = together(text, at);
      const from = at + count;
      if (open && letter === "*" && from === text.length) break;
      const begins2 = count <= 3 && !spaceAt(text, from) && !((letter === "_" || count === 1) && wordAt(text, at - 1));
      let taken = false;
      for (const size of begins2 ? count === 3 ? [3, 2, 1] : [count] : []) {
        const stop = end(from, letter, size);
        if (stop === -1) continue;
        const inside = inline(text.slice(at + size, stop), false, depth + 1);
        kids.push(size === 3 ? mark("strong", [mark("em", inside)]) : mark(size === 2 ? "strong" : "em", inside));
        at = stop + size;
        taken = true;
        break;
      }
      if (taken) continue;
      if (begins2 && open && letter === "*" && count === 2) {
        kids.push(mark("strong", inline(text.slice(from), true, depth + 1)));
        break;
      }
      say(text.slice(at, from));
      at = from;
    }
    return kids;
  }
  function codeWords(text) {
    const words = text.replace(/\n/g, " ");
    return words.length > 2 && words.startsWith(" ") && words.endsWith(" ") && words.trim() !== "" ? words.slice(1, -1) : words;
  }
  function addressAt(text, from) {
    let inside = 0;
    const most = Math.min(text.length, from + LONGEST_ADDRESS);
    for (let at = from; at < most; at += 1) {
      const letter = text[at];
      if (letter === "\n") return null;
      if (letter === "(") inside += 1;
      if (letter !== ")") continue;
      if (inside === 0) {
        const words = text.slice(from, at).trim();
        const space = words.search(/\s/);
        return { words: space === -1 ? words : words.slice(0, space), end: at };
      }
      inside -= 1;
    }
    return null;
  }

  // src/render.ts
  var SERVER_LABEL = {
    connecting: "connecting",
    running: "connected",
    "not-running": "server not running",
    unauthorized: "token stale",
    busy: "open elsewhere",
    lost: "link lost"
  };
  function element(tag, className, text) {
    const node = document.createElement(tag);
    if (className !== void 0) node.className = className;
    if (text !== void 0) node.textContent = text;
    return node;
  }
  function replaceChildren(parent, fragment) {
    parent.textContent = "";
    parent.append(fragment);
  }
  function clockTime(at) {
    if (at === null) return "";
    const when = new Date(at);
    if (Number.isNaN(when.getTime())) return "";
    const hours = String(when.getHours()).padStart(2, "0");
    const minutes = String(when.getMinutes()).padStart(2, "0");
    return `${hours}:${minutes}`;
  }
  function yourRow(text) {
    const item = element("li", "bubble bubble-you");
    item.append(element("span", "bubble-who", "you"));
    item.append(element("p", "bubble-text", text));
    return item;
  }
  function answerRow() {
    const item = element("li", "bubble bubble-kumi");
    item.append(element("span", "bubble-who", "kumi"));
    const written = new Written("div", "bubble-text md");
    item.append(written.node);
    return { item, written, text: "" };
  }
  var writing = null;
  var said = /* @__PURE__ */ new WeakMap();
  function threadRow(row) {
    const there = said.get(row);
    if (there !== void 0) return there;
    let item;
    if (row.role === "you") {
      item = yourRow(row.text);
    } else if (row.role === "note") {
      item = element("li", "switched", row.text);
    } else {
      const answer = writing !== null && row.text.startsWith(writing.text) ? writing : answerRow();
      if (answer === writing) writing = null;
      answer.written.draw(markdown(row.text, false));
      item = answer.item;
    }
    said.set(row, item);
    return item;
  }
  function writingRow(text) {
    writing ?? (writing = answerRow());
    writing.text = text;
    writing.written.draw(markdown(text, true));
    return writing.item;
  }
  function notice(text, className = "notice") {
    return element("li", `notice ${className}`, text);
  }
  function errorRow(error) {
    const item = element("li", "notice notice-error");
    item.append(element("span", "notice-tag", error.kind === "model" ? "The model wasn't changed" : `Error · ${error.kind}`));
    item.append(element("p", "notice-text", error.message));
    return item;
  }
  function serverDownRow(start) {
    const item = element("li", "notice notice-down");
    item.append(element("span", "notice-tag", "Kumi's server isn't running"));
    item.append(element("p", "notice-text", "Start it in a terminal, then open the panel again:"));
    const command = element("code", "command", start);
    item.append(command);
    return item;
  }
  function busyRow() {
    const item = element("li", "notice notice-down");
    item.append(element("span", "notice-tag", "Kumi's panel is already open"));
    item.append(
      element("p", "notice-text", "One panel at a time: it's open in another device or window. Close that one and this one connects by itself.")
    );
    return item;
  }
  function backRow(back, start, handlers) {
    const item = element("li", "notice notice-down");
    item.append(element("span", "notice-tag", "Kumi has stopped or restarted"));
    if (back === "reload") {
      item.append(element("p", "notice-text", "Press Reload on Kumi Panel, or delete Kumi Panel Strip and add it again. If Kumi isn't running, start it first:"));
      item.append(element("code", "command", start));
      return item;
    }
    item.append(element("p", "notice-text", "What you typed is still in the box. Copy it first if you want to keep it."));
    const go = element("button", "notice-go", "Open the panel again");
    go.type = "button";
    go.addEventListener("click", () => handlers.onBack());
    item.append(go);
    return item;
  }
  function signInRow(state, handlers) {
    const item = element("li", "notice notice-down notice-sign-in");
    item.append(element("span", "notice-tag", "Kumi needs an AI service"));
    const missed = state.signIn === "not-found";
    item.append(element("p", "notice-text", missed ? "Kumi doesn't see a sign-in yet. Type this in a terminal:" : "To sign in, type this in a terminal:"));
    item.append(element("code", "command", state.login));
    const go = element("button", "notice-go", "I’ve signed in");
    go.type = "button";
    go.disabled = state.signIn === "looking";
    go.addEventListener("click", () => handlers.onSignedIn());
    item.append(go);
    return item;
  }
  function attachOffRow() {
    const item = element("li", "notice");
    item.append(element("span", "notice-tag", "Attach is off inside Live"));
    item.append(element("p", "notice-text", "The window for choosing a file can crash Live. To send a file, run Kumi in a terminal without --panel and drag it in there."));
    return item;
  }
  function tokenStaleRow() {
    const item = element("li", "notice notice-error");
    item.append(element("span", "notice-tag", "Error · auth"));
    item.append(element("p", "notice-text", "The token in ui.json has changed. Reopen the panel from its url."));
    return item;
  }
  function emptyRow() {
    const item = element("li", "notice notice-empty");
    item.append(element("span", "notice-tag", "Nothing here yet"));
    item.append(element("p", "notice-text", "Ask for a change; Kumi's answer and its actions land here."));
    return item;
  }
  function actionRow(row, handlers) {
    const item = element("li", "action");
    item.dataset.status = row.status;
    item.append(element("span", "action-mark"));
    item.append(element("span", "action-summary", row.summary));
    const at = clockTime(row.at);
    if (at !== "") item.append(element("span", "action-when", at));
    if (row.undoable && row.change !== null) {
      const undo = element("button", "undo", row.undoing ? "Undoing…" : "Undo");
      undo.type = "button";
      undo.disabled = row.undoing;
      undo.dataset.change = row.change;
      undo.setAttribute("aria-label", `Undo: ${row.summary}`);
      undo.addEventListener("click", () => handlers.onUndo(row.change ?? ""));
      item.append(undo);
    }
    return item;
  }
  function renderChips(refs, attachments, handlers) {
    refs.chips.textContent = "";
    if (attachments.length === 0) {
      refs.chips.dataset.empty = "true";
      return;
    }
    refs.chips.dataset.empty = "false";
    for (const attachment of attachments) {
      const chip = element("span", "chip");
      chip.append(element("span", "chip-name", attachment.name));
      const drop = element("button", "chip-drop", "×");
      drop.type = "button";
      drop.setAttribute("aria-label", `Remove ${attachment.name}`);
      drop.addEventListener("click", () => handlers.onRemoveAttachment(attachment.name));
      chip.append(drop);
      refs.chips.append(chip);
    }
  }
  function renderPanel(refs, state, attachments, handlers, short) {
    refs.focus.textContent = state.focus === null ? "no focus" : `${state.focus.kind} · ${state.focus.name}`;
    refs.focus.title = refs.focus.textContent;
    refs.server.dataset.status = state.server;
    refs.serverLabel.textContent = SERVER_LABEL[state.server];
    const thread = [];
    if (isEmptyThread(state)) thread.push(emptyRow());
    for (const row of state.thread) thread.push(threadRow(row));
    if (state.streaming !== null) thread.push(writingRow(state.streaming));
    else writing = null;
    if (state.back !== null) thread.push(backRow(state.back, state.start, handlers));
    else if (state.server === "not-running") thread.push(serverDownRow(state.start));
    else if (state.server === "unauthorized") thread.push(tokenStaleRow());
    if (state.server === "busy") thread.push(busyRow());
    const signIn = wantsSignIn(state);
    if (state.switched !== "") thread.push(element("li", "switched", state.switched));
    if (state.error !== null && state.server !== "unauthorized" && !(signIn && state.error.kind === "no-model")) thread.push(errorRow(state.error));
    if (signIn) thread.push(signInRow(state, handlers));
    if (state.attachOff) thread.push(attachOffRow());
    if (state.cancelled) thread.push(notice("Cancelled.", "notice-cancelled"));
    place(refs.thread, thread);
    const actions = document.createDocumentFragment();
    for (const row of state.actions) actions.append(actionRow(row, handlers));
    replaceChildren(refs.actions, actions);
    refs.actions.hidden = state.actions.length === 0;
    refs.actionsWrap.hidden = state.actions.length === 0;
    refs.count.textContent = state.actions.length === 0 ? "" : String(state.actions.length);
    renderChips(refs, attachments, handlers);
    const ready = state.server === "running";
    refs.send.disabled = !ready;
    refs.attach.disabled = !ready;
    const focused = document.activeElement;
    refs.stop.hidden = !state.inflight;
    refs.send.dataset.answering = String(state.inflight);
    if (state.inflight ? short && focused === refs.send : focused === refs.stop) refs.input.focus();
    refs.input.placeholder = state.inflight ? "Kumi is working…" : "Ask Kumi…";
  }

  // src/menu.ts
  var STEPS = { ArrowDown: "next", ArrowUp: "previous", Home: "first", End: "last" };
  var ModelMenu = class {
    constructor(refs, dispatch) {
      __publicField(this, "refs");
      __publicField(this, "dispatch");
      /** What was drawn last: the list is made again only when something in it changed, so a press on it lands. */
      __publicField(this, "drawn", []);
      __publicField(this, "open", false);
      __publicField(this, "at", null);
      this.refs = refs;
      this.dispatch = dispatch;
      const { button, box, find, list: list2, more } = refs;
      button.addEventListener("click", () => dispatch({ kind: this.open ? "menu-close" : "menu-open" }));
      more.addEventListener("click", () => dispatch({ kind: "menu-more" }));
      find.addEventListener("input", () => dispatch({ kind: "menu-find", find: find.value }));
      list2.addEventListener("keydown", (event) => this.key(event, true));
      find.addEventListener("keydown", (event) => this.key(event, false));
      more.addEventListener("keydown", (event) => {
        if (event.key === "Escape") this.key(event, false);
      });
      const elsewhere = (to) => {
        if (this.open && to !== null && !box.contains(to) && !button.contains(to)) dispatch({ kind: "menu-close" });
      };
      window.addEventListener("pointerdown", (event) => elsewhere(event.target));
      box.addEventListener("focusout", (event) => elsewhere(event.relatedTarget));
    }
    /** In the box, Home and End are the text's. */
    key(event, inList) {
      if (event.isComposing) return;
      const step = STEPS[event.key];
      if (event.key === "Escape") this.dispatch({ kind: "menu-close" });
      else if (event.key === "Enter") {
        if (!event.repeat && this.at !== null) this.dispatch({ kind: "choose", model: this.at });
      } else if (step !== void 0 && (inList || step === "next" || step === "previous")) this.dispatch({ kind: "menu-step", step });
      else return;
      event.preventDefault();
    }
    draw(state) {
      const what = [state.using, state.services, state.listed, state.menu, state.choosing, state.login, state.server];
      if (what.every((each, n) => each === this.drawn[n]) && this.drawn.length > 0) return;
      this.drawn = what;
      const { button, box, find, why, list: list2, more } = this.refs;
      const { menu } = state;
      this.drawButton(state);
      const [was, had] = [this.open, find.hidden];
      this.open = menu !== null;
      this.at = menu?.at ?? null;
      box.hidden = menu === null;
      if (menu === null) {
        const focused = document.activeElement;
        if (was && (focused === find || focused === list2 || focused === more)) button.focus();
        return;
      }
      box.setAttribute("aria-busy", String(state.choosing !== null));
      if (find.value !== menu.find) find.value = menu.find;
      find.hidden = !hasFind(state);
      why.hidden = menu.wrong === "";
      why.textContent = menu.wrong;
      const older = olderOnes(state);
      more.hidden = older === 0 || menu.find !== "";
      more.textContent = menu.all ? "Hide older models" : `Show ${older} older model${older === 1 ? "" : "s"}`;
      this.drawList(state);
      if (!was || had !== find.hidden) (find.hidden ? list2 : find).focus();
    }
    drawButton({ using, services, listed, server, menu }) {
      const { button } = this.refs;
      button.textContent = "";
      button.disabled = server !== "running";
      button.setAttribute("aria-expanded", String(menu !== null));
      if (using !== null) {
        const name = shortName(using);
        button.append(element("span", "model-service", using.service), element("span", "model-name", name));
        button.setAttribute("aria-label", `Model: ${using.service}, ${name}. Change it`);
        return;
      }
      const none = listed && services.length === 0;
      button.append(element("span", none ? "model-name model-none" : "model-name", none ? "Not signed in" : "Choose a model"));
      button.removeAttribute("aria-label");
    }
    drawList(state) {
      const { find, list: list2 } = this.refs;
      const { menu, listed, services, login } = state;
      list2.textContent = "";
      let at = null;
      let count = 0;
      const groups = shown(state);
      for (const { service, models } of groups) {
        const group = element("div", "models-group");
        const head = element("div", "models-service");
        head.id = `models-of-${count}`;
        head.append(element("b", void 0, service.name));
        group.setAttribute("role", "group");
        group.setAttribute("aria-labelledby", head.id);
        group.append(head, ...stateOf(service));
        for (const model of models) {
          const row = this.row(state, service, model);
          row.id = `model-${count}`;
          count += 1;
          if (model.id === menu?.at) at = row;
          group.append(row);
        }
        list2.append(group);
      }
      if (menu?.find.trim() !== "" && count === 0) list2.append(element("p", "models-note", "No model by that name."));
      else if (services.length === 0 && listed) list2.append(element("p", "models-note", "No AI service yet. To sign in, type this in a terminal:"), element("code", "command", login));
      else if (services.length === 0) list2.append(element("p", "models-note", "Looking for your models…"));
      for (const each of [list2, find]) {
        if (at === null) each.removeAttribute("aria-activedescendant");
        else each.setAttribute("aria-activedescendant", at.id);
      }
      at?.scrollIntoView({ block: "nearest" });
    }
    row({ using, menu, choosing }, service, model) {
      const inUse = model.id === using?.id;
      const row = element("div", "models-row");
      row.dataset.at = String(model.id === menu?.at);
      row.dataset.asked = String(model.id === choosing);
      row.setAttribute("role", "option");
      row.setAttribute("aria-selected", String(inUse));
      const tick = element("span", "models-tick", inUse ? "✓" : "");
      tick.setAttribute("aria-hidden", "true");
      row.append(tick, element("span", "models-name", shortName({ name: model.name, service: service.name })));
      if (model.detail !== void 0) row.append(element("span", "models-detail", model.detail));
      if (model.id === choosing) row.append(element("span", "models-now", "switching…"));
      else if (inUse) row.append(element("span", "models-now", "in use"));
      row.addEventListener("click", () => this.dispatch({ kind: "choose", model: model.id }));
      return row;
    }
  };
  function stateOf({ name, state, models, login }) {
    const note = (text) => element("p", "models-note", text);
    if (state === "reading") return [note("Asking for its models…")];
    if (state === "unread") return [note(`${name} couldn't be asked for its models. Open this list again to try again.`)];
    if (state === "listed") return models.length === 0 ? [note("It lists no models for this sign-in.")] : [];
    if (login === void 0) return [note(`${name} doesn't take the key Kumi has for it (apiKey in Kumi's settings.json).`)];
    return [note(`${name} doesn't take this sign-in any more. To sign in again, type this in a terminal:`), element("code", "command", login)];
  }

  // src/press.ts
  var TOGETHER_MS = 500;
  var PLACE_PX = 8;
  var SendOrStop = class {
    constructor() {
      __publicField(this, "last", null);
    }
    /**
     * Whether a click on one of them is a press of its own, rather than the rest of the double-click that pressed the other.
     * Only one click can be: the next is about what it lands on. From the keyboard (no count) each is its own.
     */
    pressed(on, { detail, clientX, clientY, timeStamp }) {
      const { last } = this;
      this.last = null;
      if (detail === 0) return true;
      if (last !== null && last.on !== on) {
        const near = Math.abs(clientX - last.clientX) <= PLACE_PX && Math.abs(clientY - last.clientY) <= PLACE_PX;
        if (near && (detail === 2 || timeStamp - last.timeStamp < TOGETHER_MS)) return false;
      }
      this.last = { on, detail, clientX, clientY, timeStamp };
      return true;
    }
    /** Something was typed or sent since: the next click is one of its own. */
    forget() {
      this.last = null;
    }
  };

  // src/return.ts
  var WayBack = class {
    constructor(around) {
      __publicField(this, "around");
      __publicField(this, "lost", false);
      __publicField(this, "leaving", () => void 0);
      this.around = around;
    }
    /** The server is gone. What the producer typed and didn't send is only here, so it is never left behind unasked. */
    gone() {
      if (!this.around.device) return;
      this.lost = true;
      if (this.around.unsent()) this.around.tell("unsent");
      else this.go();
    }
    /** The text box or the files changed: with nothing left to lose, the panel goes. */
    edited() {
      if (this.lost && !this.around.unsent()) this.go();
    }
    go() {
      this.lost = false;
      this.around.back();
      let away = false;
      this.leaving = () => away = true;
      this.around.later(() => {
        if (!away) this.around.tell("reload");
      });
    }
    /** Connected (again): there is nowhere to go. */
    here() {
      this.lost = false;
      this.leaving();
    }
  };

  // src/main.ts
  var MAX_FILES = 5;
  var MAX_BYTES = 8 * 1024 * 1024;
  var MOCK_MODELS = [
    { id: "anthropic/claude-sonnet-5-6", name: "Claude Sonnet 5.6" },
    { id: "anthropic/claude-sonnet-5-5", name: "Claude Sonnet 5.5", older: true }
  ];
  var mockUsing = (id) => ({ id, name: MOCK_MODELS.find((model) => model.id === id)?.name ?? id, service: "Anthropic" });
  var MOCK_SCRIPT = [
    {
      type: "ready",
      using: mockUsing("anthropic/claude-sonnet-5-6"),
      focus: { kind: "track", name: "Drum bus" },
      daemon: true
    },
    {
      type: "models",
      using: mockUsing("anthropic/claude-sonnet-5-6"),
      services: [{ id: "anthropic", name: "Anthropic", state: "listed", models: MOCK_MODELS }],
      done: true
    },
    { type: "text.delta", text: "Routing them now. " },
    { type: "text.delta", text: "Kick, Snare and Hats go to a new group track." },
    { type: "action.started", id: "a1", summary: "Add group track Drum Bus" },
    {
      type: "action.done",
      id: "a1",
      summary: "Added the group track Drum Bus",
      change: "c-17",
      undoable: true
    },
    { type: "turn.done", usage: { input: 1200, output: 80 } }
  ];
  var MOCK_REPLY = [
    { type: "text.delta", text: "Lifting the snare 1.5 dB and listening again." },
    { type: "action.started", id: "a2", summary: "Raise Snare by 1.5 dB" },
    {
      type: "action.done",
      id: "a2",
      summary: "Raised Snare by 1.5 dB",
      change: "c-18",
      undoable: true
    },
    { type: "turn.done", usage: { input: 900, output: 40 } }
  ];
  var LEAVING_MS = 1500;
  function byId(id) {
    const node = document.getElementById(id);
    if (node === null) throw new Error(`the panel's markup is missing #${id}`);
    return node;
  }
  function collectRefs() {
    return {
      focus: byId("focus"),
      server: byId("server"),
      serverLabel: byId("server-label"),
      thread: byId("thread"),
      actionsWrap: byId("actions-wrap"),
      actions: byId("actions"),
      input: byId("input"),
      send: byId("send"),
      stop: byId("stop"),
      attach: byId("attach"),
      files: byId("files"),
      chips: byId("chips"),
      count: byId("action-count")
    };
  }
  async function toAttachment(file) {
    const bytes = new Uint8Array(await file.arrayBuffer());
    let binary = "";
    const chunk = 32768;
    for (let offset = 0; offset < bytes.length; offset += chunk) {
      binary += String.fromCharCode(...bytes.subarray(offset, offset + chunk));
    }
    return { name: file.name, mime: file.type === "" ? "application/octet-stream" : file.type, dataBase64: btoa(binary) };
  }
  function chooseTransport() {
    const mode = new URLSearchParams(window.location.search).get("mock");
    const wanted = mode !== null && mode !== "0" && mode !== "false";
    if (wanted) {
      const fake = new FakeTransport();
      return { transport: fake, mock: fake };
    }
    return { transport: new WebSocketTransport(devicesKumi()), mock: null };
  }
  function boot() {
    const refs = collectRefs();
    const { transport, mock } = chooseTransport();
    const controller = createController(transport);
    let attachments = [];
    if (insideLive()) {
      refs.files.remove();
      holdBack();
    }
    const face = window.matchMedia(SHORT_FACE);
    const isShort = () => face.matches;
    const thread = stayAtNewest(refs.thread, () => true, () => refs.thread.scrollHeight);
    const actions = stayAtNewest(refs.actions, isShort, () => {
      const rows = refs.actions.children;
      const newest = rows[newestAction(controller.getState().actions)];
      return newest === void 0 ? 0 : newest.offsetTop - (rows[0]?.offsetTop ?? 0);
    });
    const menu = new ModelMenu(
      {
        button: byId("model"),
        box: byId("models"),
        find: byId("model-find"),
        why: byId("models-why"),
        list: byId("models-list"),
        more: byId("models-more")
      },
      (action) => {
        if (action.kind === "choose") thread.showAgain();
        controller.dispatch(action);
        if (mock !== null && action.kind === "choose") mock.emit({ type: "model", using: mockUsing(action.model) });
      }
    );
    let shownAction;
    let shownLink = "";
    const way = new WayBack({
      device: devicesKumi() !== null,
      unsent: () => refs.input.value.trim() !== "" || attachments.length > 0,
      // The device's page is this very file, which Kumi writes anew: read again, it waits for the next Kumi, or has it.
      back: () => window.location.reload(),
      later: (then) => setTimeout(then, LEAVING_MS),
      tell: (back) => controller.dispatch({ kind: "back", back })
    });
    const render = (state) => {
      renderPanel(refs, state, attachments, handlers, face.matches);
      menu.draw(state);
      const link2 = `${state.server} ${state.back ?? ""}`;
      if (link2 !== shownLink && state.server !== "running") thread.showAgain();
      else thread.show();
      shownLink = link2;
      const newest = state.actions[newestAction(state.actions)]?.id;
      if (newest === shownAction) actions.show();
      else actions.showAgain();
      shownAction = newest;
    };
    const fit = () => fitInput(refs.input, face.matches);
    const buttons = new SendOrStop();
    const putBack = ({ text, attachments: files }) => {
      refs.input.value = [text, refs.input.value].filter((each) => each.trim() !== "").join("\n\n");
      attachments = [...files, ...attachments.filter((each) => !files.some(({ name }) => name === each.name))];
      fit();
    };
    const submit = () => {
      const text = refs.input.value;
      if (text.trim() === "" && attachments.length === 0) return;
      if (controller.getState().server !== "running") return;
      thread.showAgain();
      controller.dispatch({ kind: "submit", text, attachments });
      refs.input.value = "";
      fit();
      attachments = [];
      if (controller.getState().menu !== null) return;
      if (mock !== null) mock.play(MOCK_REPLY, 700);
      refs.input.focus();
    };
    const handlers = {
      onSubmit: submit,
      onCancel: () => {
        controller.dispatch({ kind: "cancel" });
        if (mock !== null) mock.stop();
      },
      onUndo: (change2) => controller.dispatch({ kind: "undo", change: change2 }),
      onSignedIn: () => controller.dispatch({ kind: "signed-in" }),
      onAttach: () => {
        if (!insideLive()) {
          refs.files.click();
          return;
        }
        thread.showAgain();
        controller.dispatch({ kind: "attach-off" });
      },
      onFiles: (files) => {
        void (async () => {
          for (const file of [...files]) {
            if (attachments.length >= MAX_FILES) break;
            if (file.size > MAX_BYTES) {
              console.warn(`${file.name} is larger than ${MAX_BYTES} bytes and was left out`);
              continue;
            }
            if (attachments.some((attachment) => attachment.name === file.name)) continue;
            attachments = [...attachments, await toAttachment(file)];
          }
          refs.files.value = "";
          render(controller.getState());
          way.edited();
        })();
      },
      onRemoveAttachment: (name) => {
        attachments = attachments.filter((attachment) => attachment.name !== name);
        render(controller.getState());
        way.edited();
      },
      onBack: () => way.go()
    };
    refs.input.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" || event.shiftKey || event.isComposing) return;
      event.preventDefault();
      if (event.repeat) return;
      buttons.forget();
      submit();
    });
    refs.input.addEventListener("input", () => {
      buttons.forget();
      fit();
      way.edited();
    });
    face.addEventListener("change", () => {
      fit();
      render(controller.getState());
    });
    refs.attach.addEventListener("click", () => handlers.onAttach());
    refs.files.addEventListener("change", () => {
      if (refs.files.files !== null) handlers.onFiles(refs.files.files);
    });
    refs.send.addEventListener("click", (event) => {
      if (!buttons.pressed("send", event)) event.preventDefault();
    });
    refs.stop.addEventListener("click", (event) => {
      if (buttons.pressed("stop", event)) handlers.onCancel();
    });
    refs.input.form?.addEventListener("submit", (event) => {
      event.preventDefault();
      handlers.onSubmit();
    });
    let unsent = null;
    controller.subscribe((state) => {
      if (state.unsent !== unsent && state.unsent !== null) putBack(state.unsent);
      unsent = state.unsent;
    });
    let due = false;
    let cost = 0;
    const draw = () => {
      if (!due) return;
      due = false;
      const from = performance.now();
      render(controller.getState());
      cost = performance.now() - from;
    };
    controller.subscribe(() => {
      if (due) return;
      due = true;
      if (cost < 8) window.requestAnimationFrame(draw);
      else setTimeout(() => window.requestAnimationFrame(draw), cost * 2);
      setTimeout(draw, 250 + cost * 2);
    });
    let link = controller.getState().server;
    controller.subscribe(({ server }) => {
      if (server === link) return;
      link = server;
      if (server === "running") way.here();
      if (server === "not-running" || server === "unauthorized") way.gone();
    });
    render(controller.getState());
    if (mock !== null) {
      mock.openNow();
      mock.play(MOCK_SCRIPT, 420);
    }
  }
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", boot);
  } else {
    boot();
  }
})();
