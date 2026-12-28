import { keyHeld, latched } from '#lib/input/modifiers.svelte.ts';
import { on } from 'svelte/events';

export class RangeHover {
  #key = $state(false);
  #id = $state<string | null>(null);
  #target: (id: string) => ReadonlySet<string>;

  readonly preview = $derived.by(() =>
    this.#id !== null && (this.#key || latched('extend')) ? this.#target(this.#id) : null
  );

  constructor(target: (id: string) => ReadonlySet<string>) {
    this.#target = target;
    $effect(() => {
      const track = (event: KeyboardEvent): void => {
        this.#key = keyHeld('extend', event);
      };
      const stop = [
        on(window, 'keydown', track),
        on(window, 'keyup', track),
        on(window, 'blur', () => {
          this.#key = false;
          this.#id = null;
        })
      ];
      return () => stop.forEach((end) => end());
    });
  }

  enter = (id: string): void => {
    this.#id = id;
  };

  leave = (id: string): void => {
    if (this.#id === id) this.#id = null;
  };
}
