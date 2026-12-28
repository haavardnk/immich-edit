import { held } from '#lib/input/modifiers.svelte.ts';

export interface TilePick {
  onRange?: () => void;
  onToggle?: () => void;
}

export function pickByCheck(event: MouseEvent, { onRange, onToggle }: TilePick): void {
  if (held('extend', event)) onRange?.();
  else onToggle?.();
}

export function pickByModifier(event: MouseEvent, pick: TilePick): boolean {
  if (!held('extend', event) && !held('toggle', event)) return false;
  pickByCheck(event, pick);
  return true;
}
