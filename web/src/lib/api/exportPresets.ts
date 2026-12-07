import type { Destination } from '#lib/panels/export/settings.ts';
import { getJson, sendJson, url } from './client';

export interface ExportPreset {
  id: string;
  name: string;
  form: Record<string, unknown>;
  destination: Destination;
  replace_original: boolean;
  is_default: boolean;
  created_at: string;
  updated_at: string;
}

export interface ExportPresetInput {
  name: string;
  form: Record<string, unknown>;
  destination: Destination;
  replace_original: boolean;
}

export function listExportPresets(): Promise<ExportPreset[]> {
  return getJson('/api/export-presets');
}

export function createExportPreset(input: ExportPresetInput): Promise<ExportPreset> {
  return sendJson('POST', '/api/export-presets', input);
}

export function updateExportPreset(id: string, input: ExportPresetInput): Promise<ExportPreset> {
  return sendJson('PUT', url`/api/export-presets/${id}`, input);
}

export function setDefaultExportPreset(id: string | null): Promise<void> {
  return sendJson('PUT', '/api/export-presets/default', { id });
}

export function deleteExportPreset(id: string): Promise<void> {
  return sendJson('DELETE', url`/api/export-presets/${id}`, undefined);
}
