// render.ts — state to pixels. Four regions, in a fixed order: header, thread,
// action rows, composer. Everything is written with textContent, never innerHTML, so a summary from
// the DAW can never become markup; Kumi's own words go through markdown.ts and draw.ts, which keep to that.
import { place, Written } from "./draw.ts";
import { markdown } from "./markdown.ts";
import type { Back } from "./return.ts";
import { isEmptyThread, wantsSignIn } from "./state.ts";
import type { ActionRow, PanelError, PanelState, ServerStatus, ThreadRow } from "./state.ts";
import type { Attachment } from "./transport.ts";

export interface Refs {
  focus: HTMLElement;
  server: HTMLElement;
  serverLabel: HTMLElement;
  thread: HTMLElement;
  actionsWrap: HTMLElement;
  actions: HTMLElement;
  input: HTMLTextAreaElement;
  send: HTMLButtonElement;
  stop: HTMLButtonElement;
  attach: HTMLButtonElement;
  files: HTMLInputElement;
  chips: HTMLElement;
  count: HTMLElement;
}

export interface Handlers {
  onSubmit(): void;
  onCancel(): void;
  onUndo(change: string): void;
  onSignedIn(): void;
  onAttach(): void;
  onFiles(files: FileList): void;
  onRemoveAttachment(name: string): void;
  onBack(): void;
}

const SERVER_LABEL: Record<ServerStatus, string> = {
  connecting: "connecting",
  running: "connected",
  "not-running": "server not running",
  unauthorized: "token stale",
  busy: "open elsewhere",
  lost: "link lost",
};

export function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className !== undefined) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function replaceChildren(parent: HTMLElement, fragment: DocumentFragment): void {
  parent.textContent = "";
  parent.append(fragment);
}

function clockTime(at: string | null): string {
  if (at === null) return "";
  const when = new Date(at);
  if (Number.isNaN(when.getTime())) return "";
  const hours = String(when.getHours()).padStart(2, "0");
  const minutes = String(when.getMinutes()).padStart(2, "0");
  return `${hours}:${minutes}`;
}

/** What you asked, as you typed it. */
function yourRow(text: string): HTMLElement {
  const item = element("li", "bubble bubble-you");
  item.append(element("span", "bubble-who", "you"));
  item.append(element("p", "bubble-text", text));
  return item;
}

interface Answer {
  item: HTMLElement;
  written: Written;
  text: string;
}

function answerRow(): Answer {
  const item = element("li", "bubble bubble-kumi");
  item.append(element("span", "bubble-who", "kumi"));
  const written = new Written("div", "bubble-text md");
  item.append(written.node);
  return { item, written, text: "" };
}

/** The answer being written, and the rows of the thread already on the page: what was said doesn't change. */
let writing: Answer | null = null;
const said = new WeakMap<ThreadRow, HTMLElement>();

function threadRow(row: ThreadRow): HTMLElement {
  const there = said.get(row);
  if (there !== undefined) return there;
  let item: HTMLElement;
  if (row.role === "you") {
    item = yourRow(row.text);
  } else if (row.role === "note") {
    item = element("li", "switched", row.text);
  } else {
    // The one that was being written stays where it is, and only ends.
    const answer = writing !== null && row.text.startsWith(writing.text) ? writing : answerRow();
    if (answer === writing) writing = null;
    answer.written.draw(markdown(row.text, false));
    item = answer.item;
  }
  said.set(row, item);
  return item;
}

function writingRow(text: string): HTMLElement {
  writing ??= answerRow();
  writing.text = text;
  writing.written.draw(markdown(text, true));
  return writing.item;
}

function notice(text: string, className = "notice"): HTMLElement {
  return element("li", `notice ${className}`, text);
}

function errorRow(error: PanelError): HTMLElement {
  const item = element("li", "notice notice-error");
  item.append(element("span", "notice-tag", error.kind === "model" ? "The model wasn't changed" : `Error · ${error.kind}`));
  item.append(element("p", "notice-text", error.message));
  return item;
}

