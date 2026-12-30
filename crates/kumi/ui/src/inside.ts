// inside.ts — the panel in Live. Max runs the browser of its `jweb` box in Live's own process, so what opens a window, a
// menu or a question of the system's there can take Live down with it, and an unsaved Set with that: Attach did
// (test/inside-live.test.mjs). Nothing here asks for one.

/** The Kumi that serves the panel, as the device's page knows it (src/serve/ui/waiting.html). */
export interface Kumi {
  /** Where the panel talks to it, token and all. */
  ws: string;
  /** Says whether it is there, and whether another panel has it. */
  look(then: (what: "free" | "busy" | "gone") => void): void;
}

/** That Kumi, where the panel is in the page a device opens, and null in a browser that loaded it from Kumi's address. */
export const devicesKumi = (): Kumi | null => (window as { kumi?: Kumi | null }).kumi ?? null;

/** Whether this page is in one of Kumi's devices: in the page a device opens, or given what Max gives a page. */
export const insideLive = (): boolean => devicesKumi() !== null || "max" in window;

/** Keeps what the browser would do of its own from the page: its menu, its print window, a drag of words out of
 * it, and a dropped file in its place. */
export function holdBack(): void {
  for (const type of ["contextmenu", "dragstart", "dragover", "drop"]) window.addEventListener(type, (event) => event.preventDefault());
  window.addEventListener("keydown", (event) => {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "p") event.preventDefault();
  });
}
