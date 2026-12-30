// models.ts — which model Kumi talks to, and the ones that can be chosen, in the words the panel shows. No DOM: state.ts
// keeps what is here, menu.ts puts it on the page, and test/models.test.mjs reads both.
import type { ModelRow, ModelView, Service } from "./transport.ts";

/** The open list. */
export interface Menu {
  /** Whether the older models are shown too. */
  all: boolean;
  find: string;
  /** The model the keyboard is at, by its id. */
  at: string | null;
  /** Why the last choice didn't become the model in use. */
  wrong: string;
}

export interface Models {
  /** The model the next message goes to, or null while there is none. */
  using: ModelView | null;
  services: Service[];
  /** Whether every service has answered: with none here, there is none. */
  listed: boolean;
  menu: Menu | null;
  /** The model asked for and not in use yet, by its id. */
  choosing: string | null;
}

/** With more models than this shown there is a box to find one in. */
const MANY = 8;

/** A model's name under its service's: "Opus 5.5", where the service is Claude and calls it "Claude Opus 5.5". */
export function shortName({ name, service }: Pick<ModelView, "name" | "service">): string {
  return name.startsWith(`${service} `) ? name.slice(service.length + 1) : name;
}

export interface Shown {
  service: Service;
  models: ModelRow[];
}

/** What the list shows: the newest of each model and the one in use, all of them, or the ones that were looked for. */
export function shown({ services, using, menu }: Models): Shown[] {
  const find = menu?.find.trim().toLowerCase() ?? "";
  const wanted = (service: Service, model: ModelRow): boolean =>
    find === "" ? menu?.all === true || model.older !== true || model.id === using?.id : `${service.name} ${model.name}`.toLowerCase().includes(find);
  return services
    .map((service) => ({ service, models: service.models.filter((model) => wanted(service, model)) }))
    .filter(({ models }) => find === "" || models.length > 0);
}

export const rowsOf = (state: Models): ModelRow[] => shown(state).flatMap(({ models }) => models);

/** The older models there are to show, or to hide again. */
export function olderOnes({ services, using }: Models): number {
  return services.flatMap(({ models }) => models).filter((model) => model.older === true && model.id !== using?.id).length;
}

export function hasFind(state: Models): boolean {
  return state.menu !== null && (state.menu.find !== "" || rowsOf({ ...state, menu: { ...state.menu, find: "" } }).length > MANY);
}

/** The list with the keyboard on a model it shows: where it was, on the one in use, or on the first. */
export function settled<State extends Models>(state: State): State {
  if (state.menu === null) return state;
  const rows = rowsOf(state);
  const at = [state.menu.at, state.using?.id].find((id) => rows.some((row) => row.id === id)) ?? rows[0]?.id ?? null;
  return at === state.menu.at ? state : { ...state, menu: { ...state.menu, at } };
}

export type Step = "next" | "previous" | "first" | "last";

/** The model a step from the one the keyboard is at leads to; past the end is the start. */
export function stepped(state: Models, step: Step): string | null {
  const rows = rowsOf(state);
  const here = rows.findIndex((row) => row.id === state.menu?.at);
  const to = { next: here + 1, previous: here - 1, first: 0, last: -1 }[step];
  return rows.at(to % rows.length)?.id ?? null;
}

/** What the services say now, over what they said before: one asked again keeps what it had until it answers. */
export function merged(before: Service[], now: Service[]): Service[] {
  return now.map((service) => {
    const had = before.find(({ id }) => id === service.id);
    return service.state === "reading" && had !== undefined ? had : service;
  });
}

const sentence = (text: string): string => (/[.!?…]$/.test(text.trim()) ? text.trim() : `${text.trim()}.`);

/** What is said of another model. `answering`: an answer is being written. `talked`: there is a conversation. */
export function saidOfChange(
  from: ModelView | null,
  to: ModelView,
  { answering, talked, chosen, note }: { answering: boolean; talked: boolean; chosen: boolean; note?: string },
): string {
  const name = shortName(to);
  // With no model Kumi takes one for the prompt it was asked, and the answer is that one's.
  if (from === null && answering && !chosen) return `Kumi took ${name} for this answer. You can change it at the top right.`;
  const said = [`Kumi talks to ${name} from your next message.`];
  if (answering && from !== null) said.unshift(`This answer finishes with ${shortName(from)}.`);
  if (talked) said.push("The conversation goes on.");
  if (chosen && to.pinned === true) said.push("KUMI_MODEL is set, so this lasts until Kumi closes.");
  if (note !== undefined) said.push(sentence(note));
  return said.join(" ");
}

/** Why the model is still the one it was. */
export function saidOfFailure({ services }: Models, id: string | undefined, why: string, using: ModelView | null): string {
  if (id === undefined) return `Kumi couldn't look for your models: ${sentence(why)}`;
  const service = services.find(({ models }) => models.some((model) => model.id === id));
  const name = service?.models.find((model) => model.id === id)?.name ?? id;
  const still = using === null ? "" : ` Kumi still talks to ${shortName(using)}.`;
  return `Couldn't switch to ${shortName({ name, service: service?.name ?? "" })}: ${sentence(why)}${still}`;
}
