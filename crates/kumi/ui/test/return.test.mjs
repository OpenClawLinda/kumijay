// What the panel does once its server is gone for good: back to the device's own page, which waits for the next Kumi.
import assert from "node:assert/strict";
import test from "node:test";

import { WayBack } from "../src/return.ts";
import { createController } from "../src/state.ts";
import { FakeTransport } from "../src/transport.ts";
import { openPage } from "./page.mjs";

function panel({ device = true, unsent = "" } = {}) {
  const seen = { backs: 0, told: [], unsent, later: [] };
  const way = new WayBack({
    device,
    unsent: () => seen.unsent !== "",
    back: () => (seen.backs += 1),
    later: (then) => seen.later.push(then),
    tell: (what) => seen.told.push(what),
  });
  return { way, seen };
}

test("a device's panel goes back to the page that waits for Kumi", () => {
  const { way, seen } = panel();
  way.gone();
  assert.equal(seen.backs, 1);
  assert.deepEqual(seen.told, [], "and has nothing to say on the way");
});

test("a browser that doesn't let it go back is told how to open the panel again", () => {
  const { way, seen } = panel();
  way.gone();
  for (const then of seen.later) then();
  assert.deepEqual(seen.told, ["reload"], "still here, so it never left");
});

test("a panel nobody opened from the device's page stays where it is", () => {
  const { way, seen } = panel({ device: false });
  way.gone();
  way.edited();
  assert.equal(seen.backs, 0, "what is behind it is some other page of the producer's");
});

test("typed text that was never sent isn't thrown away", () => {
  const { way, seen } = panel({ unsent: "add a drum bus" });
  way.gone();
  assert.equal(seen.backs, 0);
  assert.deepEqual(seen.told, ["unsent"]);

  seen.unsent = "add a drum";
  way.edited();
  assert.equal(seen.backs, 0, "it is still being worked on");
  seen.unsent = "";
  way.edited();
  assert.equal(seen.backs, 1, "with nothing left to lose it goes");
});

test("the producer can go back all the same", () => {
  const { way, seen } = panel({ unsent: "add a drum bus" });
  way.gone();
  way.go();
  assert.equal(seen.backs, 1);
});

test("typing in a panel that is connected goes nowhere", () => {
  const { way, seen } = panel();
  way.edited();
  assert.equal(seen.backs, 0);
  way.gone();
  way.here();
  way.edited();
  for (const then of seen.later) then();
  assert.deepEqual([seen.backs, seen.told], [1, []], "nor once it is connected again");
});

test("what the panel says of the way back ends with the link's return", () => {
  const transport = new FakeTransport();
  const controller = createController(transport);
  transport.fail("not-running");
  assert.equal(controller.getState().back, null);
  controller.dispatch({ kind: "back", back: "unsent" });
  assert.equal(controller.getState().back, "unsent");
  assert.equal(controller.getState().server, "not-running");
  transport.openNow();
  assert.equal(controller.getState().back, null);
});

/** Lets the page's own time pass, a quarter of a second at a time. */
const passing = (t) => async (seconds) => {
  for (let turn = 0; turn < seconds * 4; turn += 1) {
    await new Promise((resolve) => setImmediate(resolve));
    t.mock.timers.tick(250);
  }
};

/** The panel as the device opened it, with the text box holding `draft` when its server goes for good. */
async function abandoned(t, { draft = "", device = true, short = true } = {}) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let there = { ok: true };
  const page = await openPage(short, () => there, device);
  page.get("input").value = draft;
  page.resize("thread", { scrollHeight: 500, clientHeight: 100 });
  page.get("thread").scrollTop = 20;
  page.get("thread").hear("scroll");
  there = null;
  page.drop();
  const pass = passing(t);
  await pass(6);
  return { page, pass, words: () => page.get("thread").textContent };
}
const button = (node) => (node.tag === "button" ? node : node.children.map(button).find(Boolean));

test("the panel in the device goes back by itself, and says how to go on where the browser won't", async (t) => {
  const { pass, words } = await abandoned(t);
  assert.equal(window.location.reloads, 1);
  await pass(3);
  assert.match(words(), /kumi --panel$/);
  assert.match(words(), /Press Reload on Kumi Panel, or delete Kumi Panel Strip and add it again/);
  assert.equal(window.location.reloads, 1, "and it doesn't keep trying");
});

for (const short of [true, false]) {
  test(`a draft keeps the panel where it is, in view on a ${short ? "short" : "tall"} face, until its button is pressed or it is gone`, async (t) => {
    const { page, words } = await abandoned(t, { draft: "add a drum bus", short });
    assert.equal(window.location.reloads, 0);
    assert.match(words(), /What you typed is still in the box/);
    assert.equal(page.get("input").value, "add a drum bus");
    assert.equal(page.get("thread").scrollTop, 400, "shown even to someone who had scrolled up");
    button(page.get("thread")).click();
    assert.equal(window.location.reloads, 1);
  });
}

