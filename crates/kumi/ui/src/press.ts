// press.ts — tells the second half of a double-click on Send or Stop from a press of the other. Each takes the other's
// place the moment it is pressed, so that second click lands on it (test/double-click.test.mjs).

type Click = Pick<MouseEvent, "detail" | "clientX" | "clientY" | "timeStamp">;

/** Two clicks closer in time than this, in one place, are a double-click where the browser doesn't count them itself. */
const TOGETHER_MS = 500;
/** How far a hand moves within one. */
const PLACE_PX = 8;

export class SendOrStop {
  private last: (Click & { on: "send" | "stop" }) | null = null;

  /**
   * Whether a click on one of them is a press of its own, rather than the rest of the double-click that pressed the other.
   * Only one click can be: the next is about what it lands on. From the keyboard (no count) each is its own.
   */
  pressed(on: "send" | "stop", { detail, clientX, clientY, timeStamp }: Click): boolean {
    const { last } = this;
    this.last = null;
    if (detail === 0) return true;
    if (last !== null && last.on !== on) {
      const near = Math.abs(clientX - last.clientX) <= PLACE_PX && Math.abs(clientY - last.clientY) <= PLACE_PX;
      if (near && (detail === 2 || timeStamp - last.timeStamp < TOGETHER_MS)) return false;
    }
    this.last = { on, detail, clientX, clientY, timeStamp };
    return true;
  }

  /** Something was typed or sent since: the next click is one of its own. */
  forget(): void {
    this.last = null;
  }
}
