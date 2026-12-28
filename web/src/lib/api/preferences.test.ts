import { afterEach, describe, expect, it, vi } from 'vitest';
import { getPreferences, patchPreferences } from './preferences';

function stubFetch(response: unknown): { sent: () => { method?: string; body: unknown } } {
  let init: RequestInit | undefined;
  vi.stubGlobal(
    'fetch',
    vi.fn(async (_input: RequestInfo, next?: RequestInit) => {
      init = next;
      return new Response(JSON.stringify(response), {
        headers: { 'content-type': 'application/json' }
      });
    })
  );
  return {
    sent: () => ({ method: init?.method, body: init?.body ? JSON.parse(String(init.body)) : null })
  };
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('preferences api', () => {
  it('reads the pins and drops stray entries', async () => {
    stubFetch({ pinned_settings: ['exposure', 3], shortcuts: {} });
    await expect(getPreferences()).resolves.toEqual({
      pinnedSettings: ['exposure'],
      shortcuts: {},
      desktopSections: null,
      touchSubviews: null,
      cropRatios: null,
      maskOverlayColor: null,
      tileOverlay: null,
      importOptions: null,
      importPresets: null
    });
  });

  it('treats missing pins as the default', async () => {
    stubFetch({ pinned_settings: null });
    await expect(getPreferences()).resolves.toMatchObject({ pinnedSettings: null });
  });

  it('patches only the pins, an empty list included', async () => {
    const fetch = stubFetch({ pinned_settings: [] });
    await patchPreferences({ pinnedSettings: [] });
    expect(fetch.sent()).toEqual({ method: 'PATCH', body: { pinned_settings: [] } });
  });

  it('reads shortcuts and section lists, dropping malformed entries', async () => {
    stubFetch({
      pinned_settings: null,
      shortcuts: { undo: ['Mod+y', 4], redo: 'Mod+Shift+y' },
      desktop_sections: [{ id: 'lut', hidden: true }, { hidden: true }, 'basic'],
      touch_subviews: null
    });
    await expect(getPreferences()).resolves.toMatchObject({
      shortcuts: { undo: ['Mod+y'] },
      desktopSections: [{ id: 'lut', hidden: true }],
      touchSubviews: null
    });
  });

  it('patches shortcuts and section lists under their wire names', async () => {
    const fetch = stubFetch({});
    await patchPreferences({
      shortcuts: { undo: [] },
      desktopSections: null,
      touchSubviews: [{ id: 'light.tone', hidden: true }]
    });
    expect(fetch.sent().body).toEqual({
      shortcuts: { undo: [] },
      desktop_sections: null,
      touch_subviews: [{ id: 'light.tone', hidden: true }]
    });
  });

  it('reads crop ratios, keeping only positive integer sides', async () => {
    stubFetch({
      crop_ratios: [
        { num: 3, den: 2 },
        { num: 0, den: 1 },
        { num: 1.5, den: 1 },
        { num: '4', den: 3 },
        { num: 16 },
        null,
        { num: 16, den: 9 }
      ]
    });
    await expect(getPreferences()).resolves.toMatchObject({
      cropRatios: [
        { num: 3, den: 2 },
        { num: 16, den: 9 }
      ]
    });
  });

  it('reads missing crop ratios as none saved', async () => {
    stubFetch({ crop_ratios: 'none' });
    await expect(getPreferences()).resolves.toMatchObject({ cropRatios: null });
  });

  it('patches crop ratios under their wire name', async () => {
    const fetch = stubFetch({});
    await patchPreferences({ cropRatios: [{ num: 5, den: 4 }] });
    expect(fetch.sent().body).toEqual({ crop_ratios: [{ num: 5, den: 4 }] });
    await patchPreferences({ cropRatios: null });
    expect(fetch.sent().body).toEqual({ crop_ratios: null });
  });

  it('reads a mask overlay colour only in the stored hex form', async () => {
    stubFetch({ mask_overlay_color: '#34c759' });
    await expect(getPreferences()).resolves.toMatchObject({ maskOverlayColor: '#34c759' });
    stubFetch({ mask_overlay_color: 'red' });
    await expect(getPreferences()).resolves.toMatchObject({ maskOverlayColor: null });
  });

  it('patches the mask overlay colour under its wire name', async () => {
    const fetch = stubFetch({});
    await patchPreferences({ maskOverlayColor: '#0a84ff' });
    expect(fetch.sent().body).toEqual({ mask_overlay_color: '#0a84ff' });
    await patchPreferences({ maskOverlayColor: null });
    expect(fetch.sent().body).toEqual({ mask_overlay_color: null });
  });

  it('reads the tile overlay in catalog order, dropping unknown keys', async () => {
    stubFetch({
      tile_overlay: { icons: ['location', 'people', 'favorite'], details: ['lens', 'filename'] }
    });
    await expect(getPreferences()).resolves.toMatchObject({
      tileOverlay: { icons: ['favorite', 'location'], details: ['filename', 'lens'] }
    });
    stubFetch({ tile_overlay: null });
    await expect(getPreferences()).resolves.toMatchObject({ tileOverlay: null });
  });

  it('patches the tile overlay under its wire name', async () => {
    const fetch = stubFetch({});
    await patchPreferences({ tileOverlay: { icons: ['albums'], details: [] } });
    expect(fetch.sent().body).toEqual({ tile_overlay: { icons: ['albums'], details: [] } });
    await patchPreferences({ tileOverlay: null });
    expect(fetch.sent().body).toEqual({ tile_overlay: null });
  });
});
