// The model in the header and the list under it: what they show, by mouse and by keyboard, on a page of plain objects
// (page.mjs). Where things land takes a real browser.
import assert from "node:assert/strict";
import test from "node:test";

import { openPage } from "./page.mjs";

const claude = (name, more = {}) => ({ id: `anthropic/${name}`, name: `Claude ${name}`, ...more });
const CLAUDE = {
  id: "anthropic",
  name: "Claude",
  state: "listed",
  models: [claude("Sonnet 5.5"), claude("Opus 5.5"), claude("Opus 5", { older: true }), claude("Sonnet 5", { older: true })],
};
const CHATGPT = { id: "openai-codex", name: "ChatGPT", state: "listed", models: [{ id: "openai-codex/a", name: "GPT A", detail: "Fast and light" }] };
const inUse = (name) => ({ id: `anthropic/${name}`, name: `Claude ${name}`, service: "Claude" });
const models = (services, using, done = true) => ({ type: "models", services, done, ...(using == null ? {} : { using }) });

/** The panel, signed in to `services` with `using` in use. */
async function panel(services = [CLAUDE], using = inUse("Opus 5.5"), short = false) {
  const page = await openPage(short, undefined, true);
  page.tell({ type: "ready", login: "/My/kumi login", ...(using == null ? {} : { using }) });
  page.tell(models(services, using));
  page.sent.length = 0;
  const list = page.get("models-list");
  const find = (node, is) => [...(is(node) ? [node] : []), ...node.children.flatMap((child) => find(child, is))];
  const rows = () => find(list, (node) => node.attributes?.role === "option");
  return {
    ...page,
    rows,
    list,
    button: page.get("model"),
    names: () => rows().map((row) => row.children[1].textContent),
    row: (name) => rows().find((row) => row.children[1].textContent === name),
    ticked: () => rows().filter((row) => row.attributes["aria-selected"] === "true").map((row) => row.children[1].textContent),
    at: () => rows().find((row) => row.id === list.attributes["aria-activedescendant"])?.children[1].textContent,
    key: (key) => document.activeElement.hear("keydown", { key }),
    said: () => page.get("thread").textContent,
    open: () => !page.get("models").hidden,
    asked: () => page.sent.filter(({ type }) => type === "model"),
    press: () => page.get("model").click(),
  };
}

test("the header names the service and the model, and a press lists what the service has, the newest of each first", async () => {
  const page = await panel();
  assert.equal(page.button.textContent, "ClaudeOpus 5.5");
  assert.equal(page.button.attributes["aria-label"], "Model: Claude, Opus 5.5. Change it");
  assert.equal(page.open(), false);
  page.press();
  assert.equal(page.open(), true);
  assert.equal(page.button.attributes["aria-expanded"], "true");
  assert.deepEqual(page.sent, [{ type: "models" }], "asked again, for a service that couldn't answer before");
  assert.deepEqual(page.names(), ["Sonnet 5.5", "Opus 5.5"]);
  assert.deepEqual(page.ticked(), ["Opus 5.5"]);
  page.press();
  assert.equal(page.open(), false, "and another puts it away");
});

test("the older models are behind Show older models, but the one in use is always there", async () => {
  const page = await panel([CLAUDE], inUse("Opus 5"));
  page.press();
  assert.deepEqual(page.names(), ["Sonnet 5.5", "Opus 5.5", "Opus 5"]);
  const more = page.get("models-more");
  assert.equal(more.textContent, "Show 1 older model");
  more.click();
  assert.deepEqual(page.names(), ["Sonnet 5.5", "Opus 5.5", "Opus 5", "Sonnet 5"]);
  assert.equal(more.textContent, "Hide older models");
  more.click();
  assert.equal(page.names().length, 3);
  const none = await panel([CHATGPT], null);
  none.press();
  assert.equal(none.get("models-more").hidden, true, "with none older there is nothing to show");
});

test("only the services signed in to are listed, each under its name", async () => {
  const page = await panel([CLAUDE, CHATGPT]);
  page.press();
  assert.match(page.list.textContent, /^Claude.*Sonnet 5\.5.*ChatGPT.*GPT AFast and light$/);
  assert.doesNotMatch(page.list.textContent, /Anthropic|OpenRouter/);
});

