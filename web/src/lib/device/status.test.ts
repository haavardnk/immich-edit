import { gridHdrHint, layoutHint } from '#lib/device/status.ts';
import { describe, expect, it } from 'vitest';

describe('layoutHint', () => {
  it('names the layout Auto picked', () => {
    expect(layoutHint('auto', 'touch')).toBe('Touch on this screen');
  });

  it('says nothing when the choice already names the layout', () => {
    expect(layoutHint('desktop', 'desktop')).toBeNull();
  });
});

describe('gridHdrHint', () => {
  const full = { screen: true, browser: true, limits: true };

  it('says why the grid shows SDR', () => {
    expect(gridHdrHint('limited', { ...full, screen: false })).toBe('This screen shows SDR');
    expect(gridHdrHint('full', { ...full, browser: false })).toBe('This browser shows SDR');
    expect(gridHdrHint('limited', { ...full, limits: false })).toBe(
      'This browser cannot limit HDR, so the grid shows SDR'
    );
  });

  it('stays quiet when the choice shows as picked', () => {
    expect(gridHdrHint('limited', full)).toBeNull();
    expect(gridHdrHint('full', { ...full, limits: false })).toBeNull();
    expect(gridHdrHint('off', { ...full, screen: false })).toBeNull();
  });
});
