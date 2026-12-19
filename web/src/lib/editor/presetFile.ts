import type { Preset, PresetInput } from '#lib/api/presets.ts';
import {
  CAMERA_TOOLS,
  DEVELOP_TOOLS,
  PRESET_TOOLS,
  selectionOf,
  type CopySelection
} from '#lib/editor/copyTools.ts';
import { isRecord } from '#lib/utils/isRecord.ts';
import { countOf } from '#lib/utils/plural.ts';

export const PRESET_FILE_KIND = 'immich-edit-presets';
export const PRESET_FILE_VERSION = 2;

const FIRST_FILE_TOOLS: CopySelection = selectionOf(
  DEVELOP_TOOLS.filter(
    (tool) => !CAMERA_TOOLS.includes(tool) && tool !== 'lens_blur' && tool !== 'hdr'
  )
);

export function presetFileJson(presets: Preset[]): string {
  const body = {
    kind: PRESET_FILE_KIND,
    version: PRESET_FILE_VERSION,
    presets: presets.map((p) => ({
      name: p.name,
      group_name: p.group_name,
      manifest: p.manifest,
      tools: p.tools
    }))
  };
  return `${JSON.stringify(body, null, 2)}\n`;
}

export const PRESET_LIBRARY_FILE = `${PRESET_FILE_KIND}.json`;

export function presetFileName(preset: Preset): string {
  const stem = preset.name.replace(/[^\w -]+/g, '-').replace(/^[\s-]+|[\s-]+$/g, '');
  return `${stem || 'preset'}.json`;
}

function parseTools(tools: unknown, where: string): CopySelection {
  if (!isRecord(tools)) throw new Error(`${where} has no tools`);
  return selectionOf(PRESET_TOOLS.filter((tool) => tools[tool] === true));
}

function parseEntry(entry: unknown, index: number, version: number): PresetInput {
  const where = `Preset ${index + 1}`;
  if (!isRecord(entry)) throw new Error(`${where} is not an object`);
  const { name, group_name, manifest, tools } = entry;
  if (typeof name !== 'string' || !name.trim()) throw new Error(`${where} has no name`);
  if (group_name !== undefined && group_name !== null && typeof group_name !== 'string') {
    throw new Error(`${where} has an invalid group`);
  }
  if (
    !isRecord(manifest) ||
    typeof manifest.schema_version !== 'number' ||
    !isRecord(manifest.ops)
  ) {
    throw new Error(`${where} has no edit manifest`);
  }
  return {
    name: name.trim(),
    group_name: typeof group_name === 'string' ? group_name.trim() || null : null,
    manifest: { schema_version: manifest.schema_version, ops: manifest.ops },
    tools: version === 1 ? { ...FIRST_FILE_TOOLS } : parseTools(tools, where)
  };
}

export function parsePresetFile(text: string): PresetInput[] {
  let body: unknown;
  try {
    body = JSON.parse(text);
  } catch {
    throw new Error('Not a JSON file');
  }
  if (!isRecord(body) || body.kind !== PRESET_FILE_KIND) {
    throw new Error('Not an immich-edit preset file');
  }
  const version = body.version;
  if (version !== 1 && version !== PRESET_FILE_VERSION) {
    throw new Error(`Unsupported preset file version ${String(version)}`);
  }
  if (!Array.isArray(body.presets)) throw new Error('Preset file has no presets');
  return body.presets.map((entry, index) => parseEntry(entry, index, version));
}

export function newPresets(
  incoming: PresetInput[],
  existing: Preset[]
): { fresh: PresetInput[]; skipped: number } {
  const taken = new Set(existing.map((p) => p.name));
  const fresh = incoming.filter((p) => {
    if (taken.has(p.name)) return false;
    taken.add(p.name);
    return true;
  });
  return { fresh, skipped: incoming.length - fresh.length };
}

function presetCount(n: number): string {
  return countOf(n, 'preset');
}

export function importSummary(imported: number, skipped: number, failed: number): string {
  const parts = [imported > 0 ? `Imported ${presetCount(imported)}` : 'No presets imported'];
  if (skipped > 0) parts.push(`skipped ${skipped} with a name already in use`);
  if (failed > 0) parts.push(`${failed} failed`);
  return parts.join(', ');
}
