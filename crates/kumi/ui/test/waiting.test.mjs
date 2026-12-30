// The device's page (src/serve/ui/waiting.html), whose script Kumi fills in while it serves the panel: what it does before
// it sends the token anywhere, that it goes on looking for as long as it takes, and that it never leaves for an address that
// ends with Kumi: a browser puts a page of its own there, and nothing of Kumi's runs on that.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";

const PAGE = readFileSync(new URL("../../src/serve/ui/waiting.html", import.meta.url), "utf8");
const SCRIPT = PAGE.match(/<script>([^]*?)<\/script>/)[1];
const KUMI = { seen: "http://127.0.0.1:1/here/name.svg", wide: 321, high: 45, busy: 5000, ws: "ws://127.0.0.1:1/ws?token=secret" };

/** The page read with "kumi" in it, up to its load event. */
function read(kumi, { framed = false } = {}) {
  const seen = { pictures: [], timers: [], reloads: 0, opened: 0, listeners: {}, state: null };
  const nodes = {
    "kumi-run": { textContent: JSON.stringify(kumi) },
    "kumi-panel": { content: "the panel" },
  };
  const page = {
    document: {
      documentElement: { className: "" },
      getElementById: (id) => nodes[id] ?? null,
      querySelector: () => ({ remove() {} }),
      body: {
        replaceChildren: (content) => {
          assert.equal(content, "the panel");
          seen.opened += 1;
        },
      },
    },
    history: { get state() { return seen.state; }, replaceState: (state) => (seen.state = state) },
    // It is read again, and goes nowhere: whatever is done to go anywhere else fails here.
    location: Object.freeze({ reload: () => (seen.reloads += 1) }),
    addEventListener: (type, listener) => (seen.listeners[type] = listener),
    setTimeout: (then, after, ...given) => seen.timers.push({ then: () => then(...given), after }),
    Image: class {
      constructor() {
        seen.pictures.push(this);
      }
    },
  };
  page.window = page;
  page.top = framed ? {} : page;
  assert.ok(PAGE.includes('<script type="application/json" id="kumi-run">null</script>'), "Kumi can still fill it in");
  runInNewContext(SCRIPT, page);
  seen.kumi = page.kumi;
  seen.listeners.load();
  seen.pass = (after) => {
    const due = seen.timers.filter((timer) => timer.after <= after);
    seen.timers = seen.timers.filter((timer) => timer.after > after);
    for (const timer of due) timer.then();
  };
  seen.pass(0);
  return seen;
}
const shows = (picture, naturalWidth, naturalHeight) => Object.assign(picture, { naturalWidth, naturalHeight }).onload();

test("with no Kumi it reads itself again, every two seconds", () => {
  const seen = read(null);
  assert.deepEqual([seen.pictures.length, seen.reloads], [0, 0]);
  seen.pass(1999);
  assert.equal(seen.reloads, 0);
  seen.pass(2000);
  assert.equal(seen.reloads, 1);
});

test("it opens the panel, on itself, once it has seen that run's own picture, and not before", () => {
  const seen = read(KUMI);
  assert.equal(seen.opened, 0, "it looks first");
  assert.match(seen.pictures[0].src, /^http:\/\/127\.0\.0\.1:1\/here\/name\.svg(\?\d+)?$/);
  assert.doesNotMatch(seen.pictures[0].src, /secret/);
  shows(seen.pictures[0], KUMI.wide, KUMI.high);
  assert.equal(seen.opened, 1);
  seen.pass(3000);
  assert.equal(seen.reloads, 0);
});

for (const [what, answer] of [
  ["another size of picture", (picture) => shows(picture, KUMI.wide, KUMI.high + 1)],
  ["another shape of picture", (picture) => shows(picture, KUMI.wide + 1, KUMI.high)],
  ["the picture every Kumi once showed", (picture) => shows(picture, 7, 11)],
  ["no picture", (picture) => picture.onerror()],
  ["nothing at all", () => {}],
]) {
  test("a program on that port that answers with " + what + " gets no token, and it keeps looking", () => {
    const seen = read(KUMI);
    answer(seen.pictures[0]);
    seen.pass(3000);
    seen.pass(3000);
    assert.equal(seen.opened, 0);
    assert.equal(seen.reloads, 1);
    // An answer that comes after it gave up changes nothing.
    shows(seen.pictures[0], KUMI.wide, KUMI.high);
    assert.equal(seen.opened, 0);
  });
}

test("inside another page it is nobody's panel: it looks for no Kumi, and has nothing to press", () => {
  const seen = read(KUMI, { framed: true });
  assert.equal(seen.pictures.length, 0);
  assert.equal(seen.opened, 0);
  assert.equal(seen.kumi, null, "nor is there anything to connect with");
  for (let turn = 0; turn < 3; turn += 1) seen.pass(3000);
  assert.deepEqual([seen.pictures.length, seen.opened, seen.timers.length], [0, 0, 0]);
});

test("it opens the panel as well where another has it: the panel says so, and waits", () => {
  const seen = read(KUMI);
  shows(seen.pictures[0], KUMI.wide, KUMI.busy);
  assert.equal(seen.opened, 1);
});

test("the panel looks for Kumi the same way, each time anew", () => {
  const seen = read(KUMI);
  shows(seen.pictures[0], KUMI.wide, KUMI.high);
  const said = [];
  for (const answer of [
    (picture) => shows(picture, KUMI.wide, KUMI.high),
    (picture) => shows(picture, KUMI.wide, KUMI.busy),
    (picture) => picture.onerror(),
  ]) {
    seen.kumi.look((what) => said.push(what));
    answer(seen.pictures.at(-1));
  }
  seen.kumi.look((what) => said.push(what));
  seen.pass(3000);
  assert.deepEqual(said, ["free", "busy", "gone", "gone"]);
  assert.equal(new Set(seen.pictures.map((picture) => picture.src)).size, 5, "a browser shows a picture it has again without asking");
});

test("the page with the panel in it runs its own two scripts and no other, and reaches this computer alone", () => {
  const built = readFileSync(new URL("../dist/device.html", import.meta.url), "utf8");
  const policy = built.match(/http-equiv="Content-Security-Policy" content="([^"]*)"/)[1];
  const scripts = [...built.matchAll(/<script>([^]*?)<\/script>/g)].map(([, script]) => script);
  assert.equal(scripts.length, 2);
  assert.equal(scripts[1], readFileSync(new URL("../dist/assets/app.js", import.meta.url), "utf8"));
  const allowed = scripts.map((script) => "'sha256-" + createHash("sha256").update(script).digest("base64") + "'");
  assert.ok(policy.includes("script-src " + allowed.join(" ") + ";"), policy);
  assert.ok(policy.includes("default-src 'none'") && policy.includes("connect-src ws://127.0.0.1:__PORT__;"), policy);
  assert.ok(policy.includes("img-src http://127.0.0.1:__PORT__ data:"), policy);
  assert.equal(built.split("__PORT__").length, 3, "only there: a script that changed would not run");
  assert.doesNotMatch(built.replace(scripts[0], "").replace(scripts[1], ""), / src=| href=/, "it fetches nothing");
});

test("a browser that brings it back as it was left reads it again", () => {
  const seen = read(null);
  seen.listeners.pageshow({ persisted: false });
  assert.equal(seen.reloads, 0);
  seen.listeners.pageshow({ persisted: true });
  assert.equal(seen.reloads, 1);
});