test("files that were never sent keep it as well, and it goes when they are taken off", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let there = { ok: true };
  const page = await openPage(true, () => there, true);
  page.get("files").files = [new File(["kick"], "kick.wav")];
  page.get("files").hear("change");
  const pass = passing(t);
  await pass(1);
  there = null;
  page.drop();
  await pass(6);
  assert.equal(window.location.reloads, 0);
  assert.match(page.get("thread").textContent, /What you typed is still in the box/);
  button(page.get("chips")).click();
  assert.equal(window.location.reloads, 1);
});

/** The panel in the device, asked something. "tell" and "drop" are its server's. */
async function asked(t, text = "add a drum bus", files = []) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let there = { ok: true };
  const page = await openPage(true, () => there, true);
  const pass = passing(t);
  const ask = async (words, some = []) => {
    if (some.length > 0) {
      page.get("files").files = some;
      page.get("files").hear("change");
      await pass(1);
    }
    page.get("input").value = words;
    page.get("input").hear("keydown", { key: "Enter" });
  };
  await ask(text, files);
  assert.equal(page.get("input").value, "", "sent");
  const die = async () => {
    there = null;
    page.drop();
    await pass(6);
  };
  return { page, ask, pass, die, box: () => page.get("input").value, words: () => page.get("thread").textContent };
}

test("a prompt Kumi never took up is put back in the box, files and all, and keeps the panel there", async (t) => {
  const { page, die, box, words } = await asked(t, "add a drum bus", [new File(["kick"], "kick.wav")]);
  await die();
  assert.equal(box(), "add a drum bus");
  assert.match(page.get("chips").textContent, /kick\.wav/);
  assert.equal(window.location.reloads, 0);
  assert.match(words(), /What you typed is still in the box/);
  assert.doesNotMatch(words(), /add a drum bus/, "it isn't among what was asked");
  button(page.get("chips")).click();
  page.get("input").value = "";
  page.get("input").hear("input");
  assert.equal(window.location.reloads, 1);
});

test("what was typed since stays, under what is put back", async (t) => {
  const { page, die, box } = await asked(t);
  page.get("input").value = "and a bass";
  await die();
  assert.equal(box(), "add a drum bus\n\nand a bass");
});

test("files attached since stay beside the ones that are put back, each once", async (t) => {
  const { page, pass, die } = await asked(t, "add a drum bus", [new File(["kick"], "kick.wav")]);
  page.get("files").files = [new File(["snare"], "snare.wav"), new File(["kick"], "kick.wav")];
  page.get("files").hear("change");
  await pass(1);
  await die();
  assert.deepEqual(page.get("chips").children.map((chip) => chip.children[0].textContent), ["kick.wav", "snare.wav"]);
});

test("a prompt Kumi had begun to answer was sent: the box stays empty and the panel goes", async (t) => {
  for (const frame of [
    { type: "text.delta", text: "Sure" },
    { type: "action.started", id: "a1", summary: "Adding a drum bus" },
    { type: "error", kind: "provider", message: "No model answered." },
    { type: "turn.done" },
  ]) {
    await t.test(frame.type, async (each) => {
      const { page, die, box } = await asked(each);
      page.tell(frame);
      await die();
      assert.equal(box(), "");
      assert.equal(window.location.reloads, 1);
    });
  }
});

test("a prompt asked while another is answered comes back alone", async (t) => {
  const { page, ask, die, box, words } = await asked(t);
  page.tell({ type: "text.delta", text: "Sure" });
  await ask("then a bass");
  page.tell({ type: "text.delta", text: ", one moment" });
  await die();
  assert.equal(box(), "then a bass");
  assert.match(words(), /add a drum bus/);
});

test("nor does one come back after its answer ended, another was refused, or it was stopped", async (t) => {
  await t.test("answered", async (each) => {
    const { page, ask, die, box } = await asked(each);
    page.tell({ type: "turn.done" });
    await ask("then a bass");
    await ask("and a lead");
    page.tell({ type: "turn.done" });
    await ask("louder");
    page.tell({ type: "text.delta", text: "Sure" });
    await ask("no, softer");
    page.tell({ type: "error", kind: "busy", message: "Kumi is still answering." });
    page.tell({ type: "turn.done" });
    await die();
    assert.equal(box(), "");
  });
  await t.test("refused, with the first still being answered", async (each) => {
    const { page, ask, die, box } = await asked(each);
    page.tell({ type: "text.delta", text: "Sure" });
    await ask("no, softer");
    page.tell({ type: "error", kind: "busy", message: "Kumi is still answering." });
    await die();
    assert.equal(box(), "", "Kumi said no to it: it isn't one that was lost");
  });
  await t.test("stopped", async (each) => {
    const { page, die, box } = await asked(each);
    page.get("stop").click();
    await die();
    assert.equal(box(), "");
  });
});

test("a draft that is emptied lets the panel go", async (t) => {
  const { page } = await abandoned(t, { draft: "x" });
  page.get("input").value = "";
  page.get("input").hear("input");
  assert.equal(window.location.reloads, 1);
});

test("a panel in a browser of the producer's own never leaves for the page behind it", async (t) => {
  const { pass, words } = await abandoned(t, { device: false });
  await pass(3);
  assert.equal(window.location.reloads, 0);
  assert.match(words(), /isn't running/);
});
