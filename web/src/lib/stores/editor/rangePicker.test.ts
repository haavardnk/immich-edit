import { pickerTargets, type RangePicker } from '#lib/stores/editor/rangePicker.ts';
import { describe, expect, it } from 'vitest';

const target = { layerId: 'l1', componentId: 'c1' };

function picker(patch: Partial<RangePicker> = {}): RangePicker {
  return { ...target, ready: true, samples: [], tolerance: 0, preview: null, ...patch };
}

describe('pickerTargets', () => {
  it('accepts the ready picker for the same component', () => {
    expect(pickerTargets(picker(), target)).toBe(true);
  });

  it('rejects a cancelled, re-armed or other picker', () => {
    expect(pickerTargets(null, target)).toBe(false);
    expect(pickerTargets(picker({ ready: false }), target)).toBe(false);
    expect(pickerTargets(picker({ componentId: 'c2' }), target)).toBe(false);
    expect(pickerTargets(picker({ layerId: 'l2' }), target)).toBe(false);
  });
});
