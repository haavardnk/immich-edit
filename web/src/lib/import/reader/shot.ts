export interface Span {
  offset: number;
  length: number;
}

export interface Preview extends Span {
  width: number;
  height: number;
  turned: boolean;
}

export interface Camera {
  model: string;
  focal: number | null;
  exposure: number | null;
  aperture: number | null;
  iso: number | null;
}

export interface Shot {
  taken: string | null;
  orientation: number;
  rating: number;
  seconds: number | null;
  camera: Camera;
  spans: Span[];
}

export interface ReadShot extends Omit<Shot, 'spans'> {
  previews: Preview[];
}

export function emptyShot(): Shot {
  const camera = { model: '', focal: null, exposure: null, aperture: null, iso: null };
  return { taken: null, orientation: 1, rating: 0, seconds: null, camera, spans: [] };
}

export function exifTime(raw: string): string | null {
  const match = /^(\d{4})[:-](\d\d)[:-](\d\d)[ T](\d\d:\d\d:\d\d)/.exec(raw);
  if (!match || match[1] === '0000') return null;
  const [, year, month, day, time] = match;
  const taken = `${year}-${month}-${day}T${time}`;
  const date = new Date(`${taken}Z`);
  return !Number.isNaN(date.getTime()) && date.toISOString().startsWith(taken) ? taken : null;
}

export function xmpRating(xmp: string): number {
  return Number(/xmp:Rating(?:="|>)([0-5])/.exec(xmp)?.[1] ?? 0);
}