/** The exact command, in a copyable line: the state a producer sees before the server is up. */
function serverDownRow(start: string): HTMLElement {
  const item = element("li", "notice notice-down");
  item.append(element("span", "notice-tag", "Kumi's server isn't running"));
  item.append(element("p", "notice-text", "Start it in a terminal, then open the panel again:"));
  const command = element("code", "command", start);
  item.append(command);
  return item;
}

/** Kumi is there, and another panel has it: nothing to start, only something to close. */
function busyRow(): HTMLElement {
  const item = element("li", "notice notice-down");
  item.append(element("span", "notice-tag", "Kumi's panel is already open"));
  item.append(
    element("p", "notice-text", "One panel at a time: it's open in another device or window. Close that one and this one connects by itself."),
  );
  return item;
}

/** The server is gone, and so is its address: only the device's own page finds the next one. */
function backRow(back: Back, start: string, handlers: Handlers): HTMLElement {
  const item = element("li", "notice notice-down");
  item.append(element("span", "notice-tag", "Kumi has stopped or restarted"));
  if (back === "reload") {
    item.append(element("p", "notice-text", "Press Reload on Kumi Panel, or delete Kumi Panel Strip and add it again. If Kumi isn't running, start it first:"));
    item.append(element("code", "command", start));
    return item;
  }
  item.append(element("p", "notice-text", "What you typed is still in the box. Copy it first if you want to keep it."));
  const go = element("button", "notice-go", "Open the panel again");
  go.type = "button";
  go.addEventListener("click", () => handlers.onBack());
  item.append(go);
  return item;
}

/** Kumi has nothing to answer with: how to sign this very Kumi in, and to have it look once that is done. */
function signInRow(state: PanelState, handlers: Handlers): HTMLElement {
  const item = element("li", "notice notice-down notice-sign-in");
  item.append(element("span", "notice-tag", "Kumi needs an AI service"));
  const missed = state.signIn === "not-found";
  item.append(element("p", "notice-text", missed ? "Kumi doesn't see a sign-in yet. Type this in a terminal:" : "To sign in, type this in a terminal:"));
  item.append(element("code", "command", state.login));
  const go = element("button", "notice-go", "I’ve signed in");
  go.type = "button";
  go.disabled = state.signIn === "looking";
  go.addEventListener("click", () => handlers.onSignedIn());
  item.append(go);
  return item;
}

/** Attach was pressed inside Live, where the browser's file window can end Live (inside.ts). */
function attachOffRow(): HTMLElement {
  const item = element("li", "notice");
  item.append(element("span", "notice-tag", "Attach is off inside Live"));
  item.append(element("p", "notice-text", "The window for choosing a file can crash Live. To send a file, run Kumi in a terminal without --panel and drag it in there."));
  return item;
}

function tokenStaleRow(): HTMLElement {
  const item = element("li", "notice notice-error");
  item.append(element("span", "notice-tag", "Error · auth"));
  item.append(element("p", "notice-text", "The token in ui.json has changed. Reopen the panel from its url."));
  return item;
}

function emptyRow(): HTMLElement {
  const item = element("li", "notice notice-empty");
  item.append(element("span", "notice-tag", "Nothing here yet"));
  item.append(element("p", "notice-text", "Ask for a change; Kumi's answer and its actions land here."));
  return item;
}

function actionRow(row: ActionRow, handlers: Handlers): HTMLElement {
  const item = element("li", "action");
  item.dataset.status = row.status;

  item.append(element("span", "action-mark"));
  item.append(element("span", "action-summary", row.summary));

  const at = clockTime(row.at);
  if (at !== "") item.append(element("span", "action-when", at));

  if (row.undoable && row.change !== null) {
    const undo = element("button", "undo", row.undoing ? "Undoing…" : "Undo");
    undo.type = "button";
    undo.disabled = row.undoing;
    undo.dataset.change = row.change;
    undo.setAttribute("aria-label", `Undo: ${row.summary}`);
    undo.addEventListener("click", () => handlers.onUndo(row.change ?? ""));
    item.append(undo);
  }
  return item;
}

