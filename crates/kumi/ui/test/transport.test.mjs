// The panel's own way to its server, against a server made of stubs: what /health answers, what the upgrade does, and a
// clock the test turns. What a browser does with the real one is checked in a browser.
import assert from "node:assert/strict";
import test from "node:test";

import { WebSocketTransport } from "../src/transport.ts";

/** A server the test scripts: `health` answers each probe, `sockets` are the upgrades asked for, newest last. */
function link(t, health = () => reply(200, { ok: true })) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const server = { health, sockets: [], probes: 0 };
  class Socket extends EventTarget {
    static OPEN = 1;
    readyState = 0;
    constructor(url) {
      super();
      this.url = url;
      server.sockets.push(this);
    }
    open() {
      this.readyState = 1;
      this.dispatchEvent(new Event("open"));
    }
    close() {
      this.readyState = 3;
      this.dispatchEvent(new Event("close"));
    }
  }
  const before = { window: globalThis.window, fetch: globalThis.fetch, WebSocket: globalThis.WebSocket };
  globalThis.window = { location: { protocol: "http:", host: "127.0.0.1:4000", origin: "http://127.0.0.1:4000" } };
  globalThis.fetch = async (_url, init) => {
    server.probes += 1;
    return server.health(init);
  };
  globalThis.WebSocket = Socket;
  t.after(() => Object.assign(globalThis, before));

  const heard = [];
  const transport = new WebSocketTransport();
  transport.open({ onOpen: () => heard.push("open"), onClose: (reason) => heard.push(reason), onMessage: () => undefined });
  return { server, heard, transport, tick: (ms) => t.mock.timers.tick(ms) };
}

function reply(status, body) {
  return { status, ok: status === 200, json: async () => body };
}

/** The answer while another panel holds the session. */
const busy = () => reply(200, { ok: true, busy: true });

/** No server there. */
const gone = () => Promise.reject(new TypeError("refused"));

/** Lets every promise already under way finish; the timers are the test's own. */
const settle = () => new Promise((done) => setImmediate(done));

/** Turns the clock on a second at a time, letting what each second started finish. */
async function turns(tick, seconds) {
  for (let second = 0; second < seconds; second += 1) {
    await settle();
    tick(1000);
  }
  await settle();
}

test("a panel open somewhere else is waited for, and this one connects once it's gone", async (t) => {
  const { server, heard, tick } = link(t, busy);
  await turns(tick, 1);
  assert.deepEqual(heard, ["busy"], "it says why it isn't connected");
  assert.equal(server.sockets.length, 0, "and doesn't ask for a session it can't have");

  tick(3000);
  await settle();
  assert.ok(server.probes > 1, "it asks again by itself");
  assert.deepEqual(heard, ["busy"], "and says it once");

  server.health = () => reply(200, { ok: true });
  tick(3000);
  await settle();
  server.sockets.at(-1).open();
  assert.deepEqual(heard, ["busy", "open"]);
});

test("a session taken between the probe and the upgrade is still a panel open somewhere else", async (t) => {
  const { server, heard, tick } = link(t);
  await settle();
  server.health = busy;
  server.sockets[0].close();
  await turns(tick, 1);
  assert.deepEqual(heard, ["busy"], "never that the server isn't running: it answered");
});

test("losing the session to a third panel, time after time, is still a panel open somewhere else", async (t) => {
  const { server, heard, tick } = link(t, busy);
  await settle();
  for (let round = 0; round < 6; round += 1) {
    server.health = () => reply(200, { ok: true });
    tick(3000);
    await settle();
    server.health = busy;
    server.sockets.at(-1).close();
    await settle();
  }
  assert.equal(server.sockets.length, 6, "it tried each time the session was free");
  assert.deepEqual(heard, ["busy"]);
});

test("an upgrade that fails for no reason the server gives is tried again before it's called down", async (t) => {
  const { server, heard, tick } = link(t);
  await settle();
  for (let tries = 0; heard.length === 0 && tries < 20; tries += 1) {
    server.sockets.at(-1).close();
    await settle();
    tick(3000);
    await settle();
  }
  assert.ok(server.sockets.length > 1, "it was tried again");
  assert.deepEqual(heard, ["not-running"], "and not for ever");
});

test("a server that goes while another panel is waited for is a server that isn't running", async (t) => {
  const { server, heard, tick } = link(t, busy);
  await turns(tick, 1);
  server.health = gone;
  await turns(tick, 10);
  assert.deepEqual(heard, ["busy", "not-running"]);
});

test("a link that drops is looked for at the same address for a moment, and goes on where it was", async (t) => {
  const { server, heard, tick } = link(t);
  await settle();
  server.sockets[0].open();
  server.health = gone;
  server.sockets[0].close();
  await settle();
  assert.deepEqual(heard, ["open", "lost"], "it is a dropped link, not yet a server that isn't running");
  server.health = () => reply(200, { ok: true });
  await turns(tick, 1);
  assert.equal(server.sockets.length, 2, "a new session is asked for");
  server.sockets[1].open();
  assert.deepEqual(heard, ["open", "lost", "open"]);
});

test("a panel that finds its own last session still being let go doesn't say another is open", async (t) => {
  const { server, heard, tick } = link(t);
  await settle();
  server.sockets[0].open();
  server.health = busy;
  server.sockets[0].close();
  await settle();
  server.health = () => reply(200, { ok: true });
  await turns(tick, 1);
  server.sockets.at(-1).open();
  assert.deepEqual(heard, ["open", "lost", "open"]);
});

test("a link that doesn't come back is a server that isn't running, and nobody asks for ever", async (t) => {
  const { server, heard, tick } = link(t);
  await settle();
  server.sockets[0].open();
  server.health = gone;
  server.sockets[0].close();
  await turns(tick, 20);
  assert.deepEqual(heard, ["open", "lost", "not-running"]);
  const { probes } = server;
  await turns(tick, 20);
  assert.equal(server.probes, probes);
});

test("another program on the port of a Kumi that ended is not a Kumi", async (t) => {
  const { server, heard, tick } = link(t, () => ({ status: 200, ok: true, json: async () => JSON.parse("<html>") }));
  await turns(tick, 20);
  assert.equal(server.sockets.length, 0, "it is asked for no session");
  assert.deepEqual(heard, ["not-running"]);
});

test("a server that takes the question and never answers is one that isn't there", async (t) => {
  const never = (init) => new Promise((_, no) => init?.signal?.addEventListener("abort", () => no(new Error("aborted"))));
  const { heard, tick } = link(t, never);
  await turns(tick, 30);
  assert.deepEqual(heard, ["not-running"]);
});

test("a panel that is closed stops asking", async (t) => {
  const { server, transport, tick } = link(t, busy);
  await settle();
  transport.close();
  const { probes } = server;
  tick(60_000);
  await settle();
  assert.equal(server.probes, probes);
});
