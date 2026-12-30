// The panel's state machine, driven through a FakeTransport: no socket, no browser, no network.
// Each test is one promise the panel makes to a producer.
import assert from "node:assert/strict";
import test from "node:test";

import { createController, initialState, isEmptyThread, reduce, START_COMMAND } from "../src/state.ts";
import { FakeTransport, parseServerMessage } from "../src/transport.ts";
import { openPage } from "./page.mjs";

/** A panel with a fake link, not yet open. */
function panel() {
  const transport = new FakeTransport();
  return { transport, controller: createController(transport) };
}

/** A panel whose link answered the upgrade, as a running server would. */
function opened() {
  const { transport, controller } = panel();
  transport.openNow();
  return { transport, controller };
}

test("deltas accumulate into one answer, and the end of the turn keeps it", () => {
  const { transport, controller } = opened();

  transport.emit({ type: "text.delta", text: "Routing " });
  transport.emit({ type: "text.delta", text: "them now." });

  assert.equal(controller.getState().streaming, "Routing them now.");
  assert.equal(controller.getState().inflight, true);

  transport.emit({ type: "turn.done", usage: { input: 1200, output: 80 } });

  const state = controller.getState();
  assert.equal(state.streaming, null);
  assert.equal(state.inflight, false);
  assert.equal(state.thread.length, 1);
  assert.deepEqual(state.thread[0].role, "kumi");
  assert.equal(state.thread[0].text, "Routing them now.");
});

test("action.started then action.done are one row, carrying its undoable flag and change id", () => {
  const { transport, controller } = opened();

  transport.emit({ type: "action.started", id: "a1", summary: "Add group track Drum Bus" });
  assert.equal(controller.getState().actions.length, 1);
  assert.equal(controller.getState().actions[0].status, "running");
  assert.equal(controller.getState().actions[0].undoable, false);

  transport.emit({
    type: "action.done",
    id: "a1",
    summary: "Added the group track Drum Bus",
    change: "c-17",
    undoable: true,
  });

  const actions = controller.getState().actions;
  assert.equal(actions.length, 1, "one action is one row for its whole life");
  assert.equal(actions[0].status, "done");
  assert.equal(actions[0].summary, "Added the group track Drum Bus");
  assert.equal(actions[0].undoable, true);
  assert.equal(actions[0].change, "c-17");
});

test("an action that cannot be undone never invents a change id", () => {
  const { transport, controller } = opened();

  transport.emit({
    type: "action.done",
    id: "a2",
    summary: "Rendered the mixdown",
    undoable: false,
  });

  const row = controller.getState().actions[0];
  assert.equal(row.undoable, false);
  assert.equal(row.change, null);
});

test("pressing Undo sends the change id the action row holds", () => {
  const { transport, controller } = opened();

  transport.emit({ type: "action.started", id: "a1", summary: "Add group track Drum Bus" });
  transport.emit({
    type: "action.done",
    id: "a1",
    summary: "Added the group track Drum Bus",
    change: "c-17",
    undoable: true,
  });

  // What the row's Undo button does: state.ts takes the change id it was given.
  controller.dispatch({ kind: "undo", change: "c-17" });

  assert.deepEqual(transport.lastSent(), { type: "undo", change: "c-17" });
  assert.equal(controller.getState().actions[0].undoing, true, "a pressed Undo cannot be pressed twice");
});

test("a refusal while an answer is under way leaves that answer, and its Stop, as they are", () => {
  const { transport, controller } = opened();

  controller.dispatch({ kind: "submit", text: "Add a drum bus", attachments: [] });
  transport.emit({ type: "text.delta", text: "Adding " });
  controller.dispatch({ kind: "submit", text: "And a reverb", attachments: [] });
  transport.emit({ type: "error", kind: "internal", message: "Session is busy; cancel first" });

  assert.equal(controller.getState().error.message, "Session is busy; cancel first");
  assert.equal(controller.getState().inflight, true, "only the server's turn.done says an answer ended");

  transport.emit({ type: "text.delta", text: "the bus." });
  assert.equal(controller.getState().streaming, "the bus.");
  transport.emit({ type: "turn.done" });
  assert.equal(controller.getState().inflight, false);
  assert.deepEqual(
    controller.getState().thread.map((row) => row.text),
    ["Add a drum bus", "Adding ", "And a reverb", "the bus."],
    "nothing Kumi had said is lost",
  );
});

