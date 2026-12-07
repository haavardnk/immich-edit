import {
  clickMask,
  generateMask,
  rebakeMask,
  type ClickPoint,
  type GeneratedMask,
  type GenerateRequest,
  type MaskBox,
  type MaskRange
} from '#lib/api/masks.ts';
import { ApiError } from '#lib/api/client.ts';
import { fetchRaster, uploadRaster } from '#lib/api/rasters.ts';
import {
  currentSession,
  generate,
  type Current,
  type MaskRequestCtx
} from '#lib/stores/editor/maskRequest.ts';
import { photoFaces } from '#lib/stores/photoFaces.svelte.ts';
import { blankBuffer, type BrushBuffer } from '#lib/utils/brush.ts';
import { errorMessage } from '#lib/utils/errors.ts';
import {
  DEFAULT_GENERATED_FEATHER,
  DEFAULT_GENERATED_GROW,
  defaultBrush,
  makeComponent,
  makeGeneratedLayer,
  makeLayer,
  maskCapacity,
  nextLayerName,
  type GeneratedSpec
} from '#lib/types/masks.ts';
import type {
  Edits,
  GeneratedMeta,
  MaskComponent,
  MaskComponentMode,
  MaskLayer
} from '#lib/types/edits.ts';
import type { PreviewMeta } from '#lib/types/preview.ts';

export interface MaskGenCtx extends MaskRequestCtx {
  assetId: string | null;
  edits: Edits;
  meta: PreviewMeta | null;
  error: string | null;
  activeLayerId: string | null;
  activeMaskComponentId: string | null;
  brushBuffers: Record<string, BrushBuffer>;
  brushBufferSource: Record<string, string>;
  clickTool: { layerId: string | null; mode: MaskComponentMode; negative: boolean };
  patchMaskLayer(id: string, patch: Partial<MaskLayer>, live?: boolean): void;
  patchMaskComponent(
    layerId: string,
    componentId: string,
    patch: Partial<MaskComponent>,
    live?: boolean
  ): void;
  updateMaskComponentKind(
    layerId: string,
    componentId: string,
    kind: MaskComponent['kind'],
    live?: boolean
  ): void;
  addMaskComponent(
    layerId: string,
    kind: MaskComponent['kind'],
    mode?: MaskComponentMode
  ): Promise<string | null>;
  removeMaskComponent(layerId: string, componentId: string): Promise<void>;
  onCommit(action?: string): Promise<void>;
}

function layerOf(ctx: MaskGenCtx, layerId: string | null): MaskLayer | null {
  if (!layerId) return null;
  return ctx.edits.masks.find((l) => l.id === layerId) ?? null;
}

function componentOf(layer: MaskLayer | null, componentId: string | null): MaskComponent | null {
  if (!layer || !componentId) return null;
  return layer.components.find((c) => c.id === componentId) ?? null;
}

function activePair(ctx: MaskGenCtx): { layer: MaskLayer | null; comp: MaskComponent | null } {
  const layer = layerOf(ctx, ctx.activeLayerId);
  return { layer, comp: componentOf(layer, ctx.activeMaskComponentId) };
}

export function brushDims(ctx: MaskGenCtx): { width: number; height: number } {
  const sw = ctx.meta?.source_w ?? 1024;
  const sh = ctx.meta?.source_h ?? 1024;
  const longest = Math.max(sw, sh, 1);
  const scale = Math.max(1, Math.ceil(longest / 2048));
  return {
    width: Math.max(1, Math.floor(sw / scale)),
    height: Math.max(1, Math.floor(sh / scale))
  };
}

function storeBuffer(ctx: MaskGenCtx, componentId: string, buf: BrushBuffer, key: string): void {
  ctx.brushBuffers = { ...ctx.brushBuffers, [componentId]: buf };
  ctx.brushBufferSource[componentId] = key;
}

