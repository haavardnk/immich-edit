import { describe, expect, it } from 'vitest';
import { rowStep } from '#lib/utils/menuRows.ts';

describe('rowStep', () => {
  it.each([
    { key: 'ArrowDown', at: 0, expected: 1 },
    { key: 'ArrowDown', at: 3, expected: 0 },
    { key: 'ArrowDown', at: -1, expected: 0 },
    { key: 'ArrowUp', at: 2, expected: 1 },
    { key: 'ArrowUp', at: 0, expected: 3 },
    { key: 'ArrowUp', at: -1, expected: 3 },
    { key: 'Home', at: 2, expected: 0 },
    { key: 'End', at: 0, expected: 3 }
  ])('$key from $at of four rows lands on $expected', ({ key, at, expected }) => {
    expect(rowStep(key, at, 4)).toBe(expected);
  });

  it('ignores other keys and empty menus', () => {
    expect(rowStep('ArrowLeft', 0, 4)).toBeNull();
    expect(rowStep('Tab', 0, 4)).toBeNull();
    expect(rowStep('ArrowDown', -1, 0)).toBeNull();
  });
});
