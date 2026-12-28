import { clampPanel, PanelWidth } from '#lib/stores/panelWidth.svelte.ts';
import { describe, expect, it } from 'vitest';

const BOUNDS = { min: 280, max: 640, start: 360 };

describe('panel width', () => {
  it('keeps the width between its bounds', () => {
    expect(clampPanel(100, BOUNDS)).toBe(280);
    expect(clampPanel(5000, BOUNDS)).toBe(640);
    expect(clampPanel(412.4, BOUNDS)).toBe(412);
    expect(clampPanel(Number.NaN, BOUNDS)).toBe(360);
  });

  it('comes back at the width it was left at', () => {
    const panel = new PanelWidth('test:panel', BOUNDS);
    expect(panel.width).toBe(360);
    panel.resize(500);
    panel.persist();
    expect(new PanelWidth('test:panel', BOUNDS).width).toBe(500);
  });
});
