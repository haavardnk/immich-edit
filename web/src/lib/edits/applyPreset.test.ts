import { describe, expect, it } from 'vitest';
import { DEFAULT_PRESET_SELECTION, selectionOf } from '#lib/editor/copyTools.ts';
import { editsToManifest } from '#lib/edits/manifest.ts';
import { neutralEdits, type Edits } from '#lib/types/edits.ts';
import { defaultLinear, makeLayer } from '#lib/types/masks.ts';
import { presetEdits, presetProfileId, type PresetFit, type PresetLook } from './applyPreset';

function look(): Edits {
  const edits = neutralEdits();
  edits.basic.contrast = 40;
  edits.basic.white_balance = { mode: 'absolute', kelvin: 3200, tint: 10 };
  edits.color.dcp = { ...edits.color.dcp, mode: 'profile', profile_id: 'sony-a7iv' };
  edits.lens.profile_lens = 'FE 35mm F1.8';
  edits.lens.k1 = 0.05;
  edits.geometry.rotate = 90;
  edits.masks = [makeLayer('Preset mask', defaultLinear())];
  edits.retouch = [
    {
      id: 'r1',
      mode: 'heal',
      points: [],
      radius: 0.01,
      hardness: 0.5,
      opacity: 1,
      source: { x: 0, y: 0 },
      enabled: true
    }
  ];
  return edits;
}

function current(): Edits {
  const edits = neutralEdits();
  edits.basic.exposure_ev = 1;
  edits.geometry.flip_h = true;
  edits.masks = [makeLayer('Own mask', defaultLinear())];
  return edits;
}

function preset(tools = DEFAULT_PRESET_SELECTION): PresetLook {
  return { id: 'p', name: 'Look', manifest: editsToManifest(look()), tools };
}

const FITS: PresetFit = { profile: true, lens: (lens) => ({ ...lens, k1: 0.01 }) };

describe('presetEdits', () => {
  it('applies only the tools the preset carries, at its amount', () => {
    const base = current();
    const out = presetEdits(base, preset(), 50, FITS);
    expect(out.basic.contrast).toBe(20);
    expect(out.basic.exposure_ev).toBe(0);
    expect(out.basic.white_balance).toEqual(base.basic.white_balance);
    expect(out.color.dcp).toEqual(base.color.dcp);
    expect(out.lens).toEqual(base.lens);
    expect(out.geometry).toEqual(base.geometry);
    expect(out.masks.map((l) => l.name)).toEqual(['Own mask']);
  });

  it('carries the photo tools and camera tools a preset was saved with', () => {
    const tools = selectionOf(['white_balance', 'dcp', 'lens', 'geometry', 'masks', 'retouch']);
    const out = presetEdits(current(), preset(tools), 100, FITS);
    expect(out.basic.white_balance).toEqual(look().basic.white_balance);
    expect(out.color.dcp.profile_id).toBe('sony-a7iv');
    expect(out.lens.k1).toBe(0.01);
    expect(out.geometry.rotate).toBe(90);
    expect(out.masks.map((l) => l.name)).toEqual(['Preset mask']);
    expect(out.retouch).toEqual([]);
  });

  it("keeps the photo's camera profile when the preset's does not fit", () => {
    const tools = selectionOf(['dcp', 'tone']);
    const base = current();
    const out = presetEdits(base, preset(tools), 100, { ...FITS, profile: false });
    expect(out.color.dcp).toEqual(base.color.dcp);
    expect(out.basic.contrast).toBe(40);
  });
});

describe('presetProfileId', () => {
  it('names a picked profile only when the preset carries the camera profile', () => {
    expect(presetProfileId(preset(selectionOf(['dcp'])))).toBe('sony-a7iv');
    expect(presetProfileId(preset())).toBeNull();
  });
});