export async function ensureBrushBuffer(
  ctx: MaskGenCtx,
  componentId: string,
  rasterId: string | null
): Promise<BrushBuffer> {
  const key = rasterId ?? '';
  const existing = ctx.brushBuffers[componentId];
  if (existing && ctx.brushBufferSource[componentId] === key) return existing;
  const current = currentSession(ctx);
  if (rasterId) {
    try {
      const r = await fetchRaster(rasterId);
      const buf: BrushBuffer = { width: r.width, height: r.height, bytes: r.bytes };
      if (current()) storeBuffer(ctx, componentId, buf, key);
      return buf;
    } catch {
      // fall through to a blank buffer
    }
  }
  const { width, height } = brushDims(ctx);
  const buf = blankBuffer(width, height);
  if (current()) storeBuffer(ctx, componentId, buf, key);
  return buf;
}

async function newRaster(
  ctx: MaskGenCtx,
  current: Current
): Promise<{ id: string; buf: BrushBuffer } | null> {
  const { width, height } = brushDims(ctx);
  const buf = blankBuffer(width, height);
  try {
    const meta = await uploadRaster(width, height, buf.bytes);
    return current() ? { id: meta.raster_id, buf } : null;
  } catch (e) {
    if (current()) ctx.error = errorMessage(e);
    return null;
  }
}

function appendComponent(ctx: MaskGenCtx, layer: MaskLayer, comp: MaskComponent): void {
  ctx.patchMaskLayer(layer.id, { components: [...layer.components, comp] }, false);
  ctx.activeMaskComponentId = comp.id;
}

function appendLayer(ctx: MaskGenCtx, layer: MaskLayer): string | null {
  ctx.edits = { ...ctx.edits, masks: [...ctx.edits.masks, layer] };
  ctx.activeLayerId = layer.id;
  const compId = layer.components[0]?.id ?? null;
  ctx.activeMaskComponentId = compId;
  return compId;
}

function generateRequest(spec: GeneratedSpec): GenerateRequest {
  return {
    kind: spec.kind,
    ...(spec.maskClass ? { class: spec.maskClass } : {}),
    ...(spec.person ? { face_id: spec.person.face_id } : {})
  };
}

const UNKNOWN_FACE = 'unknown face';

async function requestMask(assetId: string, spec: GeneratedSpec): Promise<GeneratedMask> {
  try {
    return await generateMask(assetId, generateRequest(spec));
  } catch (e) {
    if (spec.person && e instanceof ApiError && e.status === 400 && e.message === UNKNOWN_FACE)
      photoFaces.forget(assetId);
    throw e;
  }
}

function generatedMeta(spec: GeneratedSpec, res: GeneratedMask): GeneratedMeta {
  return {
    model_id: res.model_id,
    kind: spec.kind,
    prob_raster_id: res.prob_raster_id,
    grow: 0,
    feather: 0,
    ...(spec.maskClass ? { class: spec.maskClass } : {}),
    ...(spec.person ? { person: spec.person } : {})
  };
}

export async function addGeneratedComponent(
  ctx: MaskGenCtx,
  layerId: string,
  spec: GeneratedSpec,
  mode: MaskComponentMode = 'add',
  invert = false
): Promise<string | null> {
  const assetId = ctx.assetId;
  if (!assetId || ctx.maskGenerating) return null;
  const cap = maskCapacity(ctx.edits, layerId);
  if (cap.componentsFull || cap.totalFull) return null;
  const layer = layerOf(ctx, layerId);
  if (!layer) return null;
  return generate(
    ctx,
    () => addGeneratedComponent(ctx, layerId, spec, mode, invert),
    async (current) => {
      const res = await requestMask(assetId, spec);
      if (!current()) return null;
      const comp: MaskComponent = {
        ...makeComponent({ kind: 'brush', raster_id: res.raster_id }, mode),
        invert,
        source: 'generated',
        generated: generatedMeta(spec, res)
      };
      appendComponent(ctx, layer, comp);
      await ensureBrushBuffer(ctx, comp.id, res.raster_id);
      if (!current()) return null;
      await ctx.onCommit('Masks');
      return comp.id;
    }
  );
}

