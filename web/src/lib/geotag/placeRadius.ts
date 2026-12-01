export const DEFAULT_RADIUS_METRES = 100;

export const RADIUS_STEPS = [
  10, 15, 20, 30, 50, 75, 100, 150, 200, 250, 300, 500, 750, 1000, 1500, 2000, 3000, 5000, 7500,
  10000
] as const;

export const RADIUS_SCALE = [10, 100, 1000, 10000] as const;

const LAST = RADIUS_STEPS.length - 1;

export function radiusIndex(metres: number): number {
  const wanted = Math.log(Math.max(metres, 1));
  const gaps = RADIUS_STEPS.map((step) => Math.abs(Math.log(step) - wanted));
  return gaps.indexOf(Math.min(...gaps));
}

export function radiusAt(index: number): number {
  const clamped = Math.min(Math.max(Math.round(index), 0), LAST);
  return RADIUS_STEPS[clamped] ?? DEFAULT_RADIUS_METRES;
}

export function decadeFrom(index: number, direction: 1 | -1): number {
  return radiusIndex(radiusAt(index) * 10 ** direction);
}

export function radiusText(metres: number): string {
  if (metres < 1000) return `${Math.round(metres)} m`;
  return `${Number((metres / 1000).toFixed(1))} km`;
}