function renderChips(refs: Refs, attachments: readonly Attachment[], handlers: Handlers): void {
  refs.chips.textContent = "";
  if (attachments.length === 0) {
    refs.chips.dataset.empty = "true";
    return;
  }
  refs.chips.dataset.empty = "false";
  for (const attachment of attachments) {
    const chip = element("span", "chip");
    chip.append(element("span", "chip-name", attachment.name));
    const drop = element("button", "chip-drop", "×");
    drop.type = "button";
    drop.setAttribute("aria-label", `Remove ${attachment.name}`);
    drop.addEventListener("click", () => handlers.onRemoveAttachment(attachment.name));
    chip.append(drop);
    refs.chips.append(chip);
  }
}

/**
 * Draws the whole panel from one state. Cheap enough to redraw on every message: a device strip shows
 * a handful of rows, and of the thread only what changed is drawn. A `short` face (face.ts) shows one of Send and Stop.
 */
export function renderPanel(
  refs: Refs,
  state: PanelState,
  attachments: readonly Attachment[],
  handlers: Handlers,
  short: boolean,
): void {
  // Header: title is static markup; focus and the server dot live here.
  refs.focus.textContent = state.focus === null ? "no focus" : `${state.focus.kind} · ${state.focus.name}`;
  refs.focus.title = refs.focus.textContent;
  refs.server.dataset.status = state.server;
  refs.serverLabel.textContent = SERVER_LABEL[state.server];

  // Thread.
  const thread: HTMLElement[] = [];
  if (isEmptyThread(state)) thread.push(emptyRow());
  for (const row of state.thread) thread.push(threadRow(row));
  if (state.streaming !== null) thread.push(writingRow(state.streaming));
  else writing = null;
  // What became of the link comes last, where the newest text is.
  if (state.back !== null) thread.push(backRow(state.back, state.start, handlers));
  else if (state.server === "not-running") thread.push(serverDownRow(state.start));
  else if (state.server === "unauthorized") thread.push(tokenStaleRow());
  if (state.server === "busy") thread.push(busyRow());
  const signIn = wantsSignIn(state);
  if (state.switched !== "") thread.push(element("li", "switched", state.switched));
  // Without a service, that there is no model is no news.
  if (state.error !== null && state.server !== "unauthorized" && !(signIn && state.error.kind === "no-model")) thread.push(errorRow(state.error));
  if (signIn) thread.push(signInRow(state, handlers));
  if (state.attachOff) thread.push(attachOffRow());
  if (state.cancelled) thread.push(notice("Cancelled.", "notice-cancelled"));
  place(refs.thread, thread);

  // Action rows.
  const actions = document.createDocumentFragment();
  for (const row of state.actions) actions.append(actionRow(row, handlers));
  replaceChildren(refs.actions, actions);
  refs.actions.hidden = state.actions.length === 0;
  refs.actionsWrap.hidden = state.actions.length === 0;
  refs.count.textContent = state.actions.length === 0 ? "" : String(state.actions.length);

  // Composer.
  renderChips(refs, attachments, handlers);
  const ready = state.server === "running";
  refs.send.disabled = !ready;
  refs.attach.disabled = !ready;
  // A short face has room for one of Send and Stop (style.css). The one that goes leaves the keyboard to the text box:
  // left to the browser it would be nowhere, and on the other one an Enter still held would press it.
  const focused = document.activeElement;
  refs.stop.hidden = !state.inflight;
  refs.send.dataset.answering = String(state.inflight);
  if (state.inflight ? short && focused === refs.send : focused === refs.stop) refs.input.focus();
  refs.input.placeholder = state.inflight ? "Kumi is working…" : "Ask Kumi…";
}