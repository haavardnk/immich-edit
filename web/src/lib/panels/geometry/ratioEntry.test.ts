import type { AspectLock } from '#lib/types/edits.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const stores = vi.hoisted(() => ({
  editor: {
    assetId: 'a' as string | null,
    geometrySession: {} as object | null,
    edits: { geometry: { aspect: { kind: 'original' } as AspectLock } },
    setGeometryAspect: vi.fn(() => Promise.resolve())
  }
}));

vi.mock('#lib/stores/editor.svelte.ts', () => ({ editor: stores.editor }));

const { RatioEntryStore } = await import('#lib/panels/geometry/ratioEntry.svelte.ts');

describe('ratio entry', () => {
  beforeEach(() => {
    stores.editor.assetId = 'a';
    stores.editor.geometrySession = {};
    stores.editor.edits.geometry.aspect = { kind: 'original' };
    stores.editor.setGeometryAspect.mockClear();
  });

  it('starts from the locked ratio and types into the active side', () => {
    stores.editor.edits.geometry.aspect = { kind: 'ratio', num: 3, den: 2 };
    const entry = new RatioEntryStore();
    entry.start();
    expect(entry.open).toBe(true);
    expect(entry.sides).toEqual({ width: '3', height: '2' });
    entry.side = 'height';
    entry.erase();
    entry.press('9');
    entry.press('9');
    entry.press('9');
    entry.press('9');
    expect(entry.sides.height).toBe('9999');
    entry.swap();
    expect(entry.typed).toEqual({ num: 9999, den: 3 });
  });

  it('stays closed without a geometry session', () => {
    stores.editor.geometrySession = null;
    const entry = new RatioEntryStore();
    entry.start();
    expect(entry.open).toBe(false);
  });

  it('closes from Original without applying when nothing is typed', () => {
    const entry = new RatioEntryStore();
    entry.start();
    expect(entry.typed).toBeNull();
    entry.close(true);
    expect(entry.open).toBe(false);
    expect(stores.editor.setGeometryAspect).not.toHaveBeenCalled();
  });

  it('applies a typed ratio once on close and drops it on cancel', () => {
    const entry = new RatioEntryStore();
    entry.start();
    entry.type('width', '21x');
    entry.type('height', '9');
    entry.close(false);
    expect(stores.editor.setGeometryAspect).not.toHaveBeenCalled();
    entry.start();
    entry.type('width', '21');
    entry.type('height', '9');
    entry.close(true);
    entry.close(true);
    expect(stores.editor.setGeometryAspect).toHaveBeenCalledTimes(1);
    expect(stores.editor.setGeometryAspect).toHaveBeenCalledWith({
      kind: 'ratio',
      num: 21,
      den: 9
    });
  });

  it('skips applying the ratio already locked', () => {
    stores.editor.edits.geometry.aspect = { kind: 'ratio', num: 4, den: 3 };
    const entry = new RatioEntryStore();
    entry.start();
    entry.pick({ num: 4, den: 3 });
    entry.close(true);
    expect(stores.editor.setGeometryAspect).not.toHaveBeenCalled();
  });

  it('applies a swapped orientation of the locked ratio', () => {
    stores.editor.edits.geometry.aspect = { kind: 'ratio', num: 3, den: 2 };
    const entry = new RatioEntryStore();
    entry.start();
    entry.swap();
    entry.close(true);
    expect(stores.editor.setGeometryAspect).toHaveBeenCalledWith({
      kind: 'ratio',
      num: 2,
      den: 3
    });
  });

  it('closes when the photo changes', () => {
    const entry = new RatioEntryStore();
    entry.start();
    stores.editor.assetId = 'b';
    expect(entry.open).toBe(false);
  });
});
