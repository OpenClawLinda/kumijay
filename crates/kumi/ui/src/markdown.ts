// markdown.ts — Kumi's words, as the few tags the panel draws them with. A model writes markdown; this reads the small part
// of it that models use: paragraphs, headings, lists, tables, code, bold and italic. It makes a tree of plain values and
// touches no page (draw.ts does), and it can make nothing but these tags with words in them: no address, no picture, no
// style. What it doesn't know stays as it was written.
//
// It reads an answer again on every frame while it's written, and the words may come from anywhere, so each step goes
// through the text once: a mark that has no end is looked for once, and what is inside what is limited (DEEPEST).

export type Tag =
  | "p" | "h2" | "h3" | "h4" | "h5" | "h6" | "hr" | "ul" | "ol" | "li" | "pre" | "code" | "strong" | "em"
  | "div" | "table" | "thead" | "tbody" | "tr" | "th" | "td";

export interface Mark {
  tag: Tag;
  kids: Kid[];
  /** How it looks: a table's box, or where a column's words stand. */
  look?: "table" | "center" | "right";
  /** The number a list begins at. */
  start?: number;
}

export type Kid = Mark | string;

/** How deep lists in lists, or bold in italic in bold, are read. Past that it's shown as it was written. */
const DEEPEST = 8;
/** A table wider than this isn't one a producer can read: it's shown as it was written. */
const MOST_COLUMNS = 64;
/** How far a link's address is looked for. */
const LONGEST_ADDRESS = 1000;

/** The tree of `text`. `open`: it's still being written, so what it ends in is shown as what it is becoming. */
export function markdown(text: string, open: boolean): Kid[] {
  return blocks(text.replace(/\r\n?/g, "\n").split("\n"), open, 0);
}

const mark = (tag: Tag, kids: Kid[]): Mark => ({ tag, kids });

// ---- Blocks: paragraphs, headings, rules, code, lists, tables --------------------------------------

