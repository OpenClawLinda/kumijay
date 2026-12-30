// main.ts — the panel's hands. Builds the refs the renderer wants, turns gestures into actions, and
// chooses its transport: the live socket, or `?mock=1`'s scripted fake so the panel can be looked at
// with no server running.
import { fitInput, newestAction, SHORT_FACE, stayAtNewest } from "./face.ts";
import { FakeTransport, WebSocketTransport } from "./transport.ts";
import type { Attachment, ModelView, ServerMessage, Transport } from "./transport.ts";
import { createController } from "./state.ts";
import type { Action, Controller, PanelState } from "./state.ts";
import { devicesKumi, holdBack, insideLive } from "./inside.ts";
import { ModelMenu } from "./menu.ts";
import { SendOrStop } from "./press.ts";
import { renderPanel } from "./render.ts";
import { WayBack } from "./return.ts";
import type { Handlers, Refs } from "./render.ts";

/** Six files and 8 MiB each: enough for a screenshot or a reference render, cheap to base64. */
const MAX_FILES = 5;
const MAX_BYTES = 8 * 1024 * 1024;

const MOCK_MODELS = [
  { id: "anthropic/claude-sonnet-5-6", name: "Claude Sonnet 5.6" },
  { id: "anthropic/claude-sonnet-5-5", name: "Claude Sonnet 5.5", older: true },
];
const mockUsing = (id: string): ModelView => ({ id, name: MOCK_MODELS.find((model) => model.id === id)?.name ?? id, service: "Anthropic" });

/** What `?mock=1` plays, in order, so every region fills in front of you. */
const MOCK_SCRIPT: readonly ServerMessage[] = [
  {
    type: "ready",
    using: mockUsing("anthropic/claude-sonnet-5-6"),
    focus: { kind: "track", name: "Drum bus" },
    daemon: true,
  },
  {
    type: "models",
    using: mockUsing("anthropic/claude-sonnet-5-6"),
    services: [{ id: "anthropic", name: "Anthropic", state: "listed", models: MOCK_MODELS }],
    done: true,
  },
  { type: "text.delta", text: "Routing them now. " },
  { type: "text.delta", text: "Kick, Snare and Hats go to a new group track." },
  { type: "action.started", id: "a1", summary: "Add group track Drum Bus" },
  {
    type: "action.done",
    id: "a1",
    summary: "Added the group track Drum Bus",
    change: "c-17",
    undoable: true,
  },
  { type: "turn.done", usage: { input: 1200, output: 80 } },
];

/** The mock's reply to anything you send it, so Send, Cancel and Undo all show their faces. */
const MOCK_REPLY: readonly ServerMessage[] = [
  { type: "text.delta", text: "Lifting the snare 1.5 dB and listening again." },
  { type: "action.started", id: "a2", summary: "Raise Snare by 1.5 dB" },
  {
    type: "action.done",
    id: "a2",
    summary: "Raised Snare by 1.5 dB",
    change: "c-18",
    undoable: true,
  },
  { type: "turn.done", usage: { input: 900, output: 40 } },
];

/** How long a browser has to read the device's page again before the panel says it couldn't. */
const LEAVING_MS = 1500;

function byId<T extends HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (node === null) throw new Error(`the panel's markup is missing #${id}`);
  return node as T;
}

function collectRefs(): Refs {
  return {
    focus: byId<HTMLElement>("focus"),
    server: byId<HTMLElement>("server"),
    serverLabel: byId<HTMLElement>("server-label"),
    thread: byId<HTMLElement>("thread"),
    actionsWrap: byId<HTMLElement>("actions-wrap"),
    actions: byId<HTMLElement>("actions"),
    input: byId<HTMLTextAreaElement>("input"),
    send: byId<HTMLButtonElement>("send"),
    stop: byId<HTMLButtonElement>("stop"),
    attach: byId<HTMLButtonElement>("attach"),
    files: byId<HTMLInputElement>("files"),
    chips: byId<HTMLElement>("chips"),
    count: byId<HTMLElement>("action-count"),
  };
}

