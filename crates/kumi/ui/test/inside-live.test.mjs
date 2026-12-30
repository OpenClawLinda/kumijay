// Live 12 went down as the browser inside Kumi Panel was asked for a file (2026-12-29, on macOS): Max runs that browser in
// Live's own process. So in the devices the panel asks the browser for nothing that opens a window, a menu or a question
// of the system's. In a browser of the producer's own it's a page like any other.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

import { openPage } from "./page.mjs";

/** The panel, and how often it asked the browser for its file window. */
async function panel(device, max, short = true) {
  const page = await openPage(short, undefined, device, max);
  const files = page.get("files");
  let asked = 0;
  files.addEventListener("click", () => (asked += 1));
  files.showPicker = () => (asked += 1);
  return { page, files, asked: () => asked, words: () => page.get("thread").textContent };
}

for (const [where, device, max] of [
  ["in the device's own page", true, undefined],
  ["in Max's browser, however it got there", false, { outlet() {} }],
]) {
  for (const short of [true, false]) {
    test(`Attach opens no window ${where}, on a ${short ? "short" : "tall"} face: it says why, and how to send a file`, async () => {
      const { page, files, asked, words } = await panel(device, max, short);
      page.get("attach").click();
      page.get("attach").click();
      assert.equal(asked(), 0);
      assert.equal(files.parent, undefined, "nor is there a file box left on the page for anything else to press");
      assert.match(words(), /Attach is off inside Live/);
      assert.match(words(), /To send a file, run Kumi in a terminal without --panel and drag it in there\./, "kumi --panel takes nothing dragged into it");
      assert.equal(words().match(/Attach is off/g).length, 1, "said once");

      page.get("input").value = "add a drum bus";
      page.get("input").hear("keydown", { key: "Enter" });
      assert.doesNotMatch(words(), /Attach is off/, "and gone with the next thing asked");
    });
  }
}

for (const [where, device] of [["inside Live", true], ["in an ordinary browser", false]]) {
  test(`the list of models is the page's own ${where}: a <select> would be a menu of the system's`, async () => {
    const { page } = await panel(device, undefined, false);
    const using = { id: "anthropic/a", name: "Claude A", service: "Claude" };
    page.tell({ type: "ready", using });
    page.tell({ type: "models", using, done: true, services: [{ id: "anthropic", name: "Claude", state: "listed", models: [{ id: "anthropic/a", name: "Claude A" }] }] });
    page.get("model").click();
    const tags = [];
    const walk = (each) => {
      tags.push(each.tag);
      each.children.forEach(walk);
    };
    walk(page.get("models"));
    assert.match(page.get("models-list").textContent, /A/, "the list is there");
    assert.deepEqual([...new Set(tags)].filter((tag) => !["div", "span", "b", "p", "button", "input"].includes(tag)), []);
  });
}

test("nothing else of the panel's opens anything of the system's", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const opens = /<(?:select|datalist|dialog|details|iframe|embed|object|video|audio|a|input(?![^>]*type="(?:text|search)"))\b[^>]*>/g;
  assert.deepEqual([...html.matchAll(opens)].map(([tag]) => tag.match(/id="([^"]*)"/)?.[1]), ["files"], "and that one is taken off inside Live");
  assert.doesNotMatch(html.match(/<button[^>]*id="model"[^]*?<\/header>/)[0], /\stitle=/, "a title is shown in a window of the system's");
  const from = new URL("../src/", import.meta.url);
  for (const name of readdirSync(from)) {
    const source = readFileSync(new URL(name, from), "utf8").replace(/\/\/.*|\/\*[^]*?\*\//g, "");
    assert.doesNotMatch(source, /\b(?:alert|confirm|prompt|print|showPicker|requestFullscreen|getUserMedia)\(|window\.open|new Notification|clipboard|contentEditable/, name);
    assert.doesNotMatch(source, /(?:element|createElement)\("(?:select|input|datalist|dialog|details|iframe|video|audio|a)"/, name);
  }
});

test("inside Live no menu, print window or dropped file takes over from the panel", async () => {
  const { page } = await panel(true);
  assert.equal(page.held("contextmenu"), true);
  assert.equal(page.held("keydown", { key: "p", metaKey: true }), true);
  assert.equal(page.held("keydown", { key: "P", ctrlKey: true }), true);
  assert.equal(page.held("keydown", { key: "p" }), false, "a letter is a letter");
  assert.equal(page.held("keydown", { key: "v", metaKey: true }), false, "and pasting still works");
  // A file let go over a page is opened in the page's place.
  assert.equal(page.held("dragover"), true);
  assert.equal(page.held("drop"), true);
  assert.equal(page.held("dragstart"), true, "nor does the system take over to drag words out of it");
});

test("in an ordinary browser Attach and the menu are as they were", async () => {
  const { page, files, asked, words } = await panel(false);
  assert.notEqual(files.parent, undefined);
  page.get("attach").click();
  assert.equal(asked(), 1);
  assert.doesNotMatch(words(), /Attach is off/);
  assert.equal(page.held("contextmenu"), false);
  assert.equal(page.held("dragstart"), false);
  assert.equal(page.held("keydown", { key: "p", metaKey: true }), false);
});
