// draw.ts — puts what markdown.ts read on the page, with createElement and text nodes only, and changes no more of it than
// changed. An answer is drawn again on every frame while it's written: what is already there stays, so a word being selected
// stays selected, and a table scrolled sideways stays where it is (test/draw.test.mjs).
import type { Kid, Mark } from "./markdown.ts";

/** One answer on the page. */
export class Written {
  readonly node: HTMLElement;
  private kids: Kid[] = [];

  constructor(tag: keyof HTMLElementTagNameMap, className: string) {
    this.node = document.createElement(tag);
    this.node.className = className;
  }

  draw(kids: Kid[]): void {
    change(this.node, this.kids, kids);
    this.kids = kids;
  }
}

function made(kid: Kid): Node {
  if (typeof kid === "string") return document.createTextNode(kid);
  const node = document.createElement(kid.tag);
  if (kid.look !== undefined) node.className = `md-${kid.look}`;
  if (kid.start !== undefined) (node as HTMLOListElement).start = kid.start;
  for (const inside of kid.kids) node.appendChild(made(inside));
  return node;
}

const same = (a: Mark, b: Mark): boolean => a.tag === b.tag && a.look === b.look && a.start === b.start;

function change(node: Node, before: Kid[], after: Kid[]): void {
  for (let n = 0; n < after.length; n += 1) {
    const [was, is] = [before[n], after[n] as Kid];
    const there = node.childNodes[n];
    if (was === undefined || there === undefined) {
      node.appendChild(made(is));
    } else if (typeof was === "string" && typeof is === "string") {
      if (was === is) continue;
      if (is.startsWith(was)) (there as Text).appendData(is.slice(was.length));
      else (there as Text).data = is;
    } else if (typeof was !== "string" && typeof is !== "string" && same(was, is)) {
      change(there, was.kids, is.kids);
    } else {
      (there as ChildNode).replaceWith(made(is));
    }
  }
  for (let extra = before.length; extra > after.length; extra -= 1) node.lastChild?.remove();
}

/** Makes `nodes` what `parent` holds, in order. One that stays isn't taken off the page: what it is scrolled to would go. */
export function place(parent: HTMLElement, nodes: readonly HTMLElement[]): void {
  const stay = new Set<Node>(nodes);
  for (const node of [...parent.childNodes]) if (!stay.has(node)) node.remove();
  nodes.forEach((node, n) => {
    const there = parent.childNodes[n] ?? null;
    if (there !== node) parent.insertBefore(node, there);
  });
}
