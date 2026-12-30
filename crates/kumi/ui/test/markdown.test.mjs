// Kumi's words as the panel shows them: what a model writes in markdown, as a tree of the few tags the panel draws. What
// it looks like is checked in a browser.
import assert from "node:assert/strict";
import test from "node:test";

import { markdown } from "../src/markdown.ts";

/** The tree as short text: `p(strong(Kick) is loud)`, with what a tag carries in brackets. */
function shown(nodes) {
  return nodes
    .map((node) => {
      if (typeof node === "string") return node;
      const carries = [node.look, node.start].filter((value) => value !== undefined).join(" ");
      return node.tag + (carries === "" ? "" : "[" + carries + "]") + "(" + shown(node.kids) + ")";
    })
    .join("");
}
const all = (text) => shown(markdown(text, false));
const soFar = (text) => shown(markdown(text, true));

function words(nodes) {
  return nodes.map((node) => (typeof node === "string" ? node : words(node.kids))).join("");
}
function tags(nodes, found = new Set()) {
  for (const node of nodes) if (typeof node !== "string") tags(node.kids, found.add(node.tag));
  return found;
}

test("paragraphs keep their line breaks, and a blank line parts them", () => {
  assert.equal(all("One.\nStill one.\n\n\nTwo."), "p(One.\nStill one.)p(Two.)");
  assert.equal(all("One.\r\n\r\nTwo."), "p(One.)p(Two.)");
  assert.equal(all(""), "");
});

test("bold, italic and code within a line", () => {
  assert.equal(all("**Kick** is *too* loud, set `Drive` to __3__ or _4_"), "p(strong(Kick) is em(too) loud, set code(Drive) to strong(3) or em(4))");
  assert.equal(all("***both***, **bold with *italic* in it**"), "p(strong(em(both)), strong(bold with em(italic) in it))");
  assert.equal(all("`**not bold**` and ``a ` b``"), "p(code(**not bold**) and code(a ` b))");
});

test("marks that mean nothing stay as they were written", () => {
  for (const text of ["2 * 3 * 4", "kick_drum_bus", "a ** b", "**", "**open", "*open", "a `tick", "\\", "5 < 6 & 7 > 2", "[ ] todo", "[x](", "![", "![x]", "loud![x](", "a ![x] b", "C:\\Users"]) {
    assert.equal(all(text), "p(" + text + ")", text);
  }
  assert.equal(all("\\*kept\\* and \\|"), "p(*kept* and |)");
});

test("headings, rules, and lists in lists", () => {
  assert.equal(all("## Mix **notes** ##\ntext\n\n---\n#notone"), "h3(Mix strong(notes))p(text)hr()p(#notone)");
  assert.equal(all("- Kick\n- Snare\n  - Top\n  - Bottom\n- Hats"), "ul(li(p(Kick))li(p(Snare)ul(li(p(Top))li(p(Bottom))))li(p(Hats)))");
  assert.equal(all("Do:\n3. EQ\n4. Comp\n   gently\n\n5. Limit\n\nDone."), "p(Do:)ol[3](li(p(EQ))li(p(Comp\ngently))li(p(Limit)))p(Done.)");
  assert.equal(all("1. Route:\n   ```\n   a -> b\n   ```\n2. Done"), "ol[1](li(p(Route:)pre(code(a -> b)))li(p(Done)))");
});

test("a code block keeps everything in it as it is", () => {
  assert.equal(all("```js\nif (a < b) {\n  **x**\n\n| a |\n}\n```\nafter"), "pre(code(if (a < b) {\n  **x**\n\n| a |\n}))p(after)");
  assert.equal(all("~~~\n```\n~~~"), "pre(code(```))");
});

test("a table has its head, its rows and how its columns stand", () => {
  assert.equal(
    all("Tracks:\n| # | Track | Peak |\n|---|:-----:|-----:|\n| 1 | **Kick** | -3.1 |\n| 2 | a \\| b |\n\nThat's all."),
    "p(Tracks:)div[table](table(thead(tr(th(#)th[center](Track)th[right](Peak)))tbody(tr(td(1)td[center](strong(Kick))td[right](-3.1))tr(td(2)td[center](a | b)))))p(That's all.)",
  );
  assert.equal(all("a | b\n--|--\n1 | 2 | 3"), "div[table](table(thead(tr(th(a)th(b)))tbody(tr(td(1)td(2 | 3)))))", "nothing a row says is dropped");
  assert.equal(all("this | that\nand more"), "p(this | that\nand more)", "a line with a bar in it is no table");
});

