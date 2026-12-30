// The panel's page made of plain objects, for main.ts and render.ts to run in with no browser: elements, events, focus,
// and a server's frames. Nothing is laid out: a test says how tall a box is, and resizing it tells who watches it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

/** What can stand in another's place on the page. */
class Item {
  /** How often it was taken from one place to another: a browser forgets what it was scrolled to. */
  moved = 0;
  remove() {
    const { children } = this.parent;
    children.splice(children.indexOf(this), 1);
    this.parent = undefined;
  }
  replaceWith(next) {
    this.parent.insertBefore(next, this);
    this.remove();
  }
}

export class Text extends Item {
  constructor(data) {
    super();
    Object.assign(this, { tag: "#text", data, children: [] });
  }
  get textContent() {
    return this.data;
  }
  appendData(more) {
    this.data += more;
  }
}

export class Element extends Item {
  constructor(tag) {
    super();
    Object.assign(this, { tag, children: [], dataset: {}, style: { height: "" }, listeners: {}, attributes: {}, text: "" });
    Object.assign(this, { hidden: false, disabled: false, value: "", className: "", top: 0 });
    Object.assign(this, { scrollHeight: 0, clientHeight: 0, offsetHeight: 0 });
  }
  get textContent() {
    return this.children.length > 0 ? this.children.map((child) => child.textContent).join("") : this.text;
  }
  set textContent(text) {
    this.children = [];
    this.text = text;
  }
  get scrollTop() {
    return this.top;
  }
  set scrollTop(top) {
    this.top = Math.max(0, Math.min(top, this.scrollHeight - this.clientHeight));
  }
  /** Rows are 30px tall, one under the other. */
  get offsetTop() {
    return 30 * (this.parent?.children.indexOf(this) ?? 0);
  }
  get childNodes() {
    return this.children;
  }
  get lastChild() {
    return this.children.at(-1) ?? null;
  }
  appendChild(node) {
    this.insertBefore(node, null);
  }
  insertBefore(node, before) {
    if (node.parent !== undefined) {
      node.remove();
      node.moved += 1;
    }
    this.children.splice(before === null ? this.children.length : this.children.indexOf(before), 0, node);
    node.parent = this;
  }
  append(...nodes) {
    for (const node of nodes) {
      if (node.tag === "fragment") {
        this.append(...node.children);
      } else {
        node.parent = this;
        this.children.push(node);
      }
    }
  }
  setAttribute(name, value) {
    this.attributes[name] = value;
  }
  removeAttribute(name) {
    delete this.attributes[name];
  }
  contains(node) {
    for (let each = node; each != null; each = each.parent) if (each === this) return true;
    return false;
  }
  scrollIntoView() {}
  addEventListener(type, listener) {
    (this.listeners[type] ??= []).push(listener);
  }
  /** What a browser would tell the page. */
  hear(type, event = {}) {
    for (const listener of this.listeners[type] ?? []) listener({ preventDefault() {}, ...event });
  }
  click() {
    if (!this.disabled) this.hear("click");
  }
  focus() {
    document.activeElement = this;
  }
}

let opened = 0;

/**
 * The panel on a face that is `short` or not, connected unless `health`, what its server says of itself (null: nobody is
 * there), says it's busy. In the `device` it is a file, given what Kumi writes in it and a way to look for that Kumi: it can ask a
 * server nothing else. `max` is what Max gives a page in its own browser.
 */
export async function openPage(short, health = () => ({ ok: true }), device = false, max) {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const byId = new Map([...html.matchAll(/<(\w+)[^>]*?\sid="([\w-]+)"/g)].map(([, tag, id]) => [id, new Element(tag)]));
  const get = (id) => byId.get(id) ?? null;
  new Element("body").append(...byId.values());
  get("models")?.append(get("model-find"), get("models-why"), get("models-list"), get("models-more"));
  get("input").form = get("composer");

  const face = { matches: short, change: [], addEventListener: (_type, listener) => face.change.push(listener) };
  const watchers = [];
  const edge = new Element("window");
  const sent = [];
  let socket;
  Object.assign(globalThis, {
    HTMLElement: Element,
    document: {
      readyState: "complete",
      activeElement: null,
      getElementById: get,
      createElement: (tag) => new Element(tag),
      createTextNode: (text) => new Text(text),
      createDocumentFragment: () => new Element("fragment"),
    },
    window: {
      addEventListener: (type, listener) => edge.addEventListener(type, listener),
      location: {
        ...{ search: "", reloads: 0, reload: () => (window.location.reloads += 1) },
        ...(device ? { protocol: "file:", host: "", origin: "null" } : { protocol: "http:", host: "127.0.0.1:1", origin: "http://127.0.0.1:1" }),
      },
      ...(device ? { kumi: { ws: "ws://127.0.0.1:1/ws?token=secret", look: (then) => then(health() === null ? "gone" : health().busy === true ? "busy" : "free") } } : {}),
      matchMedia: () => face,
      // A frame at once: what a browser puts off to the next one, nobody here waits for.
      requestAnimationFrame: (draw) => draw(),
      ...(max === undefined ? {} : { max }),
    },
    fetch: async () => {
      assert.equal(device, false, "a file is told nothing by a server");
      const said = health();
      if (said === null) throw new TypeError("nobody is there");
      return { ok: true, status: 200, json: async () => said };
    },
    ResizeObserver: class {
      constructor(listener) {
        this.listener = listener;
      }
      observe(box) {
        watchers.push([box, this.listener]);
      }
    },
    WebSocket: class extends Element {
      static OPEN = 1;
      readyState = 1;
      constructor(address) {
        super("socket");
        assert.equal(address, device ? "ws://127.0.0.1:1/ws?token=secret" : "ws://127.0.0.1:1/ws");
        socket = this;
      }
      send(frame) {
        sent.push(JSON.parse(frame));
      }
    },
  });

  opened += 1;
  await import(`../src/main.ts?page=${opened}`);
  if (health().busy !== true) {
    while (socket === undefined) await new Promise((resolve) => setImmediate(resolve));
    socket.hear("open");
  }

  return {
    get,
    sent,
    tell: (frame) => socket.hear("message", { data: JSON.stringify(frame) }),
    /** Gives a box its size, as a layout would. */
    resize(id, sizes) {
      Object.assign(get(id), sizes);
      get(id).scrollTop = get(id).top;
      for (const [box, listener] of watchers) if (box === get(id)) listener();
    },
    /** The window's edge is dragged. */
    drag: () => edge.hear("resize"),
    /** Something the window hears; whether the panel held back what a browser would do then. */
    held(type, event = {}) {
      let held = false;
      edge.hear(type, { ...event, preventDefault: () => (held = true) });
      return held;
    },
    /** Something the window hears. */
    heard: (type, event = {}) => edge.hear(type, event),
    /** The server goes, and its socket with it. */
    drop: () => socket.hear("close"),
    turn(isShort) {
      face.matches = isShort;
      for (const listener of face.change) listener();
    },
  };
}
