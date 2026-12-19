import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { PreviewMode, RenderLane } from '#lib/api/preview.ts';
import type { RenderView, RenderedFrame } from '#lib/render/protocol.ts';
import { neutraliseSection } from '#lib/editor/params/neutralise.ts';
import { ORIGINAL_SOURCE, type CompareMode } from '#lib/editor/compare.ts';
import {
  neutralEdits,
  originalPreviewEdits,
  type Edits,
  type MaskLayer
} from '#lib/types/edits.ts';
import { makeLayer, defaultLinear } from '#lib/types/masks.ts';
import { presetEdits, type PresetFit, type PresetLook } from '#lib/edits/applyPreset.ts';
import { DEFAULT_PRESET_SELECTION } from '#lib/editor/copyTools.ts';
import { editsToManifest } from '#lib/edits/manifest.ts';
import type { Roi } from '#lib/utils/viewGeometry.ts';

type Render = {
  lane: RenderLane;
  maxEdge: number;
  mode: PreviewMode;
  edits: Edits;
  roi: Roi | undefined;
  hdr: boolean;
  open: boolean;
  land: () => void;
};

const renders = vi.hoisted((): Render[] => []);

vi.mock('#lib/api/preview.ts', async (original) => ({
  ...(await original<typeof import('#lib/api/preview.ts')>()),
  livePreview: vi.fn(
    (
      _assetId: string,
      edits: Edits,
      maxEdge: number,
      mode: PreviewMode,
      proof: { hdr: boolean } | undefined,
      signal: AbortSignal,
      lane: RenderLane,
      roi?: Roi
    ) =>
      new Promise((resolve, reject) => {
        const render: Render = {
          lane,
          maxEdge,
          mode,
          edits,
          roi,
          hdr: proof?.hdr ?? false,
          open: true,
          land: () => {
            render.open = false;
            resolve({ blob: new Blob(), metaId: null });
          }
        };
        signal.addEventListener('abort', () => {
          render.open = false;
          reject(new DOMException('aborted', 'AbortError'));
        });
        renders.push(render);
      })
  )
}));
vi.mock('#lib/utils/objectUrl.ts', () => ({
  makeObjectUrl: () => 'blob:render',
  revoke: () => {}
}));

const browser = vi.hoisted(() => ({
  current: null as ClientRenderer | null,
  waitFor: null as Promise<unknown> | null,
  fail: vi.fn(),
  bind: vi.fn()
}));

vi.mock('#lib/stores/renderer.svelte.ts', () => ({
  renderer: {
    get current() {
      return browser.current;
    },
    measuresServer: false,
    bind: (need: unknown) => {
      browser.bind(need);
      if (browser.waitFor) return { kind: 'wait', ready: browser.waitFor };
      return browser.current ? { kind: 'browser', client: browser.current } : { kind: 'server' };
    },
    fail: browser.fail,
    recordRender: () => {},
    recordServer: () => {}
  }
}));

const hdrScreen = vi.hoisted(() => ({ shows: false }));

vi.mock('#lib/device/hdrDisplay.svelte.ts', () => ({ hdrDisplay: hdrScreen }));

import type { ClientRenderer } from '#lib/render/clientRenderer.ts';
import { PreviewEngine, type PreviewCtx } from './preview.svelte';
import type { ViewSnapshot } from './previewEdge';

const SNAP: ViewSnapshot = {
  frame: { left: 40, top: 50, width: 1200, height: 800 },
  viewW: 1280,
  viewH: 900,
  dpr: 2
};
const DRAG_EDGE = 1280;
const SETTLED_EDGE = 2400;
const PRESET_HOVER: PresetLook = {
  id: 'hover',
  name: 'Hover',
  manifest: editsToManifest({
    ...neutralEdits(),
    basic: { ...neutralEdits().basic, contrast: 30 }
  }),
  tools: DEFAULT_PRESET_SELECTION
};
const HOVER_FIT: PresetFit = { profile: true, lens: (lens) => lens };
const HISTORY_STEP: Edits = {
  ...neutralEdits(),
  basic: { ...neutralEdits().basic, clarity: -38 }
};

class DecodedImage {
  src = '';
  naturalWidth = SETTLED_EDGE;
  naturalHeight = 1600;
  decode(): Promise<void> {
    return Promise.resolve();
  }
}

