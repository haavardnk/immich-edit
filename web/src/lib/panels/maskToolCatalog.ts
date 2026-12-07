import type { MaskKind } from '#lib/api/masks.ts';
import type { KeybindId } from '#lib/shortcuts/table.ts';
import type { GeneratedPerson } from '#lib/types/edits.ts';
import { generatedLabel, type ManualTool, type SceneGroup } from '#lib/types/masks.ts';
import {
  mdiAccountMultipleOutline,
  mdiAccountOutline,
  mdiBrightness6,
  mdiBrush,
  mdiCircleOutline,
  mdiCreationOutline,
  mdiCursorDefaultClick,
  mdiGradientHorizontal,
  mdiImageFilterHdrOutline,
  mdiLayersOutline,
  mdiOfficeBuildingOutline,
  mdiPalette,
  mdiPawOutline,
  mdiSelectDrag,
  mdiShapeOutline,
  mdiSproutOutline,
  mdiVectorDifference,
  mdiVectorPolygon,
  mdiWeatherCloudy
} from '@mdi/js';

export type ToolPick =
  | { kind: 'manual'; tool: ManualTool }
  | { kind: 'ai'; mask: MaskKind; installed: boolean; maskClass?: string }
  | { kind: 'background' }
  | { kind: 'people'; person?: GeneratedPerson }
  | { kind: 'parts'; part: string; person?: GeneratedPerson }
  | { kind: 'locked'; message: string }
  | { kind: 'box' };

export type AiSubmenu = 'scene' | 'people';

export type PeopleAccess = { people: boolean; parts: boolean };

const NO_PEOPLE: PeopleAccess = { people: false, parts: false };

export type AiTool = {
  id: string;
  label: string;
  icon: string;
  installed: boolean;
  submenu: AiSubmenu | null;
  locked: string | null;
  hint: string | null;
  name: string;
  generates: boolean;
  pick: ToolPick;
};

type AiToolBase = Omit<AiTool, 'hint' | 'name'>;

export type ManualToolEntry = {
  tool: ManualTool;
  label: string;
  icon: string;
  bind?: KeybindId;
};

export const MANUAL_TOOLS: readonly ManualToolEntry[] = [
  {
    tool: 'linear',
    label: 'Linear gradient',
    icon: mdiGradientHorizontal,
    bind: 'addLinearLayer'
  },
  {
    tool: 'radial',
    label: 'Radial gradient',
    icon: mdiCircleOutline,
    bind: 'addRadialLayer'
  },
  {
    tool: 'brush',
    label: 'Brush',
    icon: mdiBrush,
    bind: 'addBrushLayer'
  },
  {
    tool: 'polygon',
    label: 'Polygon',
    icon: mdiVectorPolygon
  },
  {
    tool: 'luma_range',
    label: 'Luminance range',
    icon: mdiBrightness6
  },
  {
    tool: 'color_range',
    label: 'Color range',
    icon: mdiPalette
  }
];

const AI_ORDER: readonly string[] = [
  'subject',
  'background',
  'people',
  'sky',
  'depth',
  'semantic',
  'click',
  'box'
];

const AI_ICONS: Record<string, string> = {
  subject: mdiAccountOutline,
  sky: mdiWeatherCloudy,
  depth: mdiLayersOutline,
  semantic: mdiShapeOutline,
  click: mdiCursorDefaultClick
};

const SCENE_GROUP_ICONS: Record<string, string> = {
  landscape: mdiImageFilterHdrOutline,
  plants: mdiSproutOutline,
  buildings: mdiOfficeBuildingOutline,
  animals: mdiPawOutline
};

export const MISSING_MODEL = 'Needs a model download';

export const PEOPLE_MODEL = 'Needs EoMT Small';

export const PARTS_LOCKED: ToolPick = {
  kind: 'locked',
  message: 'Face and body masks need SAM 3. Ask an administrator to download it in Settings.'
};

export const PARTS_OFFER = {
  label: generatedLabel('parts'),
  hint: MISSING_MODEL,
  name: `${generatedLabel('parts')} ${MISSING_MODEL}`,
  icon: mdiCreationOutline,
  pick: PARTS_LOCKED
} as const;

export const PEOPLE_LOCKED: ToolPick = {
  kind: 'locked',
  message:
    'People masks need EoMT Small as the Scene model. Ask an administrator to switch to it in Settings.'
};

