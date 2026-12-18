import { hdrRowText } from '#lib/browse/info/hdrRow.ts';
import { describe, expect, it } from 'vitest';

describe('hdrRowText', () => {
  it('names an hdr file by its kind and range', () => {
    const source = { kind: 'gain_map', headroom_stops: 2.6 } as const;
    expect(hdrRowText({ source, enabled: true, headroom_stops: 2.6, frame: true })).toBe(
      'Gain map · +2.6 stops'
    );
    expect(hdrRowText({ source, enabled: false, headroom_stops: 2.6, frame: false })).toBe(
      'Gain map · +2.6 stops'
    );
    expect(
      hdrRowText({
        source: { kind: 'pq', headroom_stops: 3.24 },
        enabled: true,
        headroom_stops: 3.3,
        frame: true
      })
    ).toBe('PQ · +3.2 stops');
  });

  it('names hdr turned on for a photo that is not an hdr file', () => {
    expect(hdrRowText({ source: null, enabled: true, headroom_stops: 2, frame: true })).toBe(
      'On · +2.0 stops'
    );
  });

  it('has no row without hdr', () => {
    expect(hdrRowText(null)).toBeNull();
    expect(
      hdrRowText({ source: null, enabled: false, headroom_stops: 2, frame: false })
    ).toBeNull();
  });
});
