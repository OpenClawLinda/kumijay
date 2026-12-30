// How an answer is put on the page while it grows: what is already there stays, so a word being selected stays selected and
// a table scrolled sideways stays where it is. The page is a stand-in (page.mjs) with only what the panel may use:
// anything that would read text as HTML isn't there to be called.
import assert from "node:assert/strict";
import test from "node:test";

import { place, Written } from "../src/draw.ts";
import { markdown } from "../src/markdown.ts";
import { Element, openPage, Text } from "./page.mjs";

const find = (node, tag) => node.children.flatMap((child) => [...(child.tag === tag ? [child] : []), ...find(child, tag)]);

function page(t) {
  const before = globalThis.document;
  globalThis.document = { createElement: (tag) => new Element(tag), createTextNode: (text) => new Text(text) };
  t.after(() => (globalThis.document = before));
}

const text = "The **Kick** is loud.\n\n| # | Track |\n|---|---|\n| 1 | Kick |\n| 2 | Snare |\n\n- one\n- two\n\n```\na\nb\n```\n\nEnd **here**.";

test("an answer that grows letter by letter ends as one drawn at once", (t) => {
  page(t);
  const grown = new Written("div", "md");
  for (let at = 1; at <= text.length; at += 1) grown.draw(markdown(text.slice(0, at), at < text.length));
  const once = new Written("div", "md");
  once.draw(markdown(text, false));
  const shape = (node) => (node instanceof Text ? node.data : { [node.tag + "." + node.className]: node.childNodes.map(shape) });
  assert.deepEqual(shape(grown.node), shape(once.node));
});

test("what is already on the page stays there while more is written", (t) => {
  page(t);
  const written = new Written("div", "md");
  written.draw(markdown("The kick\n\n| # | Track |\n|---|---|\n| 1 | Ki", true));
  const [first, box] = written.node.childNodes;
  const words = first.childNodes[0];
  const row = find(box, "tr")[1];
  written.draw(markdown("The kick\n\n| # | Track |\n|---|---|\n| 1 | Kick |\n| 2 | Snare |\n\nDone", true));
  assert.equal(written.node.childNodes[0], first);
  assert.equal(first.childNodes[0], words, "the same words, so a selection in them holds");
  assert.equal(written.node.childNodes[1], box, "the same box, so it stays scrolled sideways");
  assert.equal(find(box, "tr")[1], row);
  assert.equal(row.textContent, "1Kick");
  assert.equal(find(box, "tr").length, 3);
});

test("rows of the thread that stay are never taken off the page", (t) => {
  page(t);
  const thread = new Element("ul");
  const [empty, one, two, notice] = ["empty", "one", "two", "notice"].map((name) => new Element(name));
  const names = () => thread.childNodes.map((node) => node.tag);
  place(thread, [empty]);
  place(thread, [one]);
  assert.deepEqual(names(), ["one"]);
  place(thread, [one, two, notice]);
  place(thread, [one, two]);
  place(thread, [two]);
  assert.deepEqual(names(), ["two"]);
  assert.deepEqual([one.moved, two.moved], [0, 0]);
});
const TABLE = "| # | Track |\n|---|---|\n| 1 | **Kick** |";

test("Kumi's words are drawn, yours are shown as you typed them, and an answer's end changes nothing that was there", async () => {
  const panel = await openPage(false);
  panel.get("input").value = "**what** | is it";
  panel.get("input").hear("keydown", { key: "Enter" });
  panel.tell({ type: "text.delta", text: TABLE });
  const [you, kumi] = panel.get("thread").children;
  assert.equal(you.children[1].textContent, "**what** | is it");
  const [box] = find(kumi, "table");
  assert.equal(find(box, "strong")[0].textContent, "Kick");
  assert.ok(!kumi.textContent.includes("|"), kumi.textContent);

  panel.tell({ type: "text.delta", text: "\n\nDone." });
  panel.tell({ type: "turn.done" });
  const thread = panel.get("thread").children;
  assert.equal(thread.length, 2);
  assert.equal(thread[1], kumi);
  assert.deepEqual([find(kumi, "table")[0], kumi.moved], [box, 0]);
  assert.match(kumi.textContent, /Done\.$/);

  // The next answer is one of its own, and nothing said before it is drawn again.
  panel.tell({ type: "text.delta", text: "And *now*" });
  assert.equal(panel.get("thread").children.length, 3);
  assert.equal(panel.get("thread").children[2].textContent, "kumiAnd now");
  assert.equal(panel.get("thread").children[1], kumi);
});
