import type { ColorSpaceOpt, PreviewSpace } from '#lib/api/export.ts';

export function displayGamutIsWide(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(color-gamut: p3)').matches;
}

export function screenSpace(wideGamut: boolean): PreviewSpace {
  return wideGamut ? 'displayp3' : 'srgb';
}

export function reachesBeyondScreen(space: ColorSpaceOpt, wideGamut: boolean): boolean {
  if (space === 'srgb') return false;
  return space !== 'displayp3' || !wideGamut;
}