export async function addGeneratedLayer(
  ctx: MaskGenCtx,
  spec: GeneratedSpec,
  invert = false
): Promise<string | null> {
  const assetId = ctx.assetId;
  if (!assetId || ctx.maskGenerating) return null;
  const cap = maskCapacity(ctx.edits, null);
  if (cap.layersFull || cap.totalFull) return null;
  return generate(
    ctx,
    () => addGeneratedLayer(ctx, spec, invert),
    async (current) => {
      const res = await requestMask(assetId, spec);
      if (!current()) return null;
      const layer = makeGeneratedLayer(
        nextLayerName(ctx.edits.masks),
        res.raster_id,
        generatedMeta(spec, res),
        invert
      );
      const compId = appendLayer(ctx, layer);
      ctx.clickTool.layerId = layer.id;
      if (compId) await ensureBrushBuffer(ctx, compId, res.raster_id);
      if (!current()) return null;
      await ctx.onCommit('Masks');
      return layer.id;
    }
  );
}

export async function rebakeGeneratedComponent(
  ctx: MaskGenCtx,
  layerId: string,
  componentId: string,
  grow: number,
  feather: number,
  range?: MaskRange
): Promise<void> {
  const assetId = ctx.assetId;
  const comp = componentOf(layerOf(ctx, layerId), componentId);
  if (!assetId || !comp?.generated || ctx.maskGenerating) return;
  const generated = comp.generated;
  await generate(
    ctx,
    () => rebakeGeneratedComponent(ctx, layerId, componentId, grow, feather, range),
    async (current) => {
      const res = await rebakeMask(assetId, generated.prob_raster_id, grow, feather, range);
      if (!current()) return;
      await ensureBrushBuffer(ctx, componentId, res.raster_id);
      if (!current()) return;
      ctx.patchMaskComponent(
        layerId,
        componentId,
        {
          kind: { kind: 'brush', raster_id: res.raster_id },
          generated: {
            ...generated,
            grow,
            feather,
            painted: false,
            ...(range ? { range } : {})
          }
        },
        false
      );
      await ctx.onCommit('Masks');
    }
  );
}

export async function clickRefineComponent(
  ctx: MaskGenCtx,
  layerId: string,
  componentId: string,
  points: ClickPoint[]
): Promise<void> {
  const assetId = ctx.assetId;
  const comp = componentOf(layerOf(ctx, layerId), componentId);
  if (!assetId || !comp?.generated || ctx.maskGenerating) return;
  if (points.length === 0) return;
  const generated = comp.generated;
  await generate(
    ctx,
    () => clickRefineComponent(ctx, layerId, componentId, points),
    async (current) => {
      const res = await clickMask(assetId, points, generated.grow, generated.feather);
      if (!current()) return;
      await ensureBrushBuffer(ctx, componentId, res.raster_id);
      if (!current()) return;
      ctx.patchMaskComponent(
        layerId,
        componentId,
        {
          kind: { kind: 'brush', raster_id: res.raster_id },
          generated: {
            ...generated,
            model_id: res.model_id,
            prob_raster_id: res.prob_raster_id,
            painted: false,
            points
          }
        },
        false
      );
      await ctx.onCommit('Masks');
    }
  );
}

export async function addClickLayer(
  ctx: MaskGenCtx,
  points: ClickPoint[],
  bbox?: MaskBox
): Promise<string | null> {
  const assetId = ctx.assetId;
  if (!assetId || ctx.maskGenerating || (points.length === 0 && !bbox)) return null;
  const cap = maskCapacity(ctx.edits, null);
  if (cap.layersFull || cap.totalFull) return null;
  return generate(
    ctx,
    () => addClickLayer(ctx, points, bbox),
    async (current) => {
      const res = await clickMask(assetId, points, 0, 0, undefined, false, bbox);
      if (!current()) return null;
      const layer = makeGeneratedLayer(nextLayerName(ctx.edits.masks), res.raster_id, {
        model_id: res.model_id,
        kind: 'click',
        prob_raster_id: res.prob_raster_id,
        grow: 0,
        feather: 0,
        points
      });
      const compId = appendLayer(ctx, layer);
      ctx.clickTool.layerId = layer.id;
      if (compId) await ensureBrushBuffer(ctx, compId, res.raster_id);
      if (!current()) return null;
      await ctx.onCommit('Masks');
      return layer.id;
    }
  );
}