test("a model pressed is asked for once, and is the one in use when Kumi says so", async () => {
  const page = await panel();
  page.press();
  page.row("Sonnet 5.5").click();
  page.row("Opus 5.5").click();
  assert.deepEqual(page.asked(), [{ type: "model", model: "anthropic/Sonnet 5.5" }], "a second press waits for the first");
  assert.equal(page.button.textContent, "ClaudeOpus 5.5", "not before it is");
  assert.match(page.row("Sonnet 5.5").textContent, /switching/);
  page.tell({ type: "model", using: inUse("Sonnet 5.5") });
  page.tell({ type: "model", using: inUse("Sonnet 5.5") });
  assert.equal(page.open(), false);
  assert.equal(page.button.textContent, "ClaudeSonnet 5.5");
  assert.equal(page.said().match(/Kumi talks to Sonnet 5\.5 from your next message\./g).length, 1, page.said());
  // The one in use already asks nothing.
  page.press();
  page.row("Sonnet 5.5").click();
  assert.equal(page.asked().length, 1);
  assert.equal(page.open(), false);
});

test("a switch that fails says why in the list, and the old model stays", async () => {
  const page = await panel();
  page.press();
  page.row("Sonnet 5.5").click();
  page.tell({ type: "model.failed", model: "anthropic/Sonnet 5.5", kind: "internal", message: "Kumi couldn't save that choice", using: inUse("Opus 5.5") });
  assert.equal(page.open(), true);
  assert.equal(page.get("models-why").textContent, "Couldn't switch to Sonnet 5.5: Kumi couldn't save that choice. Kumi still talks to Opus 5.5.");
  assert.equal(page.get("models-why").hidden, false);
  assert.deepEqual(page.ticked(), ["Opus 5.5"]);
  assert.equal(page.button.textContent, "ClaudeOpus 5.5");
  page.row("Sonnet 5.5").click();
  assert.equal(page.asked().length, 2, "and it can be tried again");
  assert.equal(page.get("models-why").hidden, true);
  // Put away meanwhile, it's said in the thread.
  page.press();
  page.tell({ type: "model.failed", model: "anthropic/Sonnet 5.5", kind: "internal", message: "No.", using: inUse("Opus 5.5") });
  assert.match(page.said(), /Couldn't switch to Sonnet 5\.5: No\. Kumi still talks to Opus 5\.5\./);
});

test("a model chosen in Kumi's screen is in the header, and said", async () => {
  const page = await panel();
  page.tell({ type: "model", using: inUse("Sonnet 5.5") });
  assert.equal(page.button.textContent, "ClaudeSonnet 5.5");
  assert.match(page.said(), /Kumi talks to Sonnet 5\.5 from your next message\.$/);
  page.press();
  assert.deepEqual(page.ticked(), ["Sonnet 5.5"]);
});

test("a switch during an answer says which model finishes it, and stays where it was said", async () => {
  const page = await panel();
  page.get("input").value = "louder";
  page.get("input").hear("keydown", { key: "Enter" });
  page.tell({ type: "text.delta", text: "Lifting" });
  page.press();
  page.row("Sonnet 5.5").click();
  page.tell({ type: "model", using: inUse("Sonnet 5.5"), note: "It can only talk." });
  const line = "This answer finishes with Opus 5.5. Kumi talks to Sonnet 5.5 from your next message. The conversation goes on. It can only talk.";
  assert.ok(page.said().endsWith(`Lifting${line}`), page.said());
  page.tell({ type: "text.delta", text: " it" });
  page.tell({ type: "turn.done" });
  assert.ok(page.said().endsWith(`Lifting it${line}`), page.said());
  page.get("input").value = "more";
  page.get("input").hear("keydown", { key: "Enter" });
  assert.ok(page.said().endsWith(`Lifting it${line}youmore`), page.said());
});

test("a model Kumi took by itself for an answer is said as that", async () => {
  const page = await panel([CLAUDE], null);
  assert.equal(page.button.textContent, "Choose a model");
  page.get("input").value = "louder";
  page.get("input").hear("keydown", { key: "Enter" });
  page.tell({ type: "model", using: inUse("Sonnet 5.5") });
  assert.match(page.said(), /Kumi took Sonnet 5\.5 for this answer\. You can change it at the top right\.$/);
});

test("the list works from the keyboard", async () => {
  const page = await panel();
  page.press();
  assert.equal(document.activeElement, page.list);
  assert.equal(page.at(), "Opus 5.5", "it begins at the one in use");
  page.key("ArrowDown");
  assert.equal(page.at(), "Sonnet 5.5", "past the last is the first");
  page.key("ArrowUp");
  page.key("Home");
  assert.equal(page.at(), "Sonnet 5.5");
  page.key("End");
  assert.equal(page.at(), "Opus 5.5");
  page.key("Escape");
  assert.equal(page.open(), false);
  assert.equal(document.activeElement, page.button, "the keyboard is back where it was");
  page.press();
  page.key("ArrowUp");
  page.key("Enter");
  assert.deepEqual(page.asked(), [{ type: "model", model: "anthropic/Sonnet 5.5" }]);
  page.tell({ type: "model", using: inUse("Sonnet 5.5") });
  assert.equal(document.activeElement, page.button);
});

test("a long list has a box to find a model in, the older ones too", async () => {
  const many = { ...CLAUDE, models: [...Array(9)].map((_, n) => claude(`Model ${n}`, { older: n === 8 })) };
  const page = await panel([many], inUse("Model 0"));
  page.press();
  const find = page.get("model-find");
  assert.equal(find.hidden, true);
  page.get("models-more").click();
  assert.equal(find.hidden, false);
  assert.equal(document.activeElement, find);
  find.value = " MODEL 8 ";
  find.hear("input");
  assert.deepEqual(page.names(), ["Model 8"]);
  page.key("Enter");
  assert.deepEqual(page.asked(), [{ type: "model", model: "anthropic/Model 8" }]);
  page.tell({ type: "model.failed", model: "anthropic/Model 8", kind: "internal", message: "No.", using: inUse("Model 0") });
  find.value = "nothing";
  find.hear("input");
  assert.match(page.list.textContent, /No model by that name\./);
  page.key("Enter");
  assert.equal(page.asked().length, 1);
});

test("signed in to nothing, the panel shows how to sign this very Kumi in, and looks again when asked", async () => {
  for (const short of [true, false]) {
    const page = await panel([], null, short);
    assert.equal(page.button.textContent, "Not signed in");
    assert.match(page.said(), /Kumi needs an AI service.*\/My\/kumi login/);
    assert.doesNotMatch(page.said(), /Nothing here yet|\/model/);
    const signedIn = () => page.get("thread").children.at(-1).children.at(-1);
    assert.equal(signedIn().textContent, "I’ve signed in");
    signedIn().click();
    assert.deepEqual(page.sent, [{ type: "models", refresh: true }]);
    assert.equal(signedIn().disabled, true, "until the answer");
    page.tell(models([], undefined, false));
    assert.match(page.said(), /Kumi needs an AI service/, "nothing is known yet");
    page.tell(models([], undefined));
    assert.match(page.said(), /Kumi doesn't see a sign-in yet/);
    assert.equal(signedIn().disabled, false);
    // A prompt that fails for want of a model says no more than that.
    page.tell({ type: "error", kind: "no-model", message: "Choose a model." });
    assert.doesNotMatch(page.said(), /Error/);
    page.tell(models([CLAUDE], undefined));
    assert.doesNotMatch(page.said(), /Kumi needs an AI service/);
    assert.equal(page.button.textContent, "Choose a model");
  }
});

test("a service that can't be read says so in its place, and what to do", async () => {
  const refused = { ...CLAUDE, state: "refused", models: [], login: "/My/kumi login anthropic" };
  const page = await panel([refused, { ...CHATGPT, state: "unread", models: [] }, { id: "x", name: "Empty", state: "listed", models: [] }]);
  page.press();
  assert.match(page.list.textContent, /Claude doesn't take this sign-in any more\..*\/My\/kumi login anthropic/);
  assert.match(page.list.textContent, /ChatGPT couldn't be asked for its models\. Open this list again to try again\./);
  assert.match(page.list.textContent, /It lists no models for this sign-in\./);
  // Asked again, what was there stays until the answer is.
  page.tell(models([CLAUDE], inUse("Opus 5.5")));
  page.tell(models([{ ...CLAUDE, state: "reading", models: [] }], inUse("Opus 5.5"), false));
  assert.deepEqual(page.names(), ["Sonnet 5.5", "Opus 5.5"]);
  page.tell({ type: "model.failed", kind: "internal", message: "The file can't be read.", using: inUse("Opus 5.5") });
  assert.equal(page.get("models-why").textContent, "Kumi couldn't look for your models: The file can't be read.");
});

test("/model typed in the panel opens the list, and isn't a message", async () => {
  const page = await panel();
  page.get("input").value = " /model ";
  page.get("input").hear("keydown", { key: "Enter" });
  assert.equal(page.open(), true);
  assert.deepEqual(page.sent, [{ type: "models" }]);
  assert.equal(page.get("input").value, "");
});

test("the list goes when the link does, or a press lands elsewhere, and there is none to open without Kumi", async () => {
  const page = await panel();
  page.press();
  page.heard("pointerdown", { target: page.get("input") });
  assert.equal(page.open(), false);
  page.press();
  page.heard("pointerdown", { target: page.list });
  assert.equal(page.open(), true);
  page.row("Sonnet 5.5").click();
  page.drop();
  assert.equal(page.open(), false);
  assert.equal(page.button.disabled, true);
});
