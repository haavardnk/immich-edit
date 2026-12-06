import { getContext, setContext } from 'svelte';

export type FlyoutHold = { hold: () => () => void };

const KEY = Symbol('menuFlyoutHold');

export function provideFlyoutHold(hold: FlyoutHold): void {
  setContext(KEY, hold);
}

export function parentFlyout(): FlyoutHold | null {
  return getContext<FlyoutHold | undefined>(KEY) ?? null;
}
