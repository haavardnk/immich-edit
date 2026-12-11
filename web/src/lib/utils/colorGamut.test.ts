import { describe, expect, it } from 'vitest';
import { reachesBeyondScreen, screenSpace } from './colorGamut';

describe('screenSpace', () => {
  it.each([
    [false, 'srgb'],
    [true, 'displayp3']
  ] as const)('wide=%s -> %s', (wide, expected) => {
    expect(screenSpace(wide)).toBe(expected);
  });
});

describe('reachesBeyondScreen', () => {
  it.each([
    ['srgb', false, false],
    ['srgb', true, false],
    ['displayp3', false, true],
    ['displayp3', true, false],
    ['adobergb', true, true],
    ['prophoto', true, true]
  ] as const)('%s on wide=%s -> %s', (space, wide, expected) => {
    expect(reachesBeyondScreen(space, wide)).toBe(expected);
  });
});
