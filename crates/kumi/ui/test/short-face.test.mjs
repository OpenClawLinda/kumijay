// The panel on a face as short as a device's in Live (169px): what it does there, on a page of plain objects (page.mjs),
// and what its stylesheet asks for. Where things land takes a real browser's rectangles, which nothing here measures.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { fitInput, newestAction, SHORT_FACE } from "../src/face.ts";
import { createController } from "../src/state.ts";
import { FakeTransport } from "../src/transport.ts";
import { openPage } from "./page.mjs";

const css = readFileSync(new URL("../style.css", import.meta.url), "utf8").replace(/\/\*[^]*?\*\//g, "");
const [everywhere, shortFace = ""] = css.split(`@media ${SHORT_FACE}`);

/** What a part of the stylesheet says of one selector, as { property: value }. */
function rule(part, selector) {
  const rules = [...part.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(([, names]) => names.split(",").some((name) => name.trim() === selector));
  const lines = rules.flatMap(([, , body]) => body.split(";")).filter((line) => line.includes(":"));
  return Object.fromEntries(lines.map((line) => [line.slice(0, line.indexOf(":")).trim(), line.slice(line.indexOf(":") + 1).trim()]));
}
const px = (value) => Number(/(\d+)px/.exec(value ?? "")?.[1] ?? NaN);

test("every face too short for the tall layout gets the short one, narrow or wide", () => {
  const tall = px(rule(everywhere, ".panel")["min-height"]);
  assert.ok(tall > 169, "the tall layout doesn't fit a device in Live");
  assert.equal(SHORT_FACE, `(max-height: ${tall - 1}px)`, "the script's short face begins where the tall layout stops fitting");

  assert.match(everywhere, /@media \(min-width: 560px\)/, "the short layout comes after the wide one, so it wins on a wide device");
  assert.equal(rule(shortFace, ".panel")["min-height"], "0", "and it lets the panel be as short as its face");
});

test("the newest action is this session's last, or the first of the history before there is one", () => {
  const transport = new FakeTransport();
  const controller = createController(transport);
  transport.openNow();
  assert.equal(newestAction(controller.getState().actions), -1);

  // The server gives the history newest first; what Kumi does from then on is added at the end.
  transport.emit({
    type: "history",
    rows: [
      { id: "c-2", summary: "Later", undoable: true, at: "2026-12-28T10:05:00Z" },
      { id: "c-1", summary: "Earlier", undoable: true, at: "2026-12-28T10:00:00Z" },
    ],
  });
  assert.equal(newestAction(controller.getState().actions), 0);

  transport.emit({ type: "action.started", id: "a1", summary: "Add group track Drum Bus" });
  assert.equal(newestAction(controller.getState().actions), 2);
});

test("the text box is as tall as its text on a short face, and the stylesheet's on a tall one", () => {
  // A box with 1px borders whose text needs 42px.
  const input = { style: { height: "" }, scrollHeight: 42, offsetHeight: 29, clientHeight: 27 };
  fitInput(input, true);
  assert.equal(input.style.height, "44px");
  fitInput(input, false);
  assert.equal(input.style.height, "");
});

test("all a short face has to hold adds up to less than a device's 169px, with two lines of the thread among it", () => {
  const line = 13 * 1.45;
  const [, thread] = /^auto minmax\((\d+)px, 1fr\) auto auto$/.exec(rule(shortFace, ".panel")["grid-template-rows"]) ?? [];
  // Under its last line a thread has its own padding, and its bubble's padding and border.
  const under = px(rule(shortFace, ".thread").padding) + px(rule(shortFace, ".bubble").padding) + 1;
  assert.ok(Number(thread) >= 2 * line + under - 0.5, `the thread keeps ${thread}px`);

  const head = 2 * px(rule(shortFace, ".head").padding) + line + 1;
  const actions = px(rule(shortFace, ".actions-wrap")["min-height"]);
  const edges = 2 * px(rule(shortFace, ".composer").padding) + 1;
  const input = rule(shortFace, "#input");
  const drafting = edges + px(input["max-height"]);
  // A row of file names is as tall as their 11px text, its padding and border, and the gap under it.
  const chips = 11 * 1.45 + 2 * px(rule(shortFace, ".chip").padding) + 2 + px(rule(shortFace, ".composer").gap);
  const attaching = edges + chips + px(rule(shortFace, '.chips:not([data-empty="true"]) ~ #input')["max-height"]);
  for (const [what, composer] of Object.entries({ drafting, attaching })) {
    const all = head + Number(thread) + actions + composer;
    assert.ok(all <= 169, `${what}: ${all}px`);
  }
});

test("a short face leaves out what does nothing yet, and shows one of Send and Stop", () => {
  for (const name of [".actions-head", "#mic", '#send[data-answering="true"]']) {
    assert.equal(rule(shortFace, name).display, "none", name);
  }
  assert.match(rule(shortFace, ".composer")["grid-template-columns"] ?? "", /^minmax\(0, 1fr\) auto$/, "the composer is one row");
});

test("no text is wide enough to push the panel past its window", () => {
  // A grid's own column is as wide as its longest line of text; this one is as wide as the window.
  for (const name of [".panel", ".composer"]) assert.equal(rule(everywhere, name)["grid-template-columns"], "minmax(0, 1fr)", name);
});

test("the file box behind Attach isn't a stop of its own for the keyboard", async () => {
  const files = /<input[^>]*id="files"[^>]*>/.exec(readFileSync(new URL("../index.html", import.meta.url), "utf8"))[0];
  assert.match(files, /\shidden\s/);

  const page = await openPage(true);
  let asked = 0;
  page.get("files").addEventListener("click", () => (asked += 1));
  page.get("attach").click();
  assert.equal(asked, 1, "Attach still opens it");
});

const THREAD = { scrollHeight: 500, clientHeight: 100 };

test("a short face stays at the newest text as an answer grows and as it is resized", async () => {
  const page = await openPage(true);
  const thread = page.get("thread");
  page.resize("thread", THREAD);
  page.tell({ type: "text.delta", text: "Routing them now." });
  assert.equal(thread.scrollTop, 400);

  thread.scrollHeight = 700;
  page.tell({ type: "text.delta", text: " And the hats." });
  assert.equal(thread.scrollTop, 600);

  page.resize("thread", { scrollHeight: 900, clientHeight: 60 });
  assert.equal(thread.scrollTop, 840, "narrower and shorter, with nobody having scrolled");
});

for (const short of [true, false]) {
  test(`dragging a ${short ? "short" : "tall"} window's edge isn't scrolling`, async () => {
    const page = await openPage(short);
    const thread = page.get("thread");
    page.resize("thread", { scrollHeight: 500, clientHeight: 100 });
    page.tell({ type: "text.delta", text: "Routing them now." });
    // The browser says that the panel scrolled itself a frame late: by then the window is smaller again.
    thread.clientHeight = 80;
    thread.hear("scroll");
    page.resize("thread", { clientHeight: 80 });
    assert.equal(thread.scrollTop, 420);
    thread.scrollHeight = 600;
    page.tell({ type: "text.delta", text: " And the hats." });
    assert.equal(thread.scrollTop, 520);

    // Someone who scrolls is still heard, in the window as it is now.
    thread.scrollTop = 50;
    thread.hear("scroll");
    page.tell({ type: "text.delta", text: " And the snare." });
    assert.equal(thread.scrollTop, 50);
  });
}

test("a window made tall and short again at once isn't scrolling either", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const page = await openPage(true);
  const thread = page.get("thread");
  page.resize("thread", { scrollHeight: 500, clientHeight: 100 });
  // While it was tall the browser moved the text to fit; all the panel sees is the size it had before.
  page.drag();
  thread.top = 100;
  thread.hear("scroll");
  assert.equal(thread.scrollTop, 400);
  page.tell({ type: "text.delta", text: "Routing them now." });
  assert.equal(thread.scrollTop, 400);

  t.mock.timers.tick(1000);
  thread.scrollTop = 50;
  thread.hear("scroll");
  page.tell({ type: "text.delta", text: " And the hats." });
  assert.equal(thread.scrollTop, 50, "someone who scrolls after that is heard");
});

test("someone who scrolls right after changing the window's size is heard at once", async () => {
  for (const hand of ["wheel", "pointerdown", "touchstart", "keydown"]) {
    const page = await openPage(false);
    const thread = page.get("thread");
    page.resize("thread", { scrollHeight: 500, clientHeight: 100 });
    page.drag();
    thread.hear(hand);
    thread.scrollTop = 50;
    thread.hear("scroll");
    page.tell({ type: "text.delta", text: "Routing them now." });
    assert.equal(thread.scrollTop, 50, hand);
  }
});

test("a tall face stays at the newest text too, also when it is made short", async () => {
  const page = await openPage(false);
  page.resize("thread", { scrollHeight: 500, clientHeight: 400 });
  page.tell({ type: "text.delta", text: "Routing them now." });
  assert.equal(page.get("thread").scrollTop, 100);
  page.resize("thread", { clientHeight: 300 });
  assert.equal(page.get("thread").scrollTop, 200, "its window made smaller");

  page.turn(true);
  page.resize("thread", THREAD);
  assert.equal(page.get("thread").scrollTop, 400);
});

for (const short of [true, false]) {
  test(`whoever scrolled up on a ${short ? "short" : "tall"} face is left to read, until they ask something`, async () => {
    const page = await openPage(short);
    const thread = page.get("thread");
    page.resize("thread", THREAD);
    thread.scrollTop = 50;
    thread.hear("scroll");

    page.tell({ type: "text.delta", text: "Routing them now." });
    page.resize("thread", { clientHeight: 80 });
    assert.equal(thread.scrollTop, 50);

    page.get("input").value = "And the hats";
    page.get("input").hear("keydown", { key: "Enter" });
    assert.equal(thread.scrollTop, 420);
  });
}

test("when Send gives way to Stop, the keyboard is in the text box, where a held Enter does nothing", async () => {
  const page = await openPage(true);
  const [input, send, stop] = ["input", "send", "stop"].map(page.get);
  send.focus();
  page.tell({ type: "text.delta", text: "Kumi was asked in the terminal" });
  assert.equal(send.dataset.answering, "true");
  assert.equal(document.activeElement, input);

  input.value = "a draft";
  const before = page.sent.length;
  input.hear("keydown", { key: "Enter", repeat: true });
  assert.equal(page.sent.length, before, "neither the draft nor a cancel is sent");
  assert.equal(input.value, "a draft");

  // The same the other way: Stop goes when the answer ends.
  stop.focus();
  page.tell({ type: "turn.done" });
  assert.equal(send.dataset.answering, "false");
  assert.equal(document.activeElement, input);
});

test("on a tall face Send stays, and so does the keyboard on it", async () => {
  const page = await openPage(false);
  page.get("send").focus();
  page.tell({ type: "text.delta", text: "Kumi was asked in the terminal" });
  assert.equal(document.activeElement, page.get("send"));
});

test("a short face goes to each new action's row, and not back to it when it changes", async () => {
  const page = await openPage(true);
  const actions = page.get("actions");
  page.resize("actions", { scrollHeight: 300, clientHeight: 40 });
  const at = "2026-12-28T10:00:00Z";
  page.tell({ type: "history", rows: [1, 2, 3].map((n) => ({ id: `page-c${n}`, summary: "Earlier", undoable: true, at })) });
  assert.equal(actions.scrollTop, 0, "the history's newest is its first");

  page.tell({ type: "action.started", id: "page-a1", summary: "Add group track Drum Bus" });
  assert.equal(actions.scrollTop, 90);
  page.resize("actions", { clientHeight: 34 });
  assert.equal(actions.scrollTop, 90, "a draft that takes some of its room leaves it there");

  actions.scrollTop = 30;
  actions.hear("scroll");
  page.tell({ type: "action.done", id: "page-a1", summary: "Added the group track Drum Bus", change: "c-17", undoable: true });
  assert.equal(actions.scrollTop, 30);
});

test("the text box grows with what is typed on a short face", async () => {
  const page = await openPage(true);
  const input = page.get("input");
  Object.assign(input, { scrollHeight: 46, offsetHeight: 29, clientHeight: 27 });
  input.hear("input");
  assert.equal(input.style.height, "48px");
});