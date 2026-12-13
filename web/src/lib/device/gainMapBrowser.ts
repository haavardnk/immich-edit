import { installPlatform } from '#lib/pwa/installState.ts';

export function showsGainMaps(
  brands: string[],
  userAgent: string,
  maxTouchPoints: number
): boolean {
  return brands.includes('Chromium') || installPlatform(userAgent, maxTouchPoints) === 'ios';
}