test("an undo that is refused can be pressed again, and shows no Stop", () => {
  const { transport, controller } = opened();

  transport.emit({ type: "action.done", id: "a1", summary: "Added Drum Bus", change: "c-17", undoable: true });
  controller.dispatch({ kind: "undo", change: "c-17" });
  transport.emit({ type: "error", kind: "internal", message: "Session is busy; cancel first" });

  assert.equal(controller.getState().actions[0].undoing, false);
  assert.equal(controller.getState().inflight, false);
});

test("a prompt with no link to carry it is not sent, and nothing waits for its answer", () => {
  const { transport, controller } = panel();

  controller.dispatch({ kind: "submit", text: "Add a drum bus", attachments: [] });

  assert.deepEqual(transport.sent, []);
  assert.equal(controller.getState().inflight, false);
  assert.equal(controller.getState().thread.length, 0);
});

test("an error sets an error state with its kind, and the turn's end behind it ends the turn in flight", () => {
  const { transport, controller } = opened();

  transport.emit({ type: "text.delta", text: "Routing " });
  assert.equal(controller.getState().inflight, true);

  transport.emit({ type: "error", kind: "network", message: "The DAW bridge stopped answering." });
  transport.emit({ type: "turn.done" });

  const state = controller.getState();
  assert.deepEqual(state.error, { kind: "network", message: "The DAW bridge stopped answering." });
  assert.equal(state.inflight, false);
  assert.equal(state.thread.at(-1).text, "Routing ", "the half answer is kept, not thrown away");
});

test("cancel clears the in-flight state, tells the server, and says so", () => {
  const { transport, controller } = opened();

  transport.emit({ type: "text.delta", text: "Lifting the snare" });
  transport.emit({ type: "action.started", id: "a2", summary: "Raise Snare by 1.5 dB" });
  assert.equal(controller.getState().inflight, true);

  controller.dispatch({ kind: "cancel" });

  const state = controller.getState();
  assert.deepEqual(transport.lastSent(), { type: "cancel" });
  assert.equal(state.inflight, false);
  assert.equal(state.streaming, null);
  assert.equal(state.cancelled, true);
  assert.equal(state.actions[0].status, "cancelled");
});

test("a history message renders rows, each with its own undoable flag", () => {
  const { transport, controller } = opened();

  transport.emit({
    type: "history",
    rows: [
      {
        id: "c-17",
        summary: "Added the group track Drum Bus",
        undoable: true,
        at: "2026-12-27T01:02:03Z",
      },
      { id: "c-18", summary: "Rendered the mixdown", undoable: false, at: "2026-12-27T01:03:00Z" },
    ],
  });

  const actions = controller.getState().actions;
  assert.equal(actions.length, 2);
  assert.equal(actions[0].summary, "Added the group track Drum Bus");
  assert.equal(actions[0].undoable, true);
  assert.equal(actions[0].change, "c-17");
  assert.equal(actions[0].at, "2026-12-27T01:02:03Z");
  assert.equal(actions[1].undoable, false);
  assert.equal(actions[1].change, null);
});

test("a server that isn't running is its own state, and names the command that starts it", () => {
  const { transport, controller } = panel();
  transport.fail("not-running");

  const state = controller.getState();
  assert.equal(state.server, "not-running");
  assert.equal(state.error, null, "a server that never started is not an error to shout about");
  assert.equal(START_COMMAND, "kumi --panel");
});

test("a panel open somewhere else is its own state, neither an error nor a server that isn't running", () => {
  const { transport, controller } = panel();
  transport.fail("busy");

  const state = controller.getState();
  assert.equal(state.server, "busy");
  assert.equal(state.error, null);
  assert.equal(isEmptyThread(state), false, "the thread says it instead of asking for a change");

  transport.openNow();
  assert.equal(controller.getState().server, "running", "and it is over once this panel is let in");
});

