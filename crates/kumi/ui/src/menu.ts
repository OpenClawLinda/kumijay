// menu.ts — the model in the header, and the list under it. The list is the page's own: a <select> is a menu of the
// system's on macOS, which Live may not survive (inside.ts). The keyboard stays on the list, or in its box, and
// aria-activedescendant says which model it is at.
import { hasFind, olderOnes, shortName, shown } from "./models.ts";
import type { Step } from "./models.ts";
import { element } from "./render.ts";
import type { Action, PanelState } from "./state.ts";
import type { ModelRow, Service } from "./transport.ts";

export interface MenuRefs {
  button: HTMLButtonElement;
  box: HTMLElement;
  find: HTMLInputElement;
  why: HTMLElement;
  list: HTMLElement;
  more: HTMLButtonElement;
}

const STEPS: Record<string, Step> = { ArrowDown: "next", ArrowUp: "previous", Home: "first", End: "last" };

export class ModelMenu {
  private readonly refs: MenuRefs;
  private readonly dispatch: (action: Action) => void;
  /** What was drawn last: the list is made again only when something in it changed, so a press on it lands. */
  private drawn: unknown[] = [];
  private open = false;
  private at: string | null = null;

  constructor(refs: MenuRefs, dispatch: (action: Action) => void) {
    this.refs = refs;
    this.dispatch = dispatch;
    const { button, box, find, list, more } = refs;
    button.addEventListener("click", () => dispatch({ kind: this.open ? "menu-close" : "menu-open" }));
    more.addEventListener("click", () => dispatch({ kind: "menu-more" }));
    find.addEventListener("input", () => dispatch({ kind: "menu-find", find: find.value }));
    list.addEventListener("keydown", (event) => this.key(event, true));
    find.addEventListener("keydown", (event) => this.key(event, false));
    more.addEventListener("keydown", (event) => {
      if (event.key === "Escape") this.key(event, false);
    });
    // Whatever else is pressed, or the keyboard goes to, puts the list away.
    const elsewhere = (to: EventTarget | null): void => {
      if (this.open && to !== null && !box.contains(to as Node) && !button.contains(to as Node)) dispatch({ kind: "menu-close" });
    };
    window.addEventListener("pointerdown", (event) => elsewhere(event.target));
    box.addEventListener("focusout", (event) => elsewhere(event.relatedTarget));
  }

  /** In the box, Home and End are the text's. */
  private key(event: KeyboardEvent, inList: boolean): void {
    if (event.isComposing) return;
    const step = STEPS[event.key];
    if (event.key === "Escape") this.dispatch({ kind: "menu-close" });
    else if (event.key === "Enter") {
      if (!event.repeat && this.at !== null) this.dispatch({ kind: "choose", model: this.at });
    } else if (step !== undefined && (inList || step === "next" || step === "previous")) this.dispatch({ kind: "menu-step", step });
    else return;
    event.preventDefault();
  }

  draw(state: PanelState): void {
    const what = [state.using, state.services, state.listed, state.menu, state.choosing, state.login, state.server];
    if (what.every((each, n) => each === this.drawn[n]) && this.drawn.length > 0) return;
    this.drawn = what;
    const { button, box, find, why, list, more } = this.refs;
    const { menu } = state;

    this.drawButton(state);
    const [was, had] = [this.open, find.hidden];
    this.open = menu !== null;
    this.at = menu?.at ?? null;
    box.hidden = menu === null;
    if (menu === null) {
      const focused = document.activeElement;
      if (was && (focused === find || focused === list || focused === more)) button.focus();
      return;
    }

    box.setAttribute("aria-busy", String(state.choosing !== null));
    if (find.value !== menu.find) find.value = menu.find;
    find.hidden = !hasFind(state);
    why.hidden = menu.wrong === "";
    why.textContent = menu.wrong;
    const older = olderOnes(state);
    more.hidden = older === 0 || menu.find !== "";
    more.textContent = menu.all ? "Hide older models" : `Show ${older} older model${older === 1 ? "" : "s"}`;
    this.drawList(state);
    // The box comes and goes with how many models there are, and the keyboard with it.
    if (!was || had !== find.hidden) (find.hidden ? list : find).focus();
  }

