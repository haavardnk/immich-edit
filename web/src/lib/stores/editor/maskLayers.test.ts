import { leaveMasks, type MaskLayersCtx } from '#lib/stores/editor/maskLayers.svelte.ts';
import { neutralEdits } from '#lib/types/edits.ts';
import { makeLayer } from '#lib/types/masks.ts';
import { describe, expect, it, vi } from 'vitest';

function armedCtx(): MaskLayersCtx {
  const layer = makeLayer('Mask 1');
  const componentId = layer.components[0]?.id ?? null;
  return {
    edits: { ...neutralEdits(), masks: [layer] },
    initialised: true,
    activeLayerId: layer.id,
    activeMaskComponentId: componentId,
    maskOverlayVisible: true,
    rangePicker: {
      layerId: layer.id,
      componentId: componentId ?? '',
      ready: true,
      samples: [],
      tolerance: 0,
      preview: null
    },
    brushTool: { size: 0.1, hardness: 0.5, flow: 1, mode: 'paint' },
    brushBuffers: {},
    brushBufferSource: {},
    clickTool: { active: true, negative: true, box: false, layerId: layer.id, mode: 'subtract' },
    polygonDraft: { layerId: layer.id, mode: 'add', points: [{ x: 0.1, y: 0.2 }] },
    compare: { end: vi.fn() },
    onLive: vi.fn(),
    onCommit: vi.fn(() => Promise.resolve())
  };
}

describe('leaveMasks', () => {
  it('ends every mask tool and selection without touching the masks', () => {
    const ctx = armedCtx();
    const masks = ctx.edits.masks;

    leaveMasks(ctx);

    expect(ctx.activeLayerId).toBeNull();
    expect(ctx.activeMaskComponentId).toBeNull();
    expect(ctx.rangePicker).toBeNull();
    expect(ctx.clickTool).toEqual({
      active: false,
      negative: false,
      box: false,
      layerId: null,
      mode: 'add'
    });
    expect(ctx.polygonDraft).toBeNull();
    expect(ctx.edits.masks).toBe(masks);
    expect(ctx.onCommit).not.toHaveBeenCalled();
    expect(ctx.onLive).toHaveBeenCalledOnce();
  });
});