test("what the panel says then is what to close, not what to start", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const page = await openPage(true, () => ({ ok: true, busy: true }));
  const words = page.get("thread");
  for (let turn = 0; turn < 20; turn += 1) {
    await new Promise((resolve) => setImmediate(resolve));
    t.mock.timers.tick(100);
  }
  assert.match(words.textContent, /panel is already open/);
  assert.equal(page.get("server-label").textContent, "open elsewhere");
  assert.ok(!words.textContent.includes(START_COMMAND) && !words.textContent.includes("isn't running"), words.textContent);
});

test("a stale token is told apart from a server that isn't there", () => {
  const { transport, controller } = panel();
  transport.fail("unauthorized");

  const state = controller.getState();
  assert.equal(state.server, "unauthorized");
  assert.equal(state.error?.kind, "auth");
});

test("a dropped link is a network error, not a quiet stop", () => {
  const { transport, controller } = opened();
  controller.dispatch({ kind: "submit", text: "Add a drum bus", attachments: [] });
  transport.fail("lost");

  const state = controller.getState();
  assert.equal(state.inflight, false, "no answer comes over a link that is gone");
  assert.equal(state.server, "lost");
  assert.equal(state.error?.kind, "network");
});

test("an open link asks for history and models", () => {
  const { transport } = opened();

  assert.deepEqual(transport.sent, [
    { type: "history", limit: 20 },
    { type: "models" },
  ]);
});

test("submitting sends one prompt, carries attachments, and puts what you said in the thread", () => {
  const { transport, controller } = opened();

  controller.dispatch({
    kind: "submit",
    text: "  add a drum bus and route Kick, Snare and Hats to it  ",
    attachments: [{ name: "ref.png", mime: "image/png", dataBase64: "AAAA" }],
  });

  assert.deepEqual(transport.lastSent(), {
    type: "prompt",
    text: "add a drum bus and route Kick, Snare and Hats to it",
    attachments: [{ name: "ref.png", mime: "image/png", dataBase64: "AAAA" }],
  });
  const state = controller.getState();
  assert.deepEqual(state.thread[0], {
    id: "t1",
    role: "you",
    text: "add a drum bus and route Kick, Snare and Hats to it",
  });
  assert.equal(state.inflight, true);
});

test("an empty submit sends nothing at all", () => {
  const { transport, controller } = opened();
  const before = transport.sent.length;

  controller.dispatch({ kind: "submit", text: "   ", attachments: [] });

  assert.equal(transport.sent.length, before);
  assert.equal(controller.getState().thread.length, 0);
});

test("the thread has an empty state until something happens in it", () => {
  const state = initialState();
  assert.equal(isEmptyThread(state), true);
  assert.equal(isEmptyThread({ ...state, server: "not-running" }), false);

  const open = reduce(state, { kind: "open" });
  assert.equal(isEmptyThread(open.state), true);
  assert.equal(isEmptyThread({ ...open.state, streaming: "hi" }), false);
});

test("ready names the model and the focus the header shows", () => {
  const { transport, controller } = opened();

  transport.emit({
    type: "ready",
    model: "anthropic/claude-sonnet-5-6",
    using: { id: "anthropic/claude-sonnet-5-6", name: "Claude Sonnet 5.6", service: "Claude" },
    focus: { kind: "track", name: "Drum bus" },
    daemon: true,
  });

  const state = controller.getState();
  assert.equal(state.server, "running");
  assert.equal(state.using.name, "Claude Sonnet 5.6");
  assert.deepEqual(state.focus, { kind: "track", name: "Drum bus" });
});

test("what starts Kumi again is what the Kumi that was there said", () => {
  const { transport, controller } = opened();
  assert.equal(controller.getState().start, START_COMMAND, "until one has said so");
  transport.emit({ type: "ready", model: "m", start: "'/My Music/kumi' --panel" });
  transport.emit({ type: "ready", model: "m" });
  transport.fail("not-running");
  assert.equal(controller.getState().start, "'/My Music/kumi' --panel");
});

test("a frame that isn't a message this panel knows is ignored, not fatal", () => {
  assert.equal(parseServerMessage("not json"), null);
  assert.equal(parseServerMessage("{}"), null);
  assert.equal(parseServerMessage("[1,2]"), null);
  assert.deepEqual(parseServerMessage('{"type":"turn.done"}'), { type: "turn.done" });
});