export async function addClickComponent(
  ctx: MaskGenCtx,
  layerId: string,
  points: ClickPoint[],
  mode: MaskComponentMode = 'add',
  bbox?: MaskBox
): Promise<string | null> {
  const assetId = ctx.assetId;
  if (!assetId || ctx.maskGenerating || (points.length === 0 && !bbox)) return null;
  const cap = maskCapacity(ctx.edits, layerId);
  if (cap.componentsFull || cap.totalFull) return null;
  const layer = layerOf(ctx, layerId);
  if (!layer) return null;
  return generate(
    ctx,
    () => addClickComponent(ctx, layerId, points, mode, bbox),
    async (current) => {
      const res = await clickMask(assetId, points, 0, 0, undefined, false, bbox);
      if (!current()) return null;
      const comp: MaskComponent = {
        ...makeComponent({ kind: 'brush', raster_id: res.raster_id }, mode),
        source: 'generated',
        generated: {
          model_id: res.model_id,
          kind: 'click',
          prob_raster_id: res.prob_raster_id,
          grow: 0,
          feather: 0,
          points
        }
      };
      appendComponent(ctx, layer, comp);
      await ensureBrushBuffer(ctx, comp.id, res.raster_id);
      if (!current()) return null;
      await ctx.onCommit('Masks');
      return comp.id;
    }
  );
}

export async function clickRefineRaster(
  ctx: MaskGenCtx,
  layerId: string,
  componentId: string,
  points: ClickPoint[],
  subtract: boolean,
  bbox?: MaskBox
): Promise<void> {
  const assetId = ctx.assetId;
  const comp = componentOf(layerOf(ctx, layerId), componentId);
  if (!assetId || !comp || comp.kind.kind !== 'brush' || ctx.maskGenerating) return;
  const base = comp.generated?.prob_raster_id ?? comp.kind.raster_id;
  const grow = comp.generated?.grow ?? DEFAULT_GENERATED_GROW;
  const feather = comp.generated?.feather ?? DEFAULT_GENERATED_FEATHER;
  const generated = comp.generated;
  await generate(
    ctx,
    () => clickRefineRaster(ctx, layerId, componentId, points, subtract, bbox),
    async (current) => {
      const res = await clickMask(
        assetId,
        points.map((p) => ({ ...p, positive: true })),
        grow,
        feather,
        base,
        subtract,
        bbox
      );
      if (!current()) return;
      await ensureBrushBuffer(ctx, componentId, res.raster_id);
      if (!current()) return;
      ctx.patchMaskComponent(
        layerId,
        componentId,
        {
          kind: { kind: 'brush', raster_id: res.raster_id },
          ...(generated
            ? {
                generated: {
                  ...generated,
                  prob_raster_id: res.prob_raster_id,
                  points: []
                }
              }
            : {})
        },
        false
      );
      await ctx.onCommit('Masks');
    }
  );
}

export async function removeClickPoint(ctx: MaskGenCtx, index: number): Promise<void> {
  if (ctx.maskGenerating) return;
  const { layer, comp } = activePair(ctx);
  if (!layer || !comp || comp.generated?.kind !== 'click') return;
  const points = comp.generated.points ?? [];
  if (index < 0 || index >= points.length) return;
  const next = points.filter((_, i) => i !== index);
  if (next.length === 0) {
    await ctx.removeMaskComponent(layer.id, comp.id);
    return;
  }
  await clickRefineComponent(ctx, layer.id, comp.id, next);
}

