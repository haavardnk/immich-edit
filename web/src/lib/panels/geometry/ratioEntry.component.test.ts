import { reactiveValue } from '#lib/testing/reactiveValue.svelte.ts';
import type { AspectLock } from '#lib/types/edits.ts';
import { flushSync } from 'svelte';
import { describe, expect, it, vi } from 'vitest';

const assetId = reactiveValue<string | null>('a');

vi.mock('#lib/stores/editor.svelte.ts', () => ({
  editor: {
    get assetId() {
      return assetId.value;
    },
    geometrySession: {},
    edits: { geometry: { aspect: { kind: 'original' } as AspectLock } },
    setGeometryAspect: vi.fn(() => Promise.resolve())
  }
}));

const { RatioEntryStore } = await import('#lib/panels/geometry/ratioEntry.svelte.ts');

describe('ratio entry lifecycle', () => {
  it('stays closed when the editor returns to the photo it was opened on', () => {
    const entry = new RatioEntryStore();
    flushSync();
    entry.start();
    expect(entry.open).toBe(true);
    assetId.value = null;
    flushSync();
    assetId.value = 'a';
    flushSync();
    expect(entry.open).toBe(false);
  });
});
