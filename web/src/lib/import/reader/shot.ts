export interface Span {
  offset: number;
  length: number;
}

export interface Shot {
  taken: string | null;
  orientation: number;
  rating: number;
  seconds: number | null;
  previews: Span[];
}

export function emptyShot(): Shot {
  return { taken: null, orientation: 1, rating: 0, seconds: null, previews: [] };
}

export function exifTime(raw: string): string | null {
  const match = /^(\d{4})[:-](\d\d)[:-](\d\d)[ T](\d\d:\d\d:\d\d)/.exec(raw);
  if (!match || match[1] === '0000') return null;
  const [, year, month, day, time] = match;
  return `${year}-${month}-${day}T${time}`;
}

export function xmpRating(xmp: string): number {
  return Number(/xmp:Rating(?:="|>)([0-5])/.exec(xmp)?.[1] ?? 0);
}