function context(): PreviewCtx {
  return {
    assetId: 'asset-1',
    initialised: true,
    edits: neutralEdits(),
    meta: null,
    previewUrl: null,
    previewFrame: null,
    clientEdge: 0,
    compareUrl: null,
    compare: { mode: 'off', source: ORIGINAL_SOURCE },
    snapshots: { items: [] },
    viewUrl: null,
    viewFrame: null,
    viewRoi: null,
    viewNat: null,
    pending: false,
    error: null,
    unsupported: null,
    showingOriginal: false,
    bypassedSection: null,
    isRaw: false,
    editsPreview: null,
    geometrySession: null,
    maskWeight: null,
    maskStroke: 'idle',
    rangePicker: null,
    proofSpace: null,
    gamutWarn: false,
    sourceRevision: ''
  };
}

function lanes(): string[] {
  return renders.map((r) => `${r.lane}@${r.maxEdge}`);
}

function openRenders(): number {
  return renders.filter((r) => r.open).length;
}

async function landLatest(): Promise<void> {
  const latest = renders.at(-1);
  if (!latest) throw new Error('nothing was rendered');
  latest.land();
  await vi.advanceTimersByTimeAsync(0);
}

describe('preview lanes during a slider drag', () => {
  let engine: PreviewEngine;
  let ctx: PreviewCtx;

  beforeEach(async () => {
    vi.useFakeTimers();
    vi.stubGlobal('Image', DecodedImage);
    renders.length = 0;
    ctx = context();
    engine = new PreviewEngine(ctx);
    engine.onViewChange(SNAP);
    await vi.advanceTimersByTimeAsync(1000);
    await landLatest();
    renders.length = 0;
  });

  afterEach(() => {
    engine.reset();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it('renders one base at 1x the viewport per tick and no view lane', async () => {
    engine.beginDrag();
    for (let tick = 0; tick < 4; tick++) {
      engine.live();
      await vi.advanceTimersByTimeAsync(400);
      expect(openRenders()).toBe(1);
    }
    expect(renders.every((r) => r.lane === 'base' && r.maxEdge === DRAG_EDGE)).toBe(true);
  });

  it('renders the release at full DPR and holds the view lane for the base', async () => {
    engine.beginDrag();
    engine.live();
    engine.endDrag();
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    expect(lanes()).toEqual([`base@${DRAG_EDGE}`, `base@${SETTLED_EDGE}`]);
    expect(openRenders()).toBe(1);

    await landLatest();
    expect(lanes().at(-1)).toBe(`roi@${SETTLED_EDGE}`);
    expect(openRenders()).toBe(1);
  });

  it('restores full DPR when the drag ends without a commit', async () => {
    engine.beginDrag();
    engine.live();
    engine.endDrag();
    await vi.advanceTimersByTimeAsync(0);
    expect(lanes()).toEqual([`base@${DRAG_EDGE}`, `base@${SETTLED_EDGE}`]);
  });

  it('settles once when the commit lands before the pointer is released', async () => {
    engine.beginDrag();
    engine.live();
    engine.live();
    engine.endDrag();
    await vi.advanceTimersByTimeAsync(0);
    expect(lanes()).toEqual([`base@${DRAG_EDGE}`, `base@${DRAG_EDGE}`, `base@${SETTLED_EDGE}`]);
  });

  it('renders nothing for a press that never moved the value', async () => {
    engine.beginDrag();
    engine.endDrag();
    await vi.advanceTimersByTimeAsync(1000);
    expect(renders).toEqual([]);
  });

  it('holds the view lane when the frame moves mid-drag', async () => {
    engine.beginDrag();
    engine.live();
    engine.onViewChange({ ...SNAP, frame: { ...SNAP.frame, height: 801 } });
    await vi.advanceTimersByTimeAsync(400);
    await landLatest();
    await vi.advanceTimersByTimeAsync(400);
    expect(lanes()).toEqual([`base@${DRAG_EDGE}`]);
  });

  it('renders the view lane for a frame that moved during a still press', async () => {
    engine.beginDrag();
    engine.onViewChange({ ...SNAP, frame: { left: -600, top: -400, width: 2400, height: 1600 } });
    engine.endDrag();
    await vi.advanceTimersByTimeAsync(1000);
    expect(lanes().map((lane) => lane.split('@')[0])).toEqual(['roi']);
  });

  it('holds the view lane while a preview mode is on screen', async () => {
    engine.preview('sharpen_mask');
    engine.onViewChange({ ...SNAP, frame: { ...SNAP.frame, height: 801 } });
    await vi.advanceTimersByTimeAsync(400);
    await landLatest();
    await vi.advanceTimersByTimeAsync(400);
    expect(lanes()).toEqual(['base@1600']);

    engine.live();
    await vi.advanceTimersByTimeAsync(400);
    await landLatest();
    expect(lanes().at(-1)).toBe(`roi@${SETTLED_EDGE}`);
  });

  const held: Array<[string, (c: PreviewCtx) => void, (e: Edits) => Partial<Render>]> = [
    [
      'original',
      (c) => (c.showingOriginal = true),
      (e) => ({ mode: 'none', edits: originalPreviewEdits(e) })
    ],
    [
      'section bypass',
      (c) => (c.bypassedSection = 'tone'),
      (e) => ({ mode: 'none', edits: neutraliseSection(e, 'tone', false) })
    ],
    [
      'color picker',
      (c) =>
        (c.rangePicker = {
          layerId: 'layer-1',
          componentId: 'c-1',
          ready: false,
          samples: [],
          tolerance: 0.1,
          preview: null
        }),
      (e) => ({ mode: 'none', edits: { ...e, masks: [] } })
    ],
    [
      'preset hover',
      (c) =>
        (c.editsPreview = {
          owner: 'preset',
          edits: presetEdits(c.edits, PRESET_HOVER, 50, HOVER_FIT)
        }),
      (e) => ({ mode: 'none', edits: presetEdits(e, PRESET_HOVER, 50, HOVER_FIT) })
    ],
    [
      'history hover',
      (c) => (c.editsPreview = { owner: 'history', edits: HISTORY_STEP }),
      () => ({ mode: 'none', edits: HISTORY_STEP })
    ]
  ];
  const settles: Array<[string, (e: PreviewEngine) => void]> = [
    ['live', (e) => e.live()],
    ['reproof', (e) => e.reproof()],
    ['refreshBase', (e) => e.refreshBase()],
    [
      'compare',
      (e) => {
        (ctx.compare as { mode: CompareMode }).mode = 'split';
        e.compareChanged(false);
      }
    ]
  ];

  it.each(
    held.flatMap(([state, hold, expected]) =>
      settles.map(([entry, settle]) => ({ state, hold, expected, entry, settle }))
    )
  )('keeps the held $state on screen through $entry', async ({ hold, expected, settle }) => {
    const edits: Edits = {
      ...neutralEdits(),
      basic: { ...neutralEdits().basic, exposure_ev: 1 },
      masks: [makeLayer('Mask 1', defaultLinear())]
    };
    ctx.edits = edits;
    hold(ctx);
    settle(engine);
    await vi.advanceTimersByTimeAsync(400);
    const base = renders.filter((r) => r.lane === 'base');
    expect(base.at(-1)).toMatchObject(expected(edits));
    expect(renders.filter((r) => r.lane === 'roi')).toEqual([]);
  });

  it('drops a view render cancelled while it decodes', async () => {
    let decoded = (): void => {};
    vi.stubGlobal(
      'Image',
      class extends DecodedImage {
        override decode(): Promise<void> {
          return new Promise((done) => (decoded = done));
        }
      }
    );
    engine.onViewChange({ ...SNAP, frame: { left: -600, top: -400, width: 2400, height: 1600 } });
    await vi.advanceTimersByTimeAsync(400);
    await landLatest();
    engine.preview('sharpen_mask');
    decoded();
    await vi.advanceTimersByTimeAsync(0);
    expect(ctx.viewUrl).toBeNull();
  });
});

describe('mask weight lane', () => {
  let engine: PreviewEngine;
  let ctx: PreviewCtx;
  let layer: MaskLayer;

  beforeEach(async () => {
    vi.useFakeTimers();
    vi.stubGlobal('Image', DecodedImage);
    renders.length = 0;
    ctx = context();
    layer = makeLayer('Mask 1', defaultLinear());
    ctx.edits = { ...neutralEdits(), masks: [layer] };
    engine = new PreviewEngine(ctx);
    engine.onViewChange(SNAP);
    await vi.advanceTimersByTimeAsync(1000);
    renders.length = 0;
  });

  afterEach(() => {
    engine.reset();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  function patchLayer(patch: Partial<MaskLayer>): void {
    ctx.edits = { ...ctx.edits, masks: [{ ...ctx.edits.masks[0]!, ...patch }] };
  }

  it('renders the bare layer weight and ignores its adjustments', async () => {
    patchLayer({ edits: { exposure_ev: 1 }, amount: 0.4, enabled: false });
    engine.syncWeight(layer.id);
    expect(renders).toHaveLength(1);
    expect(renders[0]).toMatchObject({
      lane: 'weight',
      maxEdge: SETTLED_EDGE,
      mode: { mask_weight: { layer_id: layer.id } },
      edits: { masks: [{ ...layer, edits: {}, amount: 1, enabled: true }] }
    });
    await landLatest();
    expect(ctx.maskWeight?.layerId).toBe(layer.id);

    patchLayer({ edits: { exposure_ev: -2 }, amount: 0.8 });
    engine.syncWeight(layer.id);
    expect(renders).toHaveLength(1);

    patchLayer({ invert: true });
    engine.syncWeight(layer.id);
    expect(renders).toHaveLength(2);
  });

  it.each([
    ['shown', true, 'awaiting'],
    ['hidden', false, 'idle']
  ] as const)(
    'releases the stroke tint for a %s overlay once its weight is current',
    async (_name, shown, afterStroke) => {
      engine.syncWeight(layer.id);
      await landLatest();
      ctx.maskStroke = 'painting';
      patchLayer({ invert: true });
      engine.syncWeight(shown ? layer.id : null);
      engine.endWeightStroke();
      expect(ctx.maskStroke).toBe(afterStroke);
      if (shown) await landLatest();
      expect(ctx.maskStroke).toBe('idle');
    }
  );
});

function browserFrame(): RenderedFrame {
  const bins = {
    r: new Uint32Array(1),
    g: new Uint32Array(1),
    b: new Uint32Array(1),
    l: new Uint32Array(1)
  };
  return {
    bitmap: { width: 2400, height: 1600, close: () => {} } as ImageBitmap,
    width: 2400,
    height: 1600,
    source_w: 6000,
    source_h: 4000,
    histogram: bins,
    timings: []
  };
}

function fakeClient(render: () => Promise<RenderedFrame>) {
  const sources: number[] = [];
  const tiles: string[] = [];
  const views: RenderView[] = [];
  const info = {
    width: 2400,
    height: 1600,
    frame_width: 6000,
    frame_height: 4000,
    is_raw: true,
    model: 'x',
    context: false
  };
  const client = {
    inputs: async (edits: Edits) => ({
      sensor_key: String(edits.detail.luma_nr_amount),
      window_key: '',
      context_key: '',
      rasters: [],
      lut: null
    }),
    loadSource: async (_assetId: string, edits: Edits) => {
      sources.push(edits.detail.luma_nr_amount);
      return info;
    },
    loadTile: async (_assetId: string, _edits: Edits, _maxEdge: number, roi: number[]) => {
      tiles.push(roi.join(','));
      return info;
    },
    prepare: async () => {},
    render: (_edits: Edits, view: RenderView) => {
      views.push(view);
      if (!view.roi) return render();
      return Promise.resolve({
        ...browserFrame(),
        bitmap: { width: view.max_edge, height: 900, close: () => {} } as ImageBitmap,
        width: view.max_edge,
        height: 900
      });
    }
  };
  return { client: client as unknown as ClientRenderer, sources, tiles, views };
}

describe('preview lanes with the browser renderer', () => {
  let engine: PreviewEngine;
  let ctx: PreviewCtx;

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal('Image', DecodedImage);
    renders.length = 0;
    browser.fail.mockClear();
    browser.bind.mockClear();
    browser.waitFor = null;
    ctx = context();
    engine = new PreviewEngine(ctx);
    engine.onViewChange(SNAP);
  });

  afterEach(() => {
    engine.reset();
    browser.current = null;
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it('renders display edits locally and fetches a source only for sensor edits', async () => {
    const fake = fakeClient(async () => browserFrame());
    browser.current = fake.client;

    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    ctx.edits = { ...ctx.edits, basic: { ...ctx.edits.basic, exposure_ev: 1 } };
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    ctx.edits = { ...ctx.edits, detail: { ...ctx.edits.detail, luma_nr_amount: 30 } };
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);

    expect(renders).toEqual([]);
    expect(fake.sources).toEqual([0, 30]);
    expect(fake.views.length).toBe(4);
    expect(fake.views.every((view) => view.max_edge === SETTLED_EDGE && view.histogram)).toBe(true);
    expect(ctx.previewFrame?.bitmap.width).toBe(2400);
    expect(ctx.meta?.renderer).toBe('browser');
  });

  it('renders hdr photos in the browser and asks for a gain map only on a screen that shows hdr', async () => {
    const fake = fakeClient(async () => browserFrame());
    browser.current = fake.client;
    ctx.edits = { ...ctx.edits, hdr: { enabled: true, headroom_stops: 2 } };

    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    hdrScreen.shows = true;
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    ctx.edits = { ...ctx.edits, hdr: { enabled: false, headroom_stops: 2 } };
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);

    expect(renders).toEqual([]);
    expect(fake.views.map((view) => view.hdr)).toEqual([false, true, false]);
    hdrScreen.shows = false;
  });

  it('shows a gain-map frame from the browser as an image', async () => {
    const jpeg = new Blob([new Uint8Array([0xff, 0xd8])], { type: 'image/jpeg' });
    const fake = fakeClient(async () => ({ ...browserFrame(), bitmap: undefined, jpeg }));
    browser.current = fake.client;

    engine.live();
    await vi.advanceTimersByTimeAsync(1000);

    expect(ctx.previewFrame).toBeNull();
    expect(ctx.previewUrl).toMatch(/^blob:/);
    expect(renders).toEqual([]);
  });

  it('falls back to the server lane when the browser render fails', async () => {
    const fake = fakeClient(async () => {
      throw new Error('device lost');
    });
    browser.current = fake.client;

    engine.live();
    await vi.advanceTimersByTimeAsync(0);

    expect(browser.fail).toHaveBeenCalledOnce();
    expect(lanes()).toEqual([`base@${SETTLED_EDGE}`]);
  });

  it('binds the renderer once per asset and switches only on the next load', async () => {
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    expect(lanes()).toEqual([`base@${SETTLED_EDGE}`]);
    expect(browser.bind).toHaveBeenCalledWith({ benchmarkEdge: SETTLED_EDGE, maxEdge: 2560 });

    const fake = fakeClient(async () => browserFrame());
    browser.current = fake.client;
    renders.splice(0).forEach((render) => render.land());
    ctx.edits = { ...ctx.edits, basic: { ...ctx.edits.basic, exposure_ev: 1 } };
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    expect(lanes()).toEqual([`base@${SETTLED_EDGE}`]);
    expect(fake.views).toEqual([]);
    expect(browser.bind).toHaveBeenCalledOnce();

    renders.splice(0).forEach((render) => render.land());
    vi.stubGlobal('innerWidth', 1800);
    vi.stubGlobal('innerHeight', 1000);
    vi.stubGlobal('devicePixelRatio', 2);
    engine.reset();
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    expect(browser.bind).toHaveBeenLastCalledWith({ benchmarkEdge: 1600, maxEdge: 3600 });
    expect(fake.views.length).toBe(1);
    expect(renders).toEqual([]);
  });

  it('holds the first base render while a remembered browser choice starts', async () => {
    let ready = (): void => {};
    browser.waitFor = new Promise<void>((resolve) => {
      ready = resolve;
    });
    const fake = fakeClient(async () => browserFrame());

    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    expect(renders).toEqual([]);
    expect(fake.views).toEqual([]);

    browser.waitFor = null;
    browser.current = fake.client;
    ready();
    await vi.advanceTimersByTimeAsync(1000);
    expect(fake.views.length).toBe(1);
    expect(renders).toEqual([]);
  });

  it('renders 1:1 tiles locally and fetches one tile per pan', async () => {
    const fake = fakeClient(async () => browserFrame());
    browser.current = fake.client;
    const zoomed: ViewSnapshot = {
      ...SNAP,
      frame: { left: -1500, top: -1000, width: 3000, height: 2000 }
    };

    engine.onViewChange(zoomed);
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    expect(fake.tiles.length).toBe(1);
    expect(ctx.viewFrame).not.toBeNull();
    const tileViews = () => fake.views.filter((view) => view.roi).length;
    const rendered = tileViews();

    ctx.edits = { ...ctx.edits, basic: { ...ctx.edits.basic, exposure_ev: 1 } };
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    expect(ctx.viewFrame).not.toBeNull();
    expect(tileViews()).toBe(rendered + 1);
    expect(fake.tiles.length).toBe(1);

    engine.onViewChange({ ...zoomed, frame: { ...zoomed.frame, left: -300 } });
    await vi.advanceTimersByTimeAsync(1000);
    expect(fake.tiles.length).toBe(2);
    expect(renders).toEqual([]);
  });
});

describe('unsupported format handling', () => {
  it('marks unsupported_format as unsupported without falling back from client preview', async () => {
    vi.useFakeTimers();
    renders.length = 0;
    const ctx = context();
    const engine = new PreviewEngine(ctx);
    const { ApiError } = await import('#lib/api/client.ts');
    const fake = fakeClient(async () => {
      throw new ApiError(422, 'unsupported_format', 'Videos are not supported');
    });
    browser.current = fake.client;

    engine.onViewChange(SNAP);
    engine.live();
    await vi.advanceTimersByTimeAsync(1000);
    expect(ctx.unsupported).toBe('Videos are not supported');
    expect(ctx.error).toBeNull();
    expect(renders).toEqual([]);
    vi.useRealTimers();
  });
});