/** Reads one file as base64, chunked so a large image cannot blow the argument stack. */
async function toAttachment(file: File): Promise<Attachment> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let binary = "";
  const chunk = 0x8000;
  for (let offset = 0; offset < bytes.length; offset += chunk) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + chunk));
  }
  return { name: file.name, mime: file.type === "" ? "application/octet-stream" : file.type, dataBase64: btoa(binary) };
}

function chooseTransport(): { transport: Transport; mock: FakeTransport | null } {
  const mode = new URLSearchParams(window.location.search).get("mock");
  const wanted = mode !== null && mode !== "0" && mode !== "false";
  if (wanted) {
    const fake = new FakeTransport();
    return { transport: fake, mock: fake };
  }
  return { transport: new WebSocketTransport(devicesKumi()), mock: null };
}

function boot(): void {
  const refs = collectRefs();
  const { transport, mock } = chooseTransport();
  const controller: Controller = createController(transport);

  let attachments: Attachment[] = [];

  if (insideLive()) {
    refs.files.remove();
    holdBack();
  }

  const face = window.matchMedia(SHORT_FACE);

  const isShort = (): boolean => face.matches;
  const thread = stayAtNewest(refs.thread, () => true, () => refs.thread.scrollHeight);
  const actions = stayAtNewest(refs.actions, isShort, () => {
    const rows = refs.actions.children as HTMLCollectionOf<HTMLElement>;
    const newest = rows[newestAction(controller.getState().actions)];
    return newest === undefined ? 0 : newest.offsetTop - (rows[0]?.offsetTop ?? 0);
  });
  const menu = new ModelMenu(
    {
      button: byId<HTMLButtonElement>("model"),
      box: byId<HTMLElement>("models"),
      find: byId<HTMLInputElement>("model-find"),
      why: byId<HTMLElement>("models-why"),
      list: byId<HTMLElement>("models-list"),
      more: byId<HTMLButtonElement>("models-more"),
    },
    (action) => {
      // What is said of a switch is where the newest is.
      if (action.kind === "choose") thread.showAgain();
      controller.dispatch(action);
      if (mock !== null && action.kind === "choose") mock.emit({ type: "model", using: mockUsing(action.model) });
    },
  );
  let shownAction: string | undefined;
  let shownLink = "";

  const way = new WayBack({
    device: devicesKumi() !== null,
    unsent: () => refs.input.value.trim() !== "" || attachments.length > 0,
    // The device's page is this very file, which Kumi writes anew: read again, it waits for the next Kumi, or has it.
    back: () => window.location.reload(),
    later: (then) => setTimeout(then, LEAVING_MS),
    tell: (back) => controller.dispatch({ kind: "back", back }),
  });

  const render = (state: PanelState): void => {
    renderPanel(refs, state, attachments, handlers, face.matches);
    menu.draw(state);
    // News of the link is shown even to someone who scrolled up: it says what to do.
    const link = `${state.server} ${state.back ?? ""}`;
    if (link !== shownLink && state.server !== "running") thread.showAgain();
    else thread.show();
    shownLink = link;
    const newest = state.actions[newestAction(state.actions)]?.id;
    if (newest === shownAction) actions.show();
    else actions.showAgain();
    shownAction = newest;
  };

  const fit = (): void => fitInput(refs.input, face.matches);

  const buttons = new SendOrStop();

  /** Puts back what Kumi may never have got, above whatever was typed since. */
  const putBack = ({ text, attachments: files }: NonNullable<PanelState["unsent"]>): void => {
    refs.input.value = [text, refs.input.value].filter((each) => each.trim() !== "").join("\n\n");
    attachments = [...files, ...attachments.filter((each) => !files.some(({ name }) => name === each.name))];
    fit();
  };

  const submit = (): void => {
    const text = refs.input.value;
    if (text.trim() === "" && attachments.length === 0) return;
    if (controller.getState().server !== "running") return;
    // What you ask is what you want to see, wherever you had scrolled to.
    thread.showAgain();
    controller.dispatch({ kind: "submit", text, attachments });
    refs.input.value = "";
    fit();
    attachments = [];
    // It asked for the list of models, which has the keyboard now.
    if (controller.getState().menu !== null) return;
    if (mock !== null) mock.play(MOCK_REPLY, 700);
    refs.input.focus();
  };

  const handlers: Handlers = {
    onSubmit: submit,
    onCancel: () => {
      controller.dispatch({ kind: "cancel" } satisfies Action);
      if (mock !== null) mock.stop();
    },
    onUndo: (change) => controller.dispatch({ kind: "undo", change }),
    onSignedIn: () => controller.dispatch({ kind: "signed-in" }),
    onAttach: () => {
      // Asked at the press as well: what says this is Live may have come after the page did.
      if (!insideLive()) {
        refs.files.click();
        return;
      }
      thread.showAgain();
      controller.dispatch({ kind: "attach-off" });
    },
    onFiles: (files) => {
      void (async () => {
        for (const file of [...files]) {
          if (attachments.length >= MAX_FILES) break;
          if (file.size > MAX_BYTES) {
            console.warn(`${file.name} is larger than ${MAX_BYTES} bytes and was left out`);
            continue;
          }
          if (attachments.some((attachment) => attachment.name === file.name)) continue;
          attachments = [...attachments, await toAttachment(file)];
        }
        refs.files.value = "";
        render(controller.getState());
        way.edited();
      })();
    },
    onRemoveAttachment: (name) => {
      attachments = attachments.filter((attachment) => attachment.name !== name);
      render(controller.getState());
      way.edited();
    },
    onBack: () => way.go(),
  };

  refs.input.addEventListener("keydown", (event: KeyboardEvent) => {
    if (event.key !== "Enter" || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    // A held Enter, which may have begun on Send or Stop, asks nothing.
    if (event.repeat) return;
    buttons.forget();
    submit();
  });
  refs.input.addEventListener("input", () => {
    buttons.forget();
    fit();
    way.edited();
  });
  face.addEventListener("change", () => {
    fit();
    render(controller.getState());
  });
  refs.attach.addEventListener("click", () => handlers.onAttach());
  refs.files.addEventListener("change", () => {
    if (refs.files.files !== null) handlers.onFiles(refs.files.files);
  });
  refs.send.addEventListener("click", (event: MouseEvent) => {
    // Held back, the click submits nothing.
    if (!buttons.pressed("send", event)) event.preventDefault();
  });
  refs.stop.addEventListener("click", (event: MouseEvent) => {
    if (buttons.pressed("stop", event)) handlers.onCancel();
  });
  refs.input.form?.addEventListener("submit", (event: Event) => {
    event.preventDefault();
    handlers.onSubmit();
  });

  let unsent: PanelState["unsent"] = null;
  controller.subscribe((state) => {
    if (state.unsent !== unsent && state.unsent !== null) putBack(state.unsent);
    unsent = state.unsent;
  });
  // Words come many times a frame, and a long answer is read whole each time: drawn once a frame is as often as anyone sees.
  let due = false;
  let cost = 0;
  const draw = (): void => {
    if (!due) return;
    due = false;
    const from = performance.now();
    render(controller.getState());
    cost = performance.now() - from;
  };
  controller.subscribe(() => {
    if (due) return;
    due = true;
    // One that takes long to draw is drawn less often, so the text box answers at once however long the answer.
    if (cost < 8) window.requestAnimationFrame(draw);
    else setTimeout(() => window.requestAnimationFrame(draw), cost * 2);
    // A page that isn't shown gets no frames, and must still be right when it is.
    setTimeout(draw, 250 + cost * 2);
  });
  let link = controller.getState().server;
  controller.subscribe(({ server }) => {
    if (server === link) return;
    link = server;
    if (server === "running") way.here();
    if (server === "not-running" || server === "unauthorized") way.gone();
  });
  render(controller.getState());

  if (mock !== null) {
    mock.openNow();
    mock.play(MOCK_SCRIPT, 420);
  }
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", boot);
} else {
  boot();
}