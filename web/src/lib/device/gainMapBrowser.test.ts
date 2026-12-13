import { describe, expect, it } from 'vitest';
import { showsGainMaps } from './gainMapBrowser.ts';

const MAC_SAFARI =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15';
const IPHONE =
  'Mozilla/5.0 (iPhone; CPU iPhone OS 27_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1';
const FIREFOX = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:150.0) Gecko/20100101 Firefox/150.0';

describe('showsGainMaps', () => {
  it.each([
    ['chrome and edge', ['Chromium', 'Google Chrome'], MAC_SAFARI, 0, true],
    ['iphone safari', [], IPHONE, 5, true],
    ['ipad safari asking for the desktop site', [], MAC_SAFARI, 5, true],
    ['mac safari', [], MAC_SAFARI, 0, false],
    ['firefox', [], FIREFOX, 0, false]
  ])('%s', (_name, brands, userAgent, touchPoints, shows) => {
    expect(showsGainMaps(brands, userAgent, touchPoints)).toBe(shows);
  });
});
