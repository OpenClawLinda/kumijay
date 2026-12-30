// return.ts — where the panel goes once its server is gone for good. Kumi takes a new port and token each time it starts,
// so this panel can't find the next one: the device's own page can (Kumi's home, panel.html), which this panel is on, once
// it is read again. No DOM of its own, so test/return.test.mjs drives it.

/** What the panel has to say of the way back: text would be lost, or the browser didn't let it go. */
export type Back = "unsent" | "reload";

export interface Around {
  /** Whether the panel is on the device's page. Any other is only what a server that is gone said. */
  device: boolean;
  /** Whether something typed or attached would be lost. */
  unsent(): boolean;
  back(): void;
  /** Runs `then` once a browser that lets the panel go would have. */
  later(then: () => void): void;
  tell(what: Back): void;
}

export class WayBack {
  private around: Around;
  private lost = false;

  constructor(around: Around) {
    this.around = around;
  }

  /** The server is gone. What the producer typed and didn't send is only here, so it is never left behind unasked. */
  gone(): void {
    if (!this.around.device) return;
    this.lost = true;
    if (this.around.unsent()) this.around.tell("unsent");
    else this.go();
  }

  /** The text box or the files changed: with nothing left to lose, the panel goes. */
  edited(): void {
    if (this.lost && !this.around.unsent()) this.go();
  }

  go(): void {
    this.lost = false;
    this.around.back();
    // Still here by then: the browser wouldn't.
    let away = false;
    this.leaving = () => (away = true);
    this.around.later(() => {
      if (!away) this.around.tell("reload");
    });
  }

  /** Connected (again): there is nowhere to go. */
  here(): void {
    this.lost = false;
    this.leaving();
  }

  private leaving: () => void = () => undefined;
}
