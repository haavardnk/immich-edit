import { describe, expect, it } from 'vitest';
import { fileHdrCaption } from './hdrCaption';

describe('fileHdrCaption', () => {
  it('names the headroom of a gain-map file with HDR on', () => {
    expect(fileHdrCaption({ kind: 'gain_map', headroom_stops: 2.57 }, true)).toBe(
      'This photo is HDR. The file reaches +2.6 stops.'
    );
  });

  it("says a gain-map file with HDR off uses the file's SDR version", () => {
    expect(fileHdrCaption({ kind: 'gain_map', headroom_stops: 2.6 }, false)).toBe(
      "This photo is HDR. Off, it shows and exports the file's SDR version."
    );
  });

  it('names the signal of a file with no SDR version in either state', () => {
    for (const enabled of [true, false]) {
      expect(fileHdrCaption({ kind: 'pq', headroom_stops: 3 }, enabled)).toMatch(
        /^This file is PQ HDR/
      );
      expect(fileHdrCaption({ kind: 'hlg', headroom_stops: 3 }, enabled)).toMatch(
        /^This file is HLG HDR/
      );
    }
  });

  it('has nothing to say about an SDR file', () => {
    expect(fileHdrCaption(null, true)).toBeNull();
  });
});
