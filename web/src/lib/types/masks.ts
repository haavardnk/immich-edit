import {
  N_MAX_COMPONENTS_PER_LAYER,
  N_MAX_MASK_LAYERS,
  N_MAX_TOTAL_COMPONENTS,
  type Edits,
  type GeneratedMeta,
  type GeneratedPerson,
  type MaskComponent,
  type MaskComponentKind,
  type MaskComponentMode,
  type MaskLayer,
  type MaskedEditKey,
  type MaskedEdits,
  type RangeMeta,
  type Vec2f
} from './edits';
import type {
  GenerateKind,
  MaskKind,
  MaskPart,
  PartGroup,
  SemanticClass,
  SemanticGroup
} from '#lib/api/masks.ts';
import { v4 as uuidv4 } from 'uuid';

export type ManualTool = 'linear' | 'radial' | 'brush' | 'polygon' | 'luma_range' | 'color_range';

export interface GeneratedSpec {
  kind: GenerateKind;
  maskClass?: string;
  person?: GeneratedPerson;
}

const KIND_LABELS: Record<MaskComponentKind['kind'], string> = {
  linear: 'Linear gradient',
  radial: 'Radial gradient',
  brush: 'Brush',
  polygon: 'Polygon',
  luma_range: 'Luminance range',
  color_range: 'Color range'
};

const GENERATED_LABELS: Record<string, string> = {
  subject: 'Subject',
  people: 'People',
  parts: 'Face and body',
  sky: 'Sky',
  depth: 'Depth',
  semantic: 'Scene',
  click: 'Click to select'
};

export function kindLabel(kind: MaskComponentKind): string {
  return KIND_LABELS[kind.kind];
}

export function generatedLabel(kind: string): string {
  return GENERATED_LABELS[kind] ?? kind;
}

function nextId(): string {
  return uuidv4();
}

export const DEFAULT_GRADIENT_FEATHER = 0.5;

export const DEFAULT_POLYGON_FEATHER = 0.05;

export const DEFAULT_LUMA_RANGE: Readonly<RangeMeta> = { min: 0.25, max: 0.75, softness: 0.1 };

export const DEFAULT_COLOR_RANGE = { tolerance: 0.1, softness: 0.05 } as const;

export const DEFAULT_DEPTH_RANGE: Readonly<RangeMeta> = { min: 0, max: 1, softness: 0.1 };

export const DEFAULT_GENERATED_GROW = 0;

export const DEFAULT_GENERATED_FEATHER = 0;

export function defaultLinear(): MaskComponentKind {
  return {
    kind: 'linear',
    p0: { x: 0.5, y: 0.1 },
    p1: { x: 0.5, y: 0.9 },
    feather: DEFAULT_GRADIENT_FEATHER
  };
}

export function defaultRadial(): MaskComponentKind {
  return {
    kind: 'radial',
    center: { x: 0.5, y: 0.5 },
    radius_xy: { x: 0.25, y: 0.25 },
    feather: DEFAULT_GRADIENT_FEATHER
  };
}

export function defaultBrush(rasterId: string): MaskComponentKind {
  return { kind: 'brush', raster_id: rasterId };
}

export function defaultLumaRange(): MaskComponentKind {
  return { kind: 'luma_range', ...DEFAULT_LUMA_RANGE };
}

export const MAX_POLYGON_POINTS = 64;

export function defaultColorRange(): MaskComponentKind {
  return {
    kind: 'color_range',
    sample_rgb: [0.5, 0.5, 0.5],
    ...DEFAULT_COLOR_RANGE
  };
}

export function manualKind(tool: ManualTool): MaskComponentKind | null {
  if (tool === 'linear') return defaultLinear();
  if (tool === 'radial') return defaultRadial();
  if (tool === 'luma_range') return defaultLumaRange();
  if (tool === 'color_range') return defaultColorRange();
  return null;
}

export function makeComponent(
  kind: MaskComponentKind,
  mode: MaskComponentMode = 'add'
): MaskComponent {
  return {
    id: nextId(),
    enabled: true,
    mode,
    invert: false,
    kind,
    source: 'manual'
  };
}

export function makeLayer(name: string, kind: MaskComponentKind = defaultLinear()): MaskLayer {
  return {
    id: nextId(),
    name,
    enabled: true,
    amount: 1,
    invert: false,
    components: [makeComponent(kind)],
    edits: {}
  };
}

export function paintsWithBrush(component: MaskComponent): boolean {
  return component.kind.kind === 'brush' && !component.generated;
}

