import type { PlaceName } from '#lib/api/map.ts';

export interface LocationMove {
  id: string;
  lat: number;
  lon: number;
  place: PlaceName | null;
}

export interface LocationChanges {
  moved: readonly LocationMove[];
  removed: readonly string[];
}

type Listener = (changes: LocationChanges) => void;

const listeners = new Set<Listener>();

function emit(changes: LocationChanges): void {
  for (const listener of listeners) listener(changes);
}

export function locationsMoved(moved: readonly LocationMove[]): void {
  if (moved.length > 0) emit({ moved, removed: [] });
}

export function locationsRemoved(removed: readonly string[]): void {
  if (removed.length > 0) emit({ moved: [], removed });
}

export function onLocationsChanged(listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
