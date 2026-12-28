import { getJson, request, sendJson, url } from './client';

const SILENT = { silent: true };

export type Pairs = 'stack' | 'separate' | 'raw' | 'jpeg';

export type Organize = 'date' | 'card' | 'flat';

export interface Destination {
  library: string;
  root: string;
  folder: string;
  organize: Organize;
  date_folders: string;
}

export interface ImportOptions {
  album_ids: string[];
  tag_ids: string[];
  preset: { id: string; amount: number } | null;
  filename_template: string | null;
  pairs: Pairs;
  creator: string | null;
  copyright: string | null;
  destination: Destination | null;
}

export interface ImportPreset {
  id: string;
  name: string;
  options: ImportOptions;
}

export interface ImportEntry {
  path: string;
  size: number;
  modified_at: string;
  captured_at: string | null;
  restore?: boolean;
}

export type ImportFileState = 'receiving' | 'staged' | 'sent' | 'skipped';

export interface ImportFile {
  position: number;
  shot: number;
  path: string;
  size: number;
  modified_at: string | null;
  captured_at: string | null;
  received: number;
  state: ImportFileState;
  asset_id: string | null;
  added: boolean;
}

export interface ImportSummary {
  id: string;
  name: string;
  created_at: string;
  finished_at: string | null;
  job_id: string | null;
  paused: boolean;
  total: number;
  staged: number;
  sent: number;
  size: number;
  received: number;
  library_root: string | null;
  waiting: number;
}

export interface ImportRecord extends ImportSummary {
  files: ImportFile[];
}

export interface KnownPhoto {
  asset_id: string;
  trashed: boolean;
}

export interface ImportServer {
  extensions: string[];
  room: number | null;
  cloudflare: boolean;
}

export function importServer(): Promise<ImportServer> {
  return getJson('/api/imports/server', undefined, SILENT);
}

export function listImports(): Promise<ImportSummary[]> {
  return getJson('/api/imports', undefined, SILENT);
}

export function getImport(id: string): Promise<ImportRecord> {
  return getJson(url`/api/imports/${id}`, undefined, SILENT);
}

export function createImport(
  name: string,
  files: readonly ImportEntry[],
  options: ImportOptions
): Promise<ImportRecord> {
  return sendJson('POST', '/api/imports', { name, files, options }, undefined, SILENT);
}

export function knownPhotos(files: readonly ImportEntry[]): Promise<(KnownPhoto | null)[]> {
  return sendJson('POST', '/api/imports/known', { files }, undefined, SILENT);
}

export interface LayoutGroup {
  folder: string;
  date: string;
  count: number;
  extensions: string[];
}

export interface LayoutFolder {
  path: string;
  count: number;
  new: boolean;
}

export interface Layout {
  folders: LayoutFolder[];
  excluded_by: string | null;
}

export function importLayout(
  destination: Destination,
  groups: readonly LayoutGroup[]
): Promise<Layout> {
  return sendJson('POST', '/api/imports/layout', { destination, groups }, undefined, SILENT);
}

export function finishImport(id: string): Promise<ImportRecord> {
  return sendJson('POST', url`/api/imports/${id}/finish`, undefined, undefined, SILENT);
}

export function resumeImport(id: string): Promise<ImportRecord> {
  return sendJson('POST', url`/api/imports/${id}/resume`, undefined, undefined, SILENT);
}

export function discardImport(id: string): Promise<void> {
  return sendJson('DELETE', url`/api/imports/${id}`, undefined, undefined, SILENT);
}

export interface Chunk {
  offset: number;
  blob: Blob;
  sha1: string;
}

export async function sendChunk(
  id: string,
  position: number,
  { offset, blob, sha1 }: Chunk,
  signal: AbortSignal
): Promise<number> {
  const path = `${url`/api/imports/${id}/files/${position}`}?offset=${offset}`;
  const init: RequestInit = {
    method: 'PUT',
    headers: { 'x-chunk-sha1': sha1 },
    body: blob,
    redirect: 'manual',
    signal
  };
  const resp = await request(path, init, SILENT);
  return ((await resp.json()) as { received: number }).received;
}