test("a table wider than anyone can read stays as it was written", () => {
  const wide = (columns) => "|" + "a|".repeat(columns) + "\n|" + "-|".repeat(columns) + "\n";
  assert.match(all(wide(64)), /^div\[table\]/);
  assert.match(all(wide(65)), /^p\(\|a\|a/);
  assert.doesNotMatch(soFar(wide(65).split("\n")[0]), /table/, "nor is it one while it's written");
});

test("links and pictures take no longer to read than anything else, however many", () => {
  const time = (text) => {
    const from = performance.now();
    markdown(text, false);
    return performance.now() - from;
  };
  const usual = time("*a* (b)".repeat(60_000));
  for (const each of ["![a](b)", "[a](b) ", "[a](b)!"]) {
    const took = time(each.repeat(60_000));
    assert.ok(took < 500 + 5 * usual, `${each}: ${Math.round(took)} ms, and *a* (b): ${Math.round(usual)} ms`);
  }
  assert.equal(all("Look! ![a](b)![c](d)! \\![e](f) !"), "p(Look! a (b)c (d)! !e (f) !)");
});

test("a link is its words and its address, and nothing to press", () => {
  assert.equal(all("See [the **manual**](https://example.com/a) now"), "p(See the strong(manual) (https://example.com/a) now)");
  assert.equal(all("![shot](javascript:alert(1))"), "p(shot (javascript:alert(1)))");
  assert.equal(all("[https://a.b](https://a.b)"), "p(https://a.b)");
});

test("an answer still being written shows what it is becoming, not its marks", () => {
  assert.equal(soFar("The **Ki"), "p(The strong(Ki))");
  assert.equal(soFar("The **Kick*"), "p(The strong(Kick))");
  assert.equal(soFar("The **"), "p(The )");
  assert.equal(soFar("Set `Dri"), "p(Set code(Dri))");
  assert.equal(soFar("```\na\nb"), "pre(code(a\nb))");
  assert.equal(soFar("```\na\n``"), "pre(code(a))");
  assert.equal(soFar("| # | Tra"), "div[table](table(thead(tr(th(#)th(Tra)))tbody()))");
  assert.equal(soFar("| # | Track |\n|--"), "div[table](table(thead(tr(th(#)th(Track)))tbody()))");
  assert.equal(soFar("| # | Track |\n|---|---|\n| 1 | Ki"), "div[table](table(thead(tr(th(#)th(Track)))tbody(tr(td(1)td(Ki)))))");
  assert.equal(soFar("a\n\n**b** **c"), "p(a)p(strong(b) strong(c))");
});

test("whatever way it arrives, it ends as if it had come at once", () => {
  const text = "# Mix\n\nThe **Kick** and *Snare*:\n\n| # | Track |\n|---|---|\n| 1 | `Kick` |\n\n1. One\n   - two\n\n```\ncode\n```\nend";
  for (let at = 0; at <= text.length; at += 1) assert.doesNotThrow(() => markdown(text.slice(0, at), true), text.slice(0, at));
  assert.equal(soFar(text), all(text));
});

test("nothing a model or a project writes can be anything but words", () => {
  const hostile = [
    "<img src=x onerror=alert(1)> <script>alert(1)</script>",
    "[x](javascript:alert(1)) <a href='javascript:alert(1)'>y</a>",
    "| <iframe src=//evil> | b |\n|---|---|\n| <style>*{display:none}</style> | c |",
    "```\"><script>alert(1)</script>\n</code></pre><b>x\n```",
    "# <svg onload=alert(1)>",
  ];
  const drawn = new Set(["p", "h2", "h3", "h4", "h5", "h6", "hr", "ul", "ol", "li", "pre", "code", "strong", "em", "div", "table", "thead", "tbody", "tr", "th", "td"]);
  for (const text of hostile) {
    const tree = markdown(text, false);
    for (const tag of tags(tree)) assert.ok(drawn.has(tag), tag);
    assert.ok(/</.test(words(tree)), "what looks like a tag is shown as written: " + words(tree));
  }
});

test("broken and endless markdown is read once, not over and over", () => {
  // Each of these takes a reader that starts again at every mark minutes: the test run would not end.
  const n = 60_000;
  const texts = [
    "*".repeat(n), "**a ".repeat(n), "*a_b".repeat(n), "[".repeat(n), "[a](".repeat(n), "[".repeat(n) + "]", "`".repeat(n) + "a",
    Array.from({ length: 300 }, (_, i) => "`".repeat(i + 1) + "a").join(""), "- ".repeat(n), "> ".repeat(n), "#".repeat(n), "# " + "# ".repeat(n) + "x",
    "|".repeat(n) + "\n" + "|-".repeat(n), "|a\n|-\n" + "|\n".repeat(n), "- a\n".repeat(n), "\\".repeat(n), "\n".repeat(n), " ".repeat(n) + "x", "-" + " ".repeat(n) + "x",
    Array.from({ length: 2000 }, (_, i) => " ".repeat(i) + "- a").join("\n"), "~~~\n".repeat(n), "***a** b* ".repeat(n / 4), "_a ".repeat(n), "| a ".repeat(n),
  ];
  for (const text of texts) for (const open of [true, false]) assert.ok(Array.isArray(markdown(text, open)));
});