const HEADING = /^ {0,3}(#{1,6})[ \t]+(.*)$/;
const RULE = /^ {0,3}(?:(?:-[ \t]*){3,}|(?:\*[ \t]*){3,}|(?:_[ \t]*){3,})$/;
const FENCE = /^([ \t]*)(`{3,}|~{3,})[^`]*$/;
const ITEM = /^([ \t]*)([-*+]|\d{1,9}[.)])(?:([ \t]+)(.*))?$/;
/** The line under a table's head, or the start of one. */
const UNDER = /^[ \t]*\|?[ \t:|-]*$/;
/** The start of a mark that isn't one yet: said nothing of until the next letter says what it is. */
const BEGUN = /^[ \t]*(?:[-*+]{1,2}|\||#{1,6}|`{1,2}|~{1,2})[ \t]*$/;

const blank = (line: string): boolean => line.trim() === "";

function blocks(lines: string[], open: boolean, depth: number): Kid[] {
  const found: Kid[] = [];
  let at = 0;
  while (at < lines.length) {
    const line = lines[at] ?? "";
    if (blank(line)) {
      at += 1;
      continue;
    }
    if (open && at === lines.length - 1 && BEGUN.test(line)) break;

    const fence = FENCE.exec(line);
    if (fence !== null) {
      at = code(lines, at, fence[1] ?? "", fence[2] ?? "", open, found);
      continue;
    }
    if (RULE.test(line)) {
      found.push(mark("hr", []));
      at += 1;
      continue;
    }
    const heading = HEADING.exec(line);
    if (heading !== null) {
      at += 1;
      const level = Math.min((heading[1] ?? "").length + 1, 6) as 2 | 3 | 4 | 5 | 6;
      found.push(mark(`h${level}`, inline(unclosed(heading[2] ?? ""), open && at === lines.length, 0)));
      continue;
    }
    if (depth < DEEPEST && ITEM.test(line)) {
      at = list(lines, at, open, depth, found);
      continue;
    }
    const columns = tableAt(lines, at, open);
    if (columns !== null) {
      at = table(lines, at, columns, open, found);
      continue;
    }

    const from = at;
    do at += 1;
    while (at < lines.length && !ends(lines, at, open, depth));
    const text = lines.slice(from, at).map((part) => part.trimEnd()).join("\n");
    found.push(mark("p", inline(text, open && at === lines.length, 0)));
  }
  return found;
}

/** Whether the line at `at` is no more of the paragraph above it. */
function ends(lines: string[], at: number, open: boolean, depth: number): boolean {
  const line = lines[at] ?? "";
  if (blank(line) || begins(line)) return true;
  if (open && at === lines.length - 1 && BEGUN.test(line)) return true;
  if (depth < DEEPEST && ITEM.exec(line)?.[4]) return true;
  return tableAt(lines, at, open) !== null;
}

const begins = (line: string): boolean => FENCE.test(line) || RULE.test(line) || HEADING.test(line);

/** A heading's words, without the marks some writers close it with. */
function unclosed(text: string): string {
  const words = text.trimEnd();
  let end = words.length;
  while (words[end - 1] === "#") end -= 1;
  return end < words.length && (end === 0 || /[ \t]/.test(words[end - 1] ?? "")) ? words.slice(0, end).trimEnd() : words;
}

/** Whether `line` is made of `letter` alone, and how many. */
function run(line: string, letter: string): number {
  const text = line.trim();
  for (const each of text) if (each !== letter) return 0;
  return text.length;
}

function code(lines: string[], from: number, indent: string, fence: string, open: boolean, found: Kid[]): number {
  const letter = fence[0] ?? "";
  let at = from + 1;
  while (at < lines.length && run(lines[at] ?? "", letter) < fence.length) at += 1;
  const inside = lines.slice(from + 1, at).map((line) => dedent(line, width(indent)));
  // The end of it may be on its way.
  if (open && at === lines.length && run(inside[inside.length - 1] ?? "", letter) > 0) inside.pop();
  found.push(mark("pre", [mark("code", [inside.join("\n")])]));
  return at + 1;
}

/** How far in a line begins, a tab taken as four. */
function width(line: string): number {
  let columns = 0;
  for (const letter of line) {
    if (letter === " ") columns += 1;
    else if (letter === "\t") columns += 4;
    else break;
  }
  return columns;
}

/** `line` without up to `columns` of what it begins with. */
function dedent(line: string, columns: number): string {
  let at = 0;
  for (let gone = 0; gone < columns && (line[at] === " " || line[at] === "\t"); at += 1) gone += line[at] === "\t" ? 4 : 1;
  return line.slice(at);
}

function list(lines: string[], from: number, open: boolean, depth: number, found: Kid[]): number {
  const head = ITEM.exec(lines[from] ?? "");
  const ordered = /\d/.test(head?.[2] ?? "");
  // What stands two further in than the list belongs to its item: models don't always line it up with the item's words.
  const inner = width(head?.[1] ?? "") + 2;
  const items: Kid[] = [];
  let at = from;
  for (;;) {
    const item = ITEM.exec(lines[at] ?? "");
    if (item === null || /\d/.test(item[2] ?? "") !== ordered || width(item[1] ?? "") >= inner) break;
    const words = width(item[1] ?? "") + (item[2] ?? "").length + Math.min((item[3] ?? "").length, 4);
    const body = [item[4] ?? ""];
    at += 1;
    while (at < lines.length) {
      const line = lines[at] ?? "";
      if (blank(line)) {
        const next = past(lines, at);
        if (next === lines.length || width(lines[next] ?? "") < inner) break;
        while (at < next) {
          body.push("");
          at += 1;
        }
      } else if (width(line) >= inner) {
        body.push(dedent(line, words));
        at += 1;
      } else if (ITEM.test(line) || begins(line)) {
        break;
      } else {
        body.push(line.trimStart());
        at += 1;
      }
    }
    items.push(mark("li", blocks(body, open && at === lines.length, depth + 1)));
    const next = past(lines, at);
    if (next === lines.length || !ITEM.test(lines[next] ?? "") || RULE.test(lines[next] ?? "")) break;
    if (/\d/.test(ITEM.exec(lines[next] ?? "")?.[2] ?? "") !== ordered) break;
    at = next;
  }
  const made = mark(ordered ? "ol" : "ul", items);
  if (ordered) made.start = Number.parseInt(head?.[2] ?? "1", 10);
  found.push(made);
  return at;
}

/** The first line from `at` that isn't blank. */
function past(lines: string[], at: number): number {
  let next = at;
  while (next < lines.length && blank(lines[next] ?? "")) next += 1;
  return next;
}

type Column = "left" | "center" | "right";

/** The columns of the table that begins at `at`, or null where none does. */
function tableAt(lines: string[], at: number, open: boolean): Column[] | null {
  const head = lines[at] ?? "";
  if (!head.includes("|")) return null;
  const under = lines[at + 1] ?? "";
  if (!UNDER.test(under)) return null;
  // While it's written, a head comes before the line that makes it one.
  const coming = open && head.trimStart().startsWith("|") && (at + 2 >= lines.length);
  const names = cells(head);
  if (names.length > MOST_COLUMNS) return null;
  const stand = under.includes("-") ? cells(under) : [];
  const whole = under.includes("|") || names.length === 1 ? stand.length === names.length : false;
  if (whole && stand.every((cell) => /^:?-+:?$/.test(cell))) {
    return stand.map((cell) => (cell.endsWith(":") ? (cell.startsWith(":") ? "center" : "right") : "left"));
  }
  return coming ? names.map(() => "left") : null;
}

/** A row's cells: what stands between its bars, but for a bar written `\|`. */
function cells(line: string): string[] {
  let text = line.trim();
  if (text.startsWith("|")) text = text.slice(1);
  const found: string[] = [];
  let from = 0;
  for (let at = 0; at < text.length; at += 1) {
    if (text[at] === "\\") at += 1;
    else if (text[at] === "|") {
      found.push(text.slice(from, at).trim());
      from = at + 1;
    }
  }
  if (from < text.length || found.length === 0) found.push(text.slice(from).trim());
  return found;
}

function table(lines: string[], from: number, columns: Column[], open: boolean, found: Kid[]): number {
  const row = (line: string, tag: "th" | "td", last: boolean): Mark => {
    const said = cells(line);
    // More than the head names: kept, in the last.
    const kept = said.length > columns.length ? [...said.slice(0, columns.length - 1), said.slice(columns.length - 1).join(" | ")] : said;
    return mark(
      "tr",
      kept.map((cell, n) => {
        const made = mark(tag, inline(cell, open && last && n === kept.length - 1, 0));
        const stands = columns[n];
        if (stands === "center" || stands === "right") made.look = stands;
        return made;
      }),
    );
  };
  const head = row(lines[from] ?? "", "th", from >= lines.length - 1);
  const rows: Kid[] = [];
  let at = Math.min(from + 2, lines.length);
  while (at < lines.length && (lines[at] ?? "").includes("|") && !begins(lines[at] ?? "")) {
    if (!(open && at === lines.length - 1 && BEGUN.test(lines[at] ?? ""))) rows.push(row(lines[at] ?? "", "td", at === lines.length - 1));
    at += 1;
  }
  const made = mark("div", [mark("table", [mark("thead", [head]), mark("tbody", rows)])]);
  made.look = "table";
  found.push(made);
  return at;
}

// ---- Within a line: bold, italic, code, links ------------------------------------------------------

const MARKS = /[\\`*_[<]/g;
const PUNCTUATION = /[!-/:-@[-`{-~]/;
const LINE_BREAK = /<br[ \t]{0,8}\/?>/iy;

const spaceAt = (text: string, at: number): boolean => at < 0 || at >= text.length || /\s/.test(text[at] ?? "");
const wordAt = (text: string, at: number): boolean => at >= 0 && at < text.length && /[A-Za-z0-9]/.test(text[at] ?? "");

/** How many of the letter at `at` stand together from there. */
function together(text: string, at: number): number {
  let end = at + 1;
  while (end < text.length && text[end] === text[at]) end += 1;
  return end - at;
}

/** The code in a line, by where it begins: how many marks it has, and where the ones that end it are. */
function codeIn(text: string): Map<number, { size: number; end: number }> {
  const found = new Map<number, { size: number; end: number }>();
  // Where each length of marks stands, so the end of each is found without looking twice.
  const runs = new Map<number, number[]>();
  const order: { at: number; size: number }[] = [];
  for (let at = text.indexOf("`"); at !== -1; ) {
    const size = together(text, at);
    order.push({ at, size });
    const same = runs.get(size);
    if (same === undefined) runs.set(size, [at]);
    else same.push(at);
    at = text.indexOf("`", at + size);
  }
  const seen = new Map<number, number>();
  let past = 0;
  for (const { at, size } of order) {
    if (at < past || text[at - 1] === "\\") continue;
    const same = runs.get(size) ?? [];
    let next = seen.get(size) ?? 0;
    while (next < same.length && (same[next] ?? 0) <= at) next += 1;
    seen.set(size, next);
    const end = same[next];
    if (end === undefined) continue;
    found.set(at, { size, end });
    past = end + size;
  }
  return found;
}

function inline(text: string, open: boolean, depth: number): Kid[] {
  const kids: Kid[] = [];
  const say = (more: string): void => {
    if (more === "") return;
    const last = kids.length - 1;
    const before = kids[last];
    if (typeof before === "string") kids[last] = before + more;
    else kids.push(more);
  };
  if (depth >= DEEPEST) {
    say(text);
    return kids;
  }
  const codes = codeIn(text);
  const lastBreak = text.lastIndexOf("\n");
  // The marks known to have no end from here on, and the next bracket's end: looked for once.
  const endless = new Set<string>();
  let bracket = -1;

  /** Where the `size` marks that end what begins before `from` stand, or -1. */
  const end = (from: number, letter: string, size: number): number => {
    const kind = letter + size;
    if (endless.has(kind)) return -1;
    for (let at = from; at < text.length; at += 1) {
      const each = text[at];
      if (each === "\\") at += 1;
      else if (each === "`") {
        const inside = codes.get(at);
        at += inside === undefined ? together(text, at) - 1 : inside.end + inside.size - 1 - at;
      } else if (each === letter) {
        const count = together(text, at);
        const past = at + count;
        const closes = count >= size && !(size === 1 && count === 2) && !spaceAt(text, at - 1);
        if (closes && !((letter === "_" || size === 1) && wordAt(text, past))) return past - size;
        at = past - 1;
      }
    }
    endless.add(kind);
    return -1;
  };

  let at = 0;
  while (at < text.length) {
    MARKS.lastIndex = at;
    const next = MARKS.exec(text)?.index ?? text.length;
    // A picture is its words, as a link is: the panel fetches nothing. Its "!" waits to see whether it is one. It isn't
    // looked for in what was said already, which would read all of that again at each.
    const bang = next > at && text[next] === "[" && text[next - 1] === "!";
    say(text.slice(at, bang ? next - 1 : next));
    at = next;
    if (at === text.length) break;
    const letter = text[at] ?? "";

    if (letter === "\\") {
      const kept = text[at + 1] ?? "";
      say(PUNCTUATION.test(kept) ? kept : letter + kept);
      at += 2;
      continue;
    }

    if (letter === "<") {
      LINE_BREAK.lastIndex = at;
      const broken = LINE_BREAK.exec(text);
      say(broken === null ? letter : "\n");
      at += broken === null ? 1 : broken[0].length;
      continue;
    }

    if (letter === "[") {
      if (bracket <= at) bracket = text.indexOf("]", at);
      if (bracket === -1) bracket = text.length;
      const address = text[bracket + 1] === "(" ? addressAt(text, bracket + 2) : null;
      if (address === null) {
        say(bang ? "![" : letter);
        at += 1;
        continue;
      }
      const label = text.slice(at + 1, bracket);
      for (const kid of inline(label, false, depth + 1)) {
        if (typeof kid === "string") say(kid);
        else kids.push(kid);
      }
      if (address.words !== "" && address.words !== label) say(label === "" ? address.words : ` (${address.words})`);
      at = address.end + 1;
      continue;
    }

    if (letter === "`") {
      const inside = codes.get(at);
      const size = inside?.size ?? together(text, at);
      if (inside !== undefined) {
        kids.push(mark("code", [codeWords(text.slice(at + size, inside.end))]));
        at = inside.end + size;
      } else if (open && lastBreak < at) {
        if (at + size < text.length) kids.push(mark("code", [text.slice(at + size)]));
        break;
      } else {
        say(text.slice(at, at + size));
        at += size;
      }
      continue;
    }

    // Bold and italic.
    const count = together(text, at);
    const from = at + count;
    if (open && letter === "*" && from === text.length) break;
    const begins = count <= 3 && !spaceAt(text, from) && !((letter === "_" || count === 1) && wordAt(text, at - 1));
    let taken = false;
    for (const size of begins ? (count === 3 ? [3, 2, 1] : [count]) : []) {
      const stop = end(from, letter, size);
      if (stop === -1) continue;
      // Marks this pair doesn't use belong to what is inside it.
      const inside = inline(text.slice(at + size, stop), false, depth + 1);
      kids.push(size === 3 ? mark("strong", [mark("em", inside)]) : mark(size === 2 ? "strong" : "em", inside));
      at = stop + size;
      taken = true;
      break;
    }
    if (taken) continue;
    if (begins && open && letter === "*" && count === 2) {
      kids.push(mark("strong", inline(text.slice(from), true, depth + 1)));
      break;
    }
    say(text.slice(at, from));
    at = from;
  }
  return kids;
}

/** What code says: a line break in it is a space, and one space either side may set it off from its marks. */
function codeWords(text: string): string {
  const words = text.replace(/\n/g, " ");
  return words.length > 2 && words.startsWith(" ") && words.endsWith(" ") && words.trim() !== "" ? words.slice(1, -1) : words;
}

/** A link's address from `from`, and the bracket that ends it, or null where there is none. */
function addressAt(text: string, from: number): { words: string; end: number } | null {
  let inside = 0;
  const most = Math.min(text.length, from + LONGEST_ADDRESS);
  for (let at = from; at < most; at += 1) {
    const letter = text[at];
    if (letter === "\n") return null;
    if (letter === "(") inside += 1;
    if (letter !== ")") continue;
    if (inside === 0) {
      const words = text.slice(from, at).trim();
      const space = words.search(/\s/);
      return { words: space === -1 ? words : words.slice(0, space), end: at };
    }
    inside -= 1;
  }
  return null;
}
