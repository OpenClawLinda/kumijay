// face.ts — what the panel does differently on a face as short as a device's in Live, with no DOM of its own: the
// renderer and main.ts hand it the elements (test/short-face.test.mjs).
import type { ActionRow } from "./state.ts";

/** A face shorter than the tall layout needs (`.panel`'s min-height). style.css lays it out under the same query. */
export const SHORT_FACE = "(max-height: 319px)";

/**
 * Which row is the newest action, or -1. The history comes newest first and each row of it says when; what Kumi does
 * after that is added at the end, with no time.
 */
export function newestAction(actions: readonly ActionRow[]): number {
  if (actions.length === 0) return -1;
  return actions[actions.length - 1]?.at === null ? actions.length - 1 : 0;
}

/**
 * Keeps a scrolling box at its newest (where `stays`) until someone scrolls away from it. What they did is remembered,
 * not worked out from where the box is: a resize moves that too, and nobody scrolled. `newest` is the scrollTop that
 * shows it (one past the end is the end).
 */
export function stayAtNewest(
  box: HTMLElement,
  stays: () => boolean,
  newest: () => number,
): { show(): void; showAgain(): void } {
  let staying = true;
  let size = "";
  const sized = (): string => `${box.clientWidth} ${box.clientHeight} ${box.scrollHeight}`;
  const show = (): void => {
    if (stays() && staying) box.scrollTop = newest();
    size = sized();
  };
  let fitting: ReturnType<typeof setTimeout> | undefined;
  // But a hand on it is someone's, however soon after.
  for (const hand of ["wheel", "pointerdown", "touchstart", "keydown"]) {
    box.addEventListener(
      hand,
      () => {
        clearTimeout(fitting);
        fitting = undefined;
      },
      { passive: true },
    );
  }
  window.addEventListener("resize", () => {
    clearTimeout(fitting);
    fitting = setTimeout(() => {
      fitting = undefined;
      show();
    }, FITTING_MS);
  });
  box.addEventListener("scroll", () => {
    // The browser moves what is in a box whose size changes, and tells of it a frame late: that was no one's hand.
    if (fitting !== undefined || size !== sized()) {
      show();
      return;
    }
    staying = Math.abs(Math.min(newest(), box.scrollHeight - box.clientHeight) - box.scrollTop) <= 2;
  });
  new ResizeObserver(show).observe(box);
  return {
    show,
    /** Wherever they had scrolled to: there is something new to see. */
    showAgain: () => {
      staying = true;
      show();
    },
  };
}

/** How long after the window last changed size a scroll is still the browser fitting the page to it. */
const FITTING_MS = 300;

/** Makes the text box as tall as its text on a short face, up to the stylesheet's most; a tall face's is the stylesheet's. */
export function fitInput(
  input: Pick<HTMLElement, "scrollHeight" | "offsetHeight" | "clientHeight"> & { style: { height: string } },
  short: boolean,
): void {
  if (!short) {
    input.style.height = "";
    return;
  }
  input.style.height = "0";
  input.style.height = `${input.scrollHeight + input.offsetHeight - input.clientHeight}px`;
}