export function sceneGroupIcon(id: string): string {
  return SCENE_GROUP_ICONS[id] ?? mdiShapeOutline;
}

export function sceneGroupPreview(group: SceneGroup): string {
  return group.classes.map((c) => c.name).join(', ');
}

export function scenePick(maskClass: string): ToolPick {
  return { kind: 'ai', mask: 'semantic', installed: true, maskClass };
}

function rank(id: string): number {
  const at = AI_ORDER.indexOf(id);
  return at < 0 ? AI_ORDER.length : at;
}

function peopleTool(sceneInstalled: boolean, access: PeopleAccess): AiToolBase {
  const installed = sceneInstalled || access.parts;
  const ready = access.parts || (sceneInstalled && access.people);
  const locked = installed && !ready ? PEOPLE_MODEL : null;
  const pick: ToolPick = !installed
    ? { kind: 'ai', mask: 'semantic', installed }
    : ready
      ? { kind: 'people' }
      : PEOPLE_LOCKED;
  return {
    id: 'people',
    label: generatedLabel('people'),
    icon: mdiAccountMultipleOutline,
    installed,
    submenu: ready ? 'people' : null,
    locked,
    generates: true,
    pick
  };
}

function kindTools(kind: MaskKind, installed: boolean, access: PeopleAccess): AiToolBase[] {
  const entry: AiToolBase = {
    id: kind,
    label: generatedLabel(kind),
    icon: AI_ICONS[kind] ?? mdiShapeOutline,
    installed,
    submenu: kind === 'semantic' && installed ? 'scene' : null,
    locked: null,
    generates: kind !== 'click',
    pick: { kind: 'ai', mask: kind, installed }
  };
  if (kind === 'semantic') return [entry, peopleTool(installed, access)];
  if (!installed) return [entry];
  if (kind === 'subject') {
    return [
      entry,
      {
        id: 'background',
        label: 'Background',
        icon: mdiVectorDifference,
        installed,
        submenu: null,
        locked: null,
        generates: true,
        pick: { kind: 'background' }
      }
    ];
  }
  if (kind === 'click') {
    return [
      entry,
      {
        id: 'box',
        label: 'Box select',
        icon: mdiSelectDrag,
        installed,
        submenu: null,
        locked: null,
        generates: false,
        pick: { kind: 'box' }
      }
    ];
  }
  return [entry];
}

function withName(tool: AiToolBase): AiTool {
  const hint = tool.installed ? tool.locked : MISSING_MODEL;
  return { ...tool, hint, name: hint ? `${tool.label} ${hint}` : tool.label };
}

export function aiTools(
  kinds: readonly { kind: MaskKind; installed: boolean }[],
  access: PeopleAccess = NO_PEOPLE
): AiTool[] {
  const tools = kinds.flatMap(({ kind, installed }) => kindTools(kind, installed, access));
  if (access.parts && !kinds.some(({ kind }) => kind === 'semantic'))
    tools.push(peopleTool(false, access));
  return tools.sort((a, b) => rank(a.id) - rank(b.id)).map(withName);
}

export type QuickTool = { id: string; label: string; icon: string; pick: ToolPick };

const QUICK_AI: readonly string[] = ['subject', 'sky', 'background'];
const QUICK_MANUAL: readonly ManualTool[] = [
  'brush',
  'linear',
  'radial',
  'polygon',
  'luma_range',
  'color_range'
];
const SHORT_LABELS: Partial<Record<ManualTool, string>> = {
  linear: 'Linear',
  radial: 'Radial',
  luma_range: 'Luminance',
  color_range: 'Color'
};
const QUICK_COUNT = 6;

export function quickTools(kinds: readonly { kind: MaskKind; installed: boolean }[]): QuickTool[] {
  const ai = aiTools(kinds).filter((tool) => tool.installed && QUICK_AI.includes(tool.id));
  ai.sort((a, b) => QUICK_AI.indexOf(a.id) - QUICK_AI.indexOf(b.id));
  const manual = QUICK_MANUAL.flatMap((tool) => {
    const entry = MANUAL_TOOLS.find((item) => item.tool === tool);
    if (!entry) return [];
    const pick: ToolPick = { kind: 'manual', tool };
    return [{ id: tool, label: SHORT_LABELS[tool] ?? entry.label, icon: entry.icon, pick }];
  });
  return [...ai.map(({ id, label, icon, pick }) => ({ id, label, icon, pick })), ...manual].slice(
    0,
    QUICK_COUNT
  );
}