export function makeGeneratedLayer(
  name: string,
  rasterId: string,
  generated: GeneratedMeta,
  invert = false
): MaskLayer {
  const layer = makeLayer(name, defaultBrush(rasterId));
  return {
    ...layer,
    components: layer.components.map((c): MaskComponent => ({
      ...c,
      invert,
      source: 'generated',
      generated
    }))
  };
}

export function nextLayerName(layers: MaskLayer[]): string {
  let i = layers.length + 1;
  const taken = new Set(layers.map((l) => l.name));
  while (taken.has(`Mask ${i}`)) i++;
  return `Mask ${i}`;
}

const DEDICATED_KIND_CLASSES: Record<string, MaskKind> = {
  sky: 'sky'
};

export function numberRepeats(labels: string[]): string[] {
  const total = new Map<string, number>();
  for (const label of labels) total.set(label, (total.get(label) ?? 0) + 1);
  const seen = new Map<string, number>();
  return labels.map((label) => {
    if ((total.get(label) ?? 0) < 2) return label;
    const n = (seen.get(label) ?? 0) + 1;
    seen.set(label, n);
    return `${label} ${n}`;
  });
}

export interface SceneGroup extends SemanticGroup {
  classes: SemanticClass[];
}

export function visibleSceneGroups(
  groups: SemanticGroup[],
  classes: SemanticClass[],
  kinds: { kind: MaskKind }[]
): SceneGroup[] {
  const shown = classes.filter((c) => {
    if (!c.available) return false;
    const dedicated = DEDICATED_KIND_CLASSES[c.id];
    return !dedicated || !kinds.some((k) => k.kind === dedicated);
  });
  return groups
    .map((group) => ({ ...group, classes: shown.filter((c) => c.group === group.id) }))
    .filter((group) => group.classes.length > 0);
}

export interface PartsGroup extends PartGroup {
  parts: MaskPart[];
}

export function groupParts(groups: PartGroup[], parts: MaskPart[]): PartsGroup[] {
  return groups
    .map((group) => ({ ...group, parts: parts.filter((part) => part.group === group.id) }))
    .filter((group) => group.parts.length > 0);
}

export interface MaskCapacity {
  layersFull: boolean;
  componentsFull: boolean;
  totalFull: boolean;
}

export function maskCapacity(edits: Edits, layerId: string | null): MaskCapacity {
  const total = edits.masks.reduce((n, l) => n + l.components.length, 0);
  const layer = layerId ? (edits.masks.find((l) => l.id === layerId) ?? null) : null;
  return {
    layersFull: edits.masks.length >= N_MAX_MASK_LAYERS,
    componentsFull: layer ? layer.components.length >= N_MAX_COMPONENTS_PER_LAYER : false,
    totalFull: total >= N_MAX_TOTAL_COMPONENTS
  };
}

export function cloneLayerWithNewIds(layer: MaskLayer, name: string): MaskLayer {
  return {
    id: nextId(),
    name,
    enabled: layer.enabled,
    amount: layer.amount,
    invert: layer.invert,
    components: layer.components.map((c) => ({ ...c, id: nextId(), kind: cloneKind(c.kind) })),
    edits: { ...layer.edits }
  };
}

function cloneKind(k: MaskComponentKind): MaskComponentKind {
  if (k.kind === 'linear') {
    return { kind: 'linear', p0: { ...k.p0 }, p1: { ...k.p1 }, feather: k.feather };
  }
  if (k.kind === 'radial') {
    return {
      kind: 'radial',
      center: { ...k.center },
      radius_xy: { ...k.radius_xy },
      feather: k.feather,
      ...(k.angle ? { angle: k.angle } : {})
    };
  }
  if (k.kind === 'brush') return { kind: 'brush', raster_id: k.raster_id };
  if (k.kind === 'luma_range') {
    return { kind: 'luma_range', min: k.min, max: k.max, softness: k.softness };
  }
  if (k.kind === 'polygon') {
    return {
      kind: 'polygon',
      points: k.points.map((p) => ({ ...p })),
      feather: k.feather
    };
  }
  return {
    kind: 'color_range',
    sample_rgb: [...k.sample_rgb],
    tolerance: k.tolerance,
    softness: k.softness
  };
}

export function setMaskedEdit(edits: MaskedEdits, key: MaskedEditKey, value: number): MaskedEdits {
  const next = { ...edits };
  if (value === 0 || Number.isNaN(value)) {
    delete next[key];
  } else {
    next[key] = value;
  }
  return next;
}

export type { Vec2f };
