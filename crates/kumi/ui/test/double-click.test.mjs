// Send gives its place to Stop, so the second half of a double-click on Send lands on Stop. It is no wish to stop; every
// other press of Stop is, at once. Stop gives it back, and then the same holds of Send.
import assert from "node:assert/strict";
import test from "node:test";

import { openPage } from "./page.mjs";

const AT = { clientX: 320, clientY: 150 };

/** A panel that was just sent something with a click on Send, at 1000 ms. */
async function sentByClick() {
  const page = await openPage(true);
  page.get("input").value = "Add a drum bus";
  page.get("send").hear("click", { ...AT, detail: 1, timeStamp: 1000 });
  page.get("composer").hear("submit");
  assert.deepEqual(page.sent.at(-1), { type: "prompt", text: "Add a drum bus" });
  const stop = (event) => {
    const before = page.sent.length;
    page.get("stop").hear("click", { ...AT, detail: 1, ...event });
    return page.sent.slice(before).some((frame) => frame.type === "cancel");
  };
  return { page, stop };
}

test("a double-click on Send sends, and stops nothing", async () => {
  const { stop } = await sentByClick();
  assert.equal(stop({ detail: 2, timeStamp: 1150 }), false);
  assert.equal(stop({ detail: 3, timeStamp: 1300 }), true, "a third click is about Stop");
});

test("nor does one from a slow hand, or in a browser that counts no clicks", async () => {
  assert.equal((await sentByClick()).stop({ detail: 2, timeStamp: 1800 }), false, "the system says it is a double-click");
  assert.equal((await sentByClick()).stop({ detail: 1, timeStamp: 1200 }), false, "too soon, and in the same place, to be another");
});

test("every other press of Stop stops at once", async () => {
  assert.equal((await sentByClick()).stop({ timeStamp: 1600 }), true, "a click of its own");
  assert.equal((await sentByClick()).stop({ timeStamp: 1100, clientX: 280 }), true, "somewhere else on the panel");
  assert.equal((await sentByClick()).stop({ timeStamp: 1100, detail: 0, clientX: 0, clientY: 0 }), true, "from the keyboard");

  const { page, stop } = await sentByClick();
  page.tell({ type: "turn.done" });
  page.get("input").value = "And the hats";
  page.get("input").hear("keydown", { key: "Enter" });
  assert.equal(stop({ timeStamp: 1200 }), true, "of an answer that was asked for with Enter");
});

test("two quick clicks on the same one are two presses of it", async () => {
  const { page, stop } = await sentByClick();
  assert.equal(stop({ timeStamp: 3000 }), true);
  page.tell({ type: "text.delta", text: "Sure" });
  assert.equal(stop({ detail: 2, timeStamp: 3150 }), true, "Stop, with an answer still coming");

  // On a tall face Send stays while Kumi answers.
  const tall = await openPage(false);
  for (const [text, detail, timeStamp] of [["Add a drum bus", 1, 1000], ["And the hats", 2, 1150]]) {
    let held = false;
    tall.get("input").value = text;
    tall.get("send").hear("click", { ...AT, detail, timeStamp, preventDefault: () => (held = true) });
    assert.equal(held, false, "Send: " + text);
  }
});

/** A panel whose answer was just stopped with a click on Stop, at 3000 ms, with something typed for later. */
async function stoppedByClick() {
  const { page, stop } = await sentByClick();
  page.get("input").value = "And the ha";
  assert.equal(stop({ timeStamp: 3000 }), true);
  const send = (event) => {
    const before = page.sent.length;
    let held = false;
    page.get("send").hear("click", { ...AT, detail: 1, preventDefault: () => (held = true), ...event });
    // What a browser does with a click on Send that nobody held back.
    if (!held) page.get("composer").hear("submit");
    return page.sent.slice(before).some((frame) => frame.type === "prompt");
  };
  return { page, stop, send };
}

test("a double-click on Stop stops, and sends nothing that was half typed", async () => {
  const { page, send } = await stoppedByClick();
  assert.equal(send({ detail: 2, timeStamp: 3150 }), false);
  assert.equal(page.get("input").value, "And the ha", "it is still in the box");
  assert.equal(send({ detail: 3, timeStamp: 3300 }), true, "a third click is about Send");
  assert.equal((await stoppedByClick()).send({ detail: 2, timeStamp: 3800 }), false, "from a slow hand");
  assert.equal((await stoppedByClick()).send({ detail: 1, timeStamp: 3200 }), false, "in a browser that counts no clicks");
});

test("every other press of Send sends at once", async () => {
  assert.equal((await stoppedByClick()).send({ timeStamp: 3600 }), true, "a click of its own");
  assert.equal((await stoppedByClick()).send({ timeStamp: 3100, clientX: 280 }), true, "somewhere else on the panel");
  assert.equal((await stoppedByClick()).send({ timeStamp: 3100, detail: 0, clientX: 0, clientY: 0 }), true, "from the keyboard");

  const typed = await stoppedByClick();
  typed.page.get("input").value = "And the hats";
  typed.page.get("input").hear("input");
  assert.equal(typed.send({ timeStamp: 3200 }), true, "after typing, however fast");

  const { page } = await stoppedByClick();
  page.get("input").hear("keydown", { key: "Enter" });
  assert.deepEqual(page.sent.at(-1), { type: "prompt", text: "And the ha" }, "or with Enter");
});
