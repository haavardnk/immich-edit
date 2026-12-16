import { afterEach, describe, expect, it } from 'vitest';
import { fileHdr } from '#lib/editor/fileHdr.svelte.ts';
import { neutralEdits } from '#lib/types/edits.ts';
import { paramDefault } from './define';
import { hdrHeadroom } from './hdr';

describe('hdrHeadroom', () => {
  afterEach(() => {
    fileHdr.current = null;
  });

  it("defaults to an HDR file's own headroom and stores nothing while it stays there", () => {
    fileHdr.current = { kind: 'gain_map', headroom_stops: 2.57 };
    const edits = neutralEdits();
    expect(paramDefault(hdrHeadroom, false)).toBe(2.6);
    expect(hdrHeadroom.get(edits, false)).toBe(2.6);
    expect(hdrHeadroom.inactive?.(edits, false)).toBe(false);
    hdrHeadroom.set(edits, 1.5, false);
    expect(edits.hdr).toEqual({ headroom_stops: 1.5 });
    hdrHeadroom.set(edits, 2.6, false);
    expect(edits.hdr).toEqual({});
  });

  it('stays inactive on an SDR file until HDR is turned on', () => {
    const edits = neutralEdits();
    expect(hdrHeadroom.inactive?.(edits, false)).toBe(true);
    edits.hdr.enabled = true;
    expect(hdrHeadroom.inactive?.(edits, false)).toBe(false);
  });
});