export async function addClickPoint(
  ctx: MaskGenCtx,
  x: number,
  y: number,
  positive: boolean
): Promise<void> {
  if (ctx.maskGenerating) return;
  const { layer, comp } = activePair(ctx);
  const point = { x, y, positive };
  if (layer && comp?.generated?.kind === 'click' && (comp.generated.points ?? []).length > 0) {
    await clickRefineComponent(ctx, layer.id, comp.id, [...(comp.generated.points ?? []), point]);
    return;
  }
  if (layer && comp && comp.kind.kind === 'brush') {
    await clickRefineRaster(ctx, layer.id, comp.id, [point], !positive);
    return;
  }
  const first = { ...point, positive: true };
  const target = ctx.clickTool.layerId;
  if (target && ctx.edits.masks.some((l) => l.id === target)) {
    await addClickComponent(ctx, target, [first], ctx.clickTool.mode);
    return;
  }
  await addClickLayer(ctx, [first]);
}

export async function addClickBox(ctx: MaskGenCtx, bbox: MaskBox): Promise<void> {
  if (ctx.maskGenerating) return;
  const { layer, comp } = activePair(ctx);
  if (layer && comp && comp.kind.kind === 'brush') {
    await clickRefineRaster(ctx, layer.id, comp.id, [], ctx.clickTool.negative, bbox);
    return;
  }
  const target = ctx.clickTool.layerId;
  if (target && ctx.edits.masks.some((l) => l.id === target)) {
    await addClickComponent(ctx, target, [], ctx.clickTool.mode, bbox);
    return;
  }
  await addClickLayer(ctx, [], bbox);
}

export async function addBrushLayer(ctx: MaskGenCtx): Promise<string | null> {
  const cap = maskCapacity(ctx.edits, null);
  if (cap.layersFull || cap.totalFull) return null;
  const raster = await newRaster(ctx, currentSession(ctx));
  if (!raster) return null;
  const layer = makeLayer(nextLayerName(ctx.edits.masks), defaultBrush(raster.id));
  const compId = appendLayer(ctx, layer);
  if (compId) ctx.brushBuffers = { ...ctx.brushBuffers, [compId]: raster.buf };
  await ctx.onCommit('Masks');
  return layer.id;
}

export async function addBrushComponent(
  ctx: MaskGenCtx,
  layerId: string,
  mode: MaskComponentMode = 'add'
): Promise<string | null> {
  const cap = maskCapacity(ctx.edits, layerId);
  if (cap.componentsFull || cap.totalFull) return null;
  const current = currentSession(ctx);
  const raster = await newRaster(ctx, current);
  if (!raster) return null;
  const id = await ctx.addMaskComponent(layerId, defaultBrush(raster.id), mode);
  if (id && current()) ctx.brushBuffers = { ...ctx.brushBuffers, [id]: raster.buf };
  return id;
}

export async function commitBrushStroke(
  ctx: MaskGenCtx,
  layerId: string,
  componentId: string
): Promise<void> {
  const buf = ctx.brushBuffers[componentId];
  if (!buf) return;
  const current = currentSession(ctx);
  try {
    const meta = await uploadRaster(buf.width, buf.height, buf.bytes);
    if (!current()) return;
    const comp = componentOf(layerOf(ctx, layerId), componentId);
    if (!comp || comp.kind.kind !== 'brush') return;
    ctx.brushBufferSource[componentId] = meta.raster_id;
    ctx.updateMaskComponentKind(
      layerId,
      componentId,
      { kind: 'brush', raster_id: meta.raster_id },
      false
    );
    if (comp.generated && !comp.generated.painted) {
      ctx.patchMaskComponent(
        layerId,
        componentId,
        { generated: { ...comp.generated, painted: true } },
        false
      );
    }
    await ctx.onCommit('Masks');
  } catch (e) {
    if (current()) ctx.error = errorMessage(e);
  }
}
