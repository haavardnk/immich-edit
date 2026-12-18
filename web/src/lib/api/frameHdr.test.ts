import { parseFrameHdr } from '#lib/api/frameHdr.ts';
import { describe, expect, it } from 'vitest';

describe('parseFrameHdr', () => {
  it('reads an hdr file frame', () => {
    const header = JSON.stringify({
      source: { kind: 'gain_map', headroom_stops: 2.55 },
      enabled: true,
      headroom_stops: 2.6,
      frame: true
    });
    expect(parseFrameHdr(header)).toEqual({
      source: { kind: 'gain_map', headroom_stops: 2.55 },
      enabled: true,
      headroom_stops: 2.6,
      frame: true
    });
  });

  it('reads a photo with hdr on and no hdr file', () => {
    const header = '{"source":null,"enabled":true,"headroom_stops":2,"frame":false}';
    expect(parseFrameHdr(header)).toEqual({
      source: null,
      enabled: true,
      headroom_stops: 2,
      frame: false
    });
  });

  it.each([
    null,
    '',
    'not json',
    '{"source":null,"enabled":true,"frame":true}',
    '{"source":{"kind":"dolby","headroom_stops":2},"enabled":true,"headroom_stops":2,"frame":true}',
    '{"source":null,"enabled":"yes","headroom_stops":2,"frame":true}'
  ])('treats %j as no hdr', (header) => {
    expect(parseFrameHdr(header)).toBeNull();
  });
});