  private drawButton({ using, services, listed, server, menu }: PanelState): void {
    const { button } = this.refs;
    button.textContent = "";
    button.disabled = server !== "running";
    button.setAttribute("aria-expanded", String(menu !== null));
    if (using !== null) {
      const name = shortName(using);
      button.append(element("span", "model-service", using.service), element("span", "model-name", name));
      button.setAttribute("aria-label", `Model: ${using.service}, ${name}. Change it`);
      return;
    }
    const none = listed && services.length === 0;
    button.append(element("span", none ? "model-name model-none" : "model-name", none ? "Not signed in" : "Choose a model"));
    button.removeAttribute("aria-label");
  }

  private drawList(state: PanelState): void {
    const { find, list } = this.refs;
    const { menu, listed, services, login } = state;
    list.textContent = "";
    let at: HTMLElement | null = null;
    let count = 0;
    const groups = shown(state);
    for (const { service, models } of groups) {
      const group = element("div", "models-group");
      const head = element("div", "models-service");
      head.id = `models-of-${count}`;
      head.append(element("b", undefined, service.name));
      group.setAttribute("role", "group");
      group.setAttribute("aria-labelledby", head.id);
      group.append(head, ...stateOf(service));
      for (const model of models) {
        const row = this.row(state, service, model);
        row.id = `model-${count}`;
        count += 1;
        if (model.id === menu?.at) at = row;
        group.append(row);
      }
      list.append(group);
    }
    if (menu?.find.trim() !== "" && count === 0) list.append(element("p", "models-note", "No model by that name."));
    else if (services.length === 0 && listed) list.append(element("p", "models-note", "No AI service yet. To sign in, type this in a terminal:"), element("code", "command", login));
    else if (services.length === 0) list.append(element("p", "models-note", "Looking for your models…"));
    for (const each of [list, find]) {
      if (at === null) each.removeAttribute("aria-activedescendant");
      else each.setAttribute("aria-activedescendant", at.id);
    }
    at?.scrollIntoView({ block: "nearest" });
  }

  private row({ using, menu, choosing }: PanelState, service: Service, model: ModelRow): HTMLElement {
    const inUse = model.id === using?.id;
    const row = element("div", "models-row");
    row.dataset.at = String(model.id === menu?.at);
    row.dataset.asked = String(model.id === choosing);
    row.setAttribute("role", "option");
    row.setAttribute("aria-selected", String(inUse));
    const tick = element("span", "models-tick", inUse ? "✓" : "");
    tick.setAttribute("aria-hidden", "true");
    row.append(tick, element("span", "models-name", shortName({ name: model.name, service: service.name })));
    if (model.detail !== undefined) row.append(element("span", "models-detail", model.detail));
    if (model.id === choosing) row.append(element("span", "models-now", "switching…"));
    else if (inUse) row.append(element("span", "models-now", "in use"));
    row.addEventListener("click", () => this.dispatch({ kind: "choose", model: model.id }));
    return row;
  }
}

/** What there is to say of a service beside its models, or in their place. */
function stateOf({ name, state, models, login }: Service): HTMLElement[] {
  const note = (text: string): HTMLElement => element("p", "models-note", text);
  if (state === "reading") return [note("Asking for its models…")];
  if (state === "unread") return [note(`${name} couldn't be asked for its models. Open this list again to try again.`)];
  if (state === "listed") return models.length === 0 ? [note("It lists no models for this sign-in.")] : [];
  if (login === undefined) return [note(`${name} doesn't take the key Kumi has for it (apiKey in Kumi's settings.json).`)];
  return [note(`${name} doesn't take this sign-in any more. To sign in again, type this in a terminal:`), element("code", "command", login)];
}
