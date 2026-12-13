import { describe, expect, it } from 'vitest';
import { carriesHdr, hdrCaption, hdrSuffix } from './hdr.ts';

describe('hdr export', () => {
  it('names the method for jpeg and the reason elsewhere', () => {
    expect(hdrSuffix('jpeg')).toBe(' · gain map');
    expect(hdrSuffix('avif')).toBe(' · PQ');
    expect(hdrSuffix('jxl')).toBe(' · PQ');
    expect(hdrSuffix('png')).toBe(' (not with PNG)');
    expect(hdrSuffix('webp')).toBe(' (not with WebP)');
    expect(hdrSuffix('tiff')).toBe(' (not with TIFF)');
  });

  it('captions only a checked box on a format that carries hdr', () => {
    expect(hdrCaption({ format: 'jpeg', hdr: true }, 'on')).toBe(
      'SDR viewers see the normal photo; HDR screens show the highlights.'
    );
    expect(hdrCaption({ format: 'jpeg', hdr: true }, 'off')).toBe(
      'This photo has HDR off, so it exports SDR.'
    );
    expect(hdrCaption({ format: 'jpeg', hdr: true }, 'mixed')).toBe(
      'Photos with HDR on export HDR; the rest export SDR.'
    );
    expect(hdrCaption({ format: 'heic', hdr: true }, 'on')).toBe(
      'HDR photos export as Rec.2020 PQ. SDR screens tone-map them, so check the result there.'
    );
    expect(hdrCaption({ format: 'avif', hdr: true }, 'off')).toBe(
      'This photo has HDR off, so it exports SDR.'
    );
    expect(hdrCaption({ format: 'jxl', hdr: true }, 'mixed')).toMatch(
      /Rec\.2020 PQ.*the rest export SDR/
    );
    expect(hdrCaption({ format: 'jpeg', hdr: false }, 'on')).toBeNull();
    expect(hdrCaption({ format: 'png', hdr: true }, 'on')).toBeNull();
  });

  it('carries hdr when checked, supported and some photo has it on', () => {
    expect(carriesHdr({ format: 'jpeg', hdr: true }, 'on')).toBe(true);
    expect(carriesHdr({ format: 'jpeg', hdr: true }, 'mixed')).toBe(true);
    expect(carriesHdr({ format: 'jpeg', hdr: true }, 'off')).toBe(false);
    expect(carriesHdr({ format: 'jpeg', hdr: false }, 'on')).toBe(false);
    expect(carriesHdr({ format: 'avif', hdr: true }, 'on')).toBe(true);
    expect(carriesHdr({ format: 'webp', hdr: true }, 'on')).toBe(false);
  });
});
