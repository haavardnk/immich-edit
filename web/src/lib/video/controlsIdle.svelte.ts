export type ControlsPin = 'hover' | 'focus';

export class ControlsIdle {
  idle = $state(false);
  #timer: ReturnType<typeof setTimeout> | null = null;
  readonly #pins = new Set<ControlsPin>();

  constructor(private readonly delay: () => number) {}

  wake(): void {
    this.#clear();
    this.idle = false;
    if (this.#pins.size > 0) return;
    this.#timer = setTimeout(() => {
      this.#timer = null;
      this.idle = true;
    }, this.delay());
  }

  hold(): void {
    this.#clear();
    this.idle = false;
  }

  sleep(): void {
    if (this.#pins.size > 0) return;
    this.#clear();
    this.idle = true;
  }

  toggle(): void {
    if (this.idle) this.wake();
    else this.sleep();
  }

  pin(reason: ControlsPin): void {
    this.#pins.add(reason);
    this.hold();
  }

  unpin(reason: ControlsPin, playing: boolean): void {
    if (!this.#pins.delete(reason)) return;
    if (playing) this.wake();
  }

  dispose(): void {
    this.#clear();
    this.#pins.clear();
  }

  #clear(): void {
    if (this.#timer !== null) clearTimeout(this.#timer);
    this.#timer = null;
  }
}
