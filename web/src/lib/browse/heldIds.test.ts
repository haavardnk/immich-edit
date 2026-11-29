import { asset } from '#lib/testing/assets.ts';
import type { SearchWindow } from '#lib/types/search.ts';
import { describe, expect, it, vi } from 'vitest';
import { heldIds } from './heldIds';

function window(ids: string[]): SearchWindow {
  return { items: ids.map((id) => asset(id)), hasBefore: false, hasAfter: false };
}

describe('heldIds', () => {
  it('keeps the ids whose probe returns them and counts a failure as not held', async () => {
    const probe = vi.fn(async (id: string) => {
      if (id === 'down') throw new Error('down');
      return window(id === 'missing' ? ['other'] : [id]);
    });

    const held = await heldIds(['a', 'missing', 'down', 'b'], probe);

    expect([...held].sort()).toEqual(['a', 'b']);
  });

  it('probes four at a time', async () => {
    let running = 0;
    let peak = 0;
    const probe = async (id: string) => {
      running += 1;
      peak = Math.max(peak, running);
      await new Promise((resolve) => setTimeout(resolve, 0));
      running -= 1;
      return window([id]);
    };

    const ids = Array.from({ length: 9 }, (_, i) => `p${i}`);

    expect((await heldIds(ids, probe)).size).toBe(9);
    expect(peak).toBe(4);
  });
});
