import type { AssetSummary } from '#lib/types/album.ts';
import type { ExifInfo } from '#lib/types/asset.ts';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { browseControls } from './browseControls.svelte';
import { browseView } from './browseView.svelte';
import { browsing } from './browsing.svelte';
import { selection } from './selection.svelte';
import { dropFromView } from './viewRemoval';

const A = '11111111-1111-1111-1111-111111111111';
const B = '22222222-2222-2222-2222-222222222222';
const NEW = '99999999-9999-9999-9999-999999999999';

function shot(id: string, make = 'SONY'): AssetSummary {
  return { id, originalFileName: `${id}.arw`, exifInfo: { make } as ExifInfo } as AssetSummary;
}

const gone = new Set([A, `${A}_1`]);

beforeEach(() => {
  browseControls.reset();
  selection.clear();
  browseView.closeLoupe();
  browseView.setEditorReturnLoupe(null);
  browsing.set([shot(A), shot(`${A}_1`), shot(B)]);
});

afterEach(() => browseControls.reset());

describe('dropFromView landings', () => {
  it('moves every pointer on a replaced photo to its successor', () => {
    browseView.openLoupe(`${A}_1`);
    browseView.setEditorReturnLoupe(`${A}_1`);
    selection.replace([A, B]);

    const { landings } = dropFromView(gone, {
      successors: new Map([[A, shot(NEW)]]),
      follow: [`${A}_1`]
    });

    expect(browsing.assets.map((a) => a.id)).toEqual([NEW, B]);
    expect(landings.get(`${A}_1`)).toBe(NEW);
    expect(browseView.loupeId).toBe(NEW);
    expect(browseView.activeId).toBe(NEW);
    expect(browseView.editorReturnLoupeId).toBe(NEW);
    expect([...selection.selected].sort()).toEqual([B, NEW].sort());
  });

  it('falls back to the neighbour when the filters hide the successor', () => {
    browseControls.filters.make = ['SONY'];
    browseView.setEditorReturnLoupe(A);
    selection.replace([A]);

    const { landings } = dropFromView(gone, {
      successors: new Map([[A, shot(NEW, 'Canon')]]),
      follow: [A]
    });

    expect(browsing.assets.map((a) => a.id)).toEqual([NEW, B]);
    expect(landings.get(A)).toBe(B);
    expect(browseView.loupeId).toBeNull();
    expect(browseView.editorReturnLoupeId).toBe(B);
    expect(selection.count).toBe(0);
  });

  it('lands on the neighbour without a successor and on nothing when none is left', () => {
    browseView.setActive(A);
    expect(dropFromView(gone).landings.get(A)).toBe(B);
    expect(browseView.activeId).toBe(B);

    browseView.openLoupe(B);
    expect(dropFromView(new Set([B]), { follow: [B] }).landings.get(B)).toBeNull();
    expect(browseView.loupeId).toBeNull();
    expect(browseView.activeId).toBeNull();
  });

  it('keeps an active photo the closed loupe did not show', () => {
    browseControls.filters.make = ['SONY'];
    browsing.set([shot(A), shot(B, 'Canon')]);
    browseView.openLoupe(A);
    browseView.setActive(B);

    expect(dropFromView(new Set([A])).landings.get(A)).toBeNull();
    expect(browseView.loupeId).toBeNull();
    expect(browseView.activeId).toBe(B);
  });

  it('leaves pointers on other photos alone', () => {
    browseView.openLoupe(B);
    browseView.setEditorReturnLoupe(B);
    const { landings } = dropFromView(gone, { successors: new Map([[A, shot(NEW)]]) });
    expect(landings.size).toBe(0);
    expect(browseView.loupeId).toBe(B);
    expect(browseView.editorReturnLoupeId).toBe(B);
  });
});
