import {
  expect,
  type BrowserContext,
  type Locator,
  type Page,
  type Request,
  type Route
} from '@playwright/test';
import { deflateSync } from 'node:zlib';
import type { ExifInfo } from '../src/lib/types/asset';
import type { EditRecord } from '../src/lib/types/edits';
import {
  matchesExif,
  matchesMedia,
  matchesIds,
  matchesManagedTags,
  searchShapeProblem,
  suggestions,
  type ExifFilter,
  type IdSet,
  type ManagedFilter,
  type MockAlbum,
  type MockAlbumMember,
  type MockPerson
} from './searchMocks';
import { PlacesMock, type MockPlaces } from './placesMocks';
import { CaptureTimeMock } from './captureTimeMocks';
import { ReplacingUploads } from './replaceMocks';

export const STORED_PRESET_TOOLS: Record<string, boolean> = {
  dcp: false,
  white_balance: false,
  tone: true,
  presence: true,
  hdr: false,
  curves: true,
  hsl: true,
  color_grading: true,
  bw: true,
  lut: true,
  sharpening: true,
  noise_reduction: true,
  lens: false,
  lens_blur: false,
  vignette: true,
  grain: true,
  geometry: false,
  masks: false,
  retouch: false
};

const CRC_TABLE: number[] = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(buf: Buffer): number {
  let c = 0xffffffff;
  for (const b of buf) c = CRC_TABLE[(c ^ b) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type: string, data: Buffer): Buffer {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
}

export function makePng(width: number, height: number, fill = 0): Buffer {
  return encodePng(width, height, Buffer.alloc(width * 3, fill));
}

export function makeStripesPng(
  width: number,
  height: number,
  colors: readonly (readonly [number, number, number])[]
): Buffer {
  const pixels = Array.from({ length: width }, (_, x) => {
    const color = colors[Math.floor((x * colors.length) / width)] ?? [0, 0, 0];
    return Buffer.from(color);
  });
  return encodePng(width, height, Buffer.concat(pixels));
}

function encodePng(width: number, height: number, pixels: Buffer): Buffer {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  const row = Buffer.concat([Buffer.alloc(1), pixels]);
  const raw = Buffer.concat(Array.from({ length: height }, () => row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk('IHDR', ihdr),
    pngChunk('IDAT', deflateSync(raw)),
    pngChunk('IEND', Buffer.alloc(0))
  ]);
}

export const PNG_1X1: Buffer = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=',
  'base64'
);

export const JPEG_BLOB: Buffer = Buffer.from(
  '/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAAEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQH/2wBDAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQH/wAARCAABAAEDASIAAhEBAxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAr/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFAEBAAAAAAAAAAAAAAAAAAAAAP/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAMAwEAAhEDEQA/AL+AB//Z',
  'base64'
);

export const ASSET_ID = '00000000-0000-0000-0000-000000000001';
export const ACCOUNT_NAME = /^Account( [A-Z0-9]{1,2})?$/;
export const ZOOM_NAME = /^Zoom (Fit|\d+%)$/;
export const SESSION_USER = {
  id: '00000000-0000-0000-0000-0000000000aa',
  email: 'user@example.com',
  name: 'Test User',
  is_admin: true,
  auth_kind: 'password'
};

export const ASSET_SUMMARY = {
  id: ASSET_ID,
  originalFileName: 'IMG_0001.ARW',
  type: 'IMAGE',
  fileCreatedAt: '2024-01-01T00:00:00Z',
  updatedAt: '2024-01-01T00:00:00Z',
  checksum: 'aaaa',
  isFavorite: false,
  exifInfo: null
};

export const ASSET_EXIF = { exifImageWidth: 6000, exifImageHeight: 4000 };

export type MockMapMarker = {
  id: string;
  lat: number;
  lon: number;
  city?: string | null;
  state?: string | null;
  country?: string | null;
};

export type MockLocatedAsset = {
  id: string;
  latitude: number;
  longitude: number;
  minutes?: number;
  timeZone?: string;
};

export type MockPlace = { name: string; detail: string | null; lat: number; lon: number };

export type MockPlaceName = { city: string | null; state: string | null; country: string | null };

export type MockMapSettings = {
  styleLight: string | null;
  styleDark: string | null;
  geocoderUrl: string;
};

export type MockTag = {
  id: string;
  name: string;
  value: string;
  parentId?: string | null;
  color?: string | null;
  assetCount?: number;
};

export type MockAssetSummary = Omit<typeof ASSET_SUMMARY, 'exifInfo'> & {
  exifInfo: Partial<ExifInfo> | null;
  tags?: MockTag[];
  ownerId?: string;
  libraryId?: string;
  createdAt?: string;
  localDateTime?: string;
  duration?: number | null;
};

export function numberedAssets(
  count: number,
  fields: Partial<MockAssetSummary> = {}
): MockAssetSummary[] {
  return Array.from({ length: count }, (_, index) => {
    const suffix = String(index + 1).padStart(12, '0');
    return {
      ...ASSET_SUMMARY,
      id: `00000000-0000-0000-0000-${suffix}`,
      originalFileName: `IMG_${String(index + 1).padStart(4, '0')}.ARW`,
      checksum: suffix,
      ...fields
    };
  });
}

export function asVideo(asset: MockAssetSummary, duration = 42_000): MockAssetSummary {
  return {
    ...asset,
    originalFileName: asset.originalFileName.replace(/^IMG_(\d+)\.ARW$/, 'CLIP_$1.MP4'),
    type: 'VIDEO',
    duration
  };
}

export const ASSET_DETAIL = {
  ...ASSET_SUMMARY,
  originalMimeType: 'image/x-sony-arw',
  tags: []
};

export const NEUTRAL_RECORD = {
  schema_version: 1,
  asset_id: ASSET_ID,
  immich_updated_at: null,
  immich_checksum: null,
  renderer_version: 'test',
  manifest: { schema_version: 1, ops: {} },
  updated_at: '2024-01-01T00:00:00Z',
  hash: 'hash-neutral'
};

export function jobsPanel(page: Page): Locator {
  return page
    .getByRole('complementary', { name: 'Jobs' })
    .or(page.getByRole('dialog', { name: 'Jobs' }));
}

export function jobToasts(page: Page): Locator {
  return page.getByTestId('job-toast-outcome');
}

export function presetMenuTrigger(scope: Page | Locator): Locator {
  return scope.getByRole('button', { name: /^Export preset:/ });
}

export async function openToastedJob(page: Page): Promise<Locator> {
  await page.getByRole('button', { name: 'Details', exact: true }).click();
  return jobsPanel(page);
}

export function json(data: unknown, status = 200): Parameters<Route['fulfill']>[0] {
  return { status, contentType: 'application/json', body: JSON.stringify(data) };
}

export function apiRequest(page: Page, method: string, path: string): Promise<Request> {
  return page.waitForRequest(
    (req) => req.method() === method && new URL(req.url()).pathname === path
  );
}

export function png(): Parameters<Route['fulfill']>[0] {
  return { status: 200, contentType: 'image/png', body: PNG_1X1 };
}

export const PNG_64: Buffer = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAATUlEQVR4nO3PMQEAAAgDoOU0sbGM4LUPGpAp27IICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICHwOg/Mxlm5wPxYAAAAASUVORK5CYII=',
  'base64'
);

export interface CopyRecord {
  id: string;
  source_asset_id: string;
  name: string | null;
  created_at: string;
}

export interface PreviewRequest {
  max_edge: number;
  edits: Record<string, unknown>;
  preview_mode: unknown;
  lane?: string;
  roi?: [number, number, number, number] | null;
  scopes?: boolean;
  hdr?: boolean;
  hdr_range?: boolean;
  output_color_space?: string;
  proof_color_space?: string | null;
  gamut_warn?: boolean;
  clip_warn?: boolean;
}

export function recordViewPreviews(into: PreviewRequest[]): (req: PreviewRequest) => void {
  return (req) => {
    if (req.lane !== 'mask_thumb') into.push(req);
  };
}

const SCOPE_SHAPES: Record<string, { tag: number; width: number; height: number; ch: number }> = {
  waveform: { tag: 0, width: 512, height: 256, ch: 1 },
  parade: { tag: 1, width: 192, height: 256, ch: 3 },
  vectorscope: { tag: 2, width: 384, height: 384, ch: 1 }
};

export const HDR_SCOPE_ROWS = 100;

export function scopePayload(kind: string, headroomStops = 0): Buffer {
  const base = SCOPE_SHAPES[kind] ?? SCOPE_SHAPES.waveform;
  if (!base) throw new Error(`unknown scope kind ${kind}`);
  const hdr = headroomStops > 0;
  const shape =
    base.tag === 2
      ? { ...base, ch: hdr ? 2 : 1 }
      : { ...base, height: base.height + (hdr ? HDR_SCOPE_ROWS : 0) };
  const header = Buffer.alloc(20);
  header.write('SCOP', 0, 'ascii');
  header.writeUInt8(2, 4);
  header.writeUInt8(shape.tag, 5);
  header.writeUInt8(shape.ch, 6);
  header.writeUInt16LE(shape.width, 8);
  header.writeUInt16LE(shape.height, 10);
  header.writeUInt32LE(1000, 12);
  header.writeFloatLE(headroomStops, 16);
  const body = Buffer.alloc(shape.width * shape.height * shape.ch, 128);
  return Buffer.concat([header, body]);
}

export interface MockAppearance {
  mode: 'system' | 'light' | 'dark';
  light_theme: string;
  dark_theme: string;
  accents: Record<string, string>;
}

export const DEFAULT_APPEARANCE: MockAppearance = {
  mode: 'dark',
  light_theme: 'immich-edit-light',
  dark_theme: 'immich-edit-dark',
  accents: {}
};

function autoFitting(opts: InstallOpts): string[] {
  const camera = opts.dcpMatch?.camera_model;
  if (typeof camera !== 'string') return [];
  return (opts.dcpProfiles ?? [])
    .filter((profile) => profile.camera_model === camera)
    .map((profile) => String(profile.id));
}

export interface InstallOpts {
  assets?: MockAssetSummary[];
  searchPages?: MockAssetSummary[][];
  total?: number;
  edits?: Array<{ id: string; hash: string; updated_at: string; hdr?: boolean }>;
  presets?: Array<Record<string, unknown>>;
  dcpProfiles?: Array<Record<string, unknown>>;
  dcpMatch?: Record<string, unknown> | null;
  dcpFitting?: string[];
  onPresetCreate?: (body: Record<string, unknown>) => void;
  onPresetDelete?: (id: string) => void;
  onPresetUpdate?: (id: string, body: Record<string, unknown>) => void;
  watermarks?: Array<Record<string, unknown>>;
  exportPresets?: Array<Record<string, unknown>>;
  earlierExports?: (query: EarlierExportsQuery) => EarlierExportsFound;
  luts?: Array<Record<string, unknown>>;
  editRecord?: EditRecord;
  onExport?: (route: Route) => Promise<void> | void;
  onHistory?: (route: Route) => Promise<void> | void;
  onRestore?: (route: Route) => Promise<void> | void;
  onWhiteBalance?: (route: Route) => Promise<void> | void;
  asShot?: { raw: boolean; kelvin: number; tint: number };
  onPreview?: (req: PreviewRequest) => void;
  onSave?: (body: Record<string, unknown>) => void;
  onSmart?: (body: Record<string, unknown>) => void;
  onMetadata?: (body: Record<string, unknown>) => Promise<void> | void;
  smartFails?: boolean;
  previewBody?: Buffer;
  previewRender?: (req: PreviewRequest) => Buffer;
  thumbnailRender?: (id: string) => Buffer;
  sourceSize?: { w: number; h: number };
  previewMeta?: Record<string, unknown>;
  previewHdr?: { source: Record<string, unknown> | null; enabled: boolean; headroom_stops: number };
  hdrFiles?: string[];
  onRenderUrl?: (url: URL) => void;
  scopeHeadroom?: number;
  faces?: Array<Record<string, number | string | boolean | null>>;
  renderer?: 'auto' | 'browser' | 'server';
  mapMarkers?: MockMapMarker[];
  mapStyle?: string | null;
  mapSearch?: boolean;
  onLocations?: (items: MockLocatedAsset[]) => void;
  onLocationRemoved?: (ids: string[]) => void;
  mapPlaces?: MockPlace[];
  placeName?: MockPlaceName | null;
  mapSettings?: MockMapSettings;
  onMapSettings?: (body: MockMapSettings) => void;
  tags?: MockTag[];
  people?: MockPerson[];
  albums?: MockAlbum[];
  onTagAsset?: (change: { tagId: string; assetId: string; added: boolean }) => void;
  structuredSearch?: boolean;
  structuredSmart?: boolean;
  albumPin?: boolean;
  tagRename?: boolean;
  smartSearch?: boolean;
  ocr?: boolean;
  trash?: boolean;
  replacingUploads?: boolean;
  appearance?: MockAppearance;
  onAppearance?: (body: MockAppearance) => void;
  pinnedSettings?: string[] | null;
  shortcuts?: Record<string, string[]>;
  desktopSections?: { id: string; hidden: boolean }[] | null;
  touchSubviews?: { id: string; hidden: boolean }[] | null;
  onPreferences?: (body: Record<string, unknown>) => void;
  tileOverlay?: { icons: string[]; details: string[] } | null;
  savedViews?: MockSavedView[];
  places?: MockPlaces | PlacesMock;
  captureTime?: CaptureTimeMock;
  metadataPushConsented?: boolean;
}

export interface EarlierExportsQuery {
  asset_ids: string[];
  presets: string[];
}

export interface EarlierExportsFound {
  photos: number;
  files: Array<{ filename: string; exported_at: string }>;
}

export interface MockSavedView {
  id: string;
  name: string;
  url: string;
  created_at: string;
  updated_at: string;
}

function mockAlbumMembers(album: MockAlbum): MockAlbumMember[] {
  if (album.members) return album.members;
  const ownerId = album.ownerId ?? SESSION_USER.id;
  if (ownerId === SESSION_USER.id) {
    return [{ userId: ownerId, name: SESSION_USER.name, role: 'owner' }];
  }
  return [
    { userId: ownerId, name: 'Anne Berg', role: 'owner' },
    { userId: SESSION_USER.id, name: SESSION_USER.name, role: 'viewer' }
  ];
}

export function mockAlbumSummary(album: MockAlbum) {
  return {
    id: album.id,
    albumName: album.albumName,
    description: album.description ?? '',
    assetCount: album.assetIds.length,
    albumThumbnailAssetId: album.albumThumbnailAssetId ?? null,
    updatedAt: album.updatedAt ?? null,
    ownerId: album.ownerId ?? SESSION_USER.id,
    shared: album.shared ?? false,
    isPinned: album.isPinned ?? false,
    startDate: album.startDate ?? null,
    endDate: album.endDate ?? null,
    members: mockAlbumMembers(album)
  };
}

export async function installMocks(
  page: Page | BrowserContext,
  opts: InstallOpts = {}
): Promise<void> {
  const choice = opts.renderer ?? 'server';
  if (choice !== 'auto') {
    await page.addInitScript(
      (stored) => localStorage.setItem('immich-edit:renderer', stored),
      JSON.stringify({ choice })
    );
  }
  if (opts.metadataPushConsented) {
    await page.addInitScript(() => {
      localStorage.setItem('immich-edit:settings', JSON.stringify({ metadataPushConsented: true }));
    });
  }
  const assets: MockAssetSummary[] = structuredClone(opts.assets ?? [ASSET_SUMMARY]);
  const presets: Array<Record<string, unknown>> = (opts.presets ?? []).map((preset) => ({
    tools: STORED_PRESET_TOOLS,
    ...preset
  }));
  const watermarks = [...(opts.watermarks ?? [])];
  const exportPresets: Array<Record<string, unknown>> = (opts.exportPresets ?? []).map(
    (preset) => ({
      replace_original: false,
      is_default: false,
      ...preset
    })
  );
  const savedViews: MockSavedView[] = [...(opts.savedViews ?? [])];
  let savedViewSeq = savedViews.length;
  const places = opts.places instanceof PlacesMock ? opts.places : new PlacesMock(opts.places);
  let appearance: MockAppearance = opts.appearance ?? DEFAULT_APPEARANCE;
  let preferences: Record<string, unknown> = {
    pinned_settings: opts.pinnedSettings === undefined ? [] : opts.pinnedSettings,
    mask_overlay_color: null,
    shortcuts: opts.shortcuts ?? {},
    desktop_sections: opts.desktopSections ?? null,
    touch_subviews: opts.touchSubviews ?? null,
    crop_ratios: null,
    tile_overlay: opts.tileOverlay ?? null
  };
  const copies: CopyRecord[] = [];
  const trashed = new Set<string>();
  const replacing = opts.replacingUploads ? new ReplacingUploads(assets, trashed) : null;
  const tagList: MockTag[] = [...(opts.tags ?? [])];
  const assetTags = new Map<string, MockTag[]>();
  const mapMarkers: MockMapMarker[] = [...(opts.mapMarkers ?? [])];
  function placeAsset(id: string, latitude: number, longitude: number): void {
    const place = opts.placeName ?? null;
    const asset = assets.find((a) => a.id === id);
    if (asset) {
      asset.exifInfo = {
        ...asset.exifInfo,
        latitude,
        longitude,
        city: place?.city ?? null,
        state: place?.state ?? null,
        country: place?.country ?? null
      };
    }
    const marker = { id, lat: latitude, lon: longitude, ...place };
    const index = mapMarkers.findIndex((m) => m.id === id);
    if (index === -1) mapMarkers.push(marker);
    else mapMarkers[index] = marker;
  }
  function unplaceAsset(id: string): void {
    const asset = assets.find((a) => a.id === id);
    if (asset) {
      asset.exifInfo = {
        ...asset.exifInfo,
        latitude: null,
        longitude: null,
        city: null,
        state: null,
        country: null
      };
    }
    const index = mapMarkers.findIndex((m) => m.id === id);
    if (index !== -1) mapMarkers.splice(index, 1);
  }
  let mapSettings: MockMapSettings = opts.mapSettings ?? {
    styleLight: null,
    styleDark: null,
    geocoderUrl: 'https://photon.komoot.io'
  };
  const tagsOf = (id: string, fallback: MockTag[] | undefined): MockTag[] =>
    assetTags.get(id) ?? fallback ?? [];
  const people = opts.people ?? [];
  const albums = [...(opts.albums ?? [])];
  const matchesPeople = (id: string, set: IdSet | undefined): boolean =>
    matchesIds(
      people.filter((person) => person.assetIds.includes(id)).map((person) => person.id),
      set
    );
  const matchesAlbums = (id: string, set: IdSet | undefined): boolean =>
    matchesIds(
      albums.filter((album) => album.assetIds.includes(id)).map((album) => album.id),
      set
    );
  type MockSort = { field?: unknown; direction?: unknown } | undefined;
  const capturedAt = (a: MockAssetSummary): string =>
    opts.structuredSearch ? (a.localDateTime ?? a.fileCreatedAt) : a.fileCreatedAt;
  const ordered = (sort: MockSort, items: MockAssetSummary[] = assets): MockAssetSummary[] => {
    if (sort?.direction !== 'asc' && sort?.direction !== 'desc') return items;
    const sign = sort.direction === 'asc' ? 1 : -1;
    if (sort.field === 'rating' || sort.field === 'size') {
      const value = (a: MockAssetSummary): number | null =>
        (sort.field === 'rating' ? a.exifInfo?.rating : a.exifInfo?.fileSizeInByte) ?? null;
      return items.slice().sort((a, b) => {
        const x = value(a);
        const y = value(b);
        if (x === y) return a.id.localeCompare(b.id) * sign;
        if (x === null || y === null) return x === null ? 1 : -1;
        return (x - y) * sign;
      });
    }
    const at = (a: MockAssetSummary): number =>
      Date.parse(sort.field === 'added' ? (a.createdAt ?? a.fileCreatedAt) : capturedAt(a));
    return items.slice().sort((a, b) => (at(a) - at(b)) * sign);
  };
  const expanded = (list: MockAssetSummary[] = assets) =>
    list.flatMap((a) => [
      a,
      ...copies
        .filter((c) => c.source_asset_id === a.id)
        .map((c) => ({ ...a, id: c.id, copyOf: a.id, copyLabel: c.name }))
    ]);
  const frameHeaders = (frame: boolean): Record<string, string> => ({
    'x-preview-meta-id': 'meta-1',
    ...(opts.previewHdr ? { 'x-hdr': JSON.stringify({ ...opts.previewHdr, frame }) } : {})
  });
  const previewPng = (frame = false): Parameters<Route['fulfill']>[0] =>
    opts.previewBody
      ? {
          status: 200,
          contentType: 'image/png',
          headers: frameHeaders(frame),
          body: opts.previewBody
        }
      : { ...png(), headers: frameHeaders(frame) };
  type DatedFilter = {
    takenAfter?: string;
    takenBefore?: string;
    takenLocal?: { from?: string; until?: string };
  };
  type Listed = MockAssetSummary & { copyOf?: string; tags: MockTag[] };
  const takenWithin = (a: MockAssetSummary, filter: DatedFilter): boolean => {
    const at = Date.parse(a.fileCreatedAt);
    if (filter.takenAfter && at < Date.parse(filter.takenAfter)) return false;
    if (filter.takenBefore && at > Date.parse(filter.takenBefore)) return false;
    const wall = new Date(a.localDateTime ?? a.fileCreatedAt).toISOString().slice(0, 19);
    const { from, until } = filter.takenLocal ?? {};
    return (!from || wall >= from) && (!until || wall < until);
  };
  const matching = (body: Record<string, unknown>, pageAssets: MockAssetSummary[]): Listed[] => {
    const filter = (body.filter ?? {}) as {
      scope?: { tag?: string };
      media?: string;
      albums?: IdSet;
      people?: IdSet;
      tags?: IdSet;
    } & ManagedFilter &
      ExifFilter &
      DatedFilter;
    const scopeTag = filter.scope?.tag;
    const tagIds = scopeTag && tagList.some((t) => t.id === scopeTag) ? [scopeTag] : [];
    return expanded(ordered(body.sort as MockSort, pageAssets))
      .filter((a) => !trashed.has(a.id.split('_')[0] ?? a.id))
      .filter((a) => takenWithin(a, filter))
      .filter((a) => matchesMedia(a, filter.media))
      .map((a): Listed => ({ ...a, tags: tagsOf(a.id, a.tags) }))
      .filter((a) => tagIds.length === 0 || a.tags.some((t) => tagIds.includes(t.id)))
      .filter((a) => matchesManagedTags(a.tags, filter))
      .filter((a) =>
        matchesIds(
          a.tags.map((t) => t.id),
          filter.tags
        )
      )
      .filter((a) => matchesExif(a, filter))
      .filter((a) => matchesPeople(a.id.split('_')[0] ?? a.id, filter.people))
      .filter((a) => matchesAlbums(a.id.split('_')[0] ?? a.id, filter.albums));
  };
  const masterRuns = (items: Listed[]): Listed[][] =>
    items.reduce<Listed[][]>((runs, item) => {
      const last = runs.at(-1);
      if (item.copyOf && last) last.push(item);
      else runs.push([item]);
      return runs;
    }, []);
  const searchResult = (body: Record<string, unknown>) => {
    const pageNumber = typeof body.cursor === 'string' ? Number(body.cursor) : 1;
    if (opts.searchPages) {
      const items = matching(body, opts.searchPages[pageNumber - 1] ?? []);
      const nextCursor = pageNumber < opts.searchPages.length ? `${pageNumber + 1}` : null;
      return { items, nextCursor };
    }
    const size = typeof body.size === 'number' ? body.size : Number.POSITIVE_INFINITY;
    const runs = masterRuns(matching(body, assets));
    const items = runs.slice((pageNumber - 1) * size, pageNumber * size).flat();
    const nextCursor = pageNumber * size < runs.length ? `${pageNumber + 1}` : null;
    return { items, nextCursor };
  };
  const searchWindow = (body: Record<string, unknown>) => {
    const reach = (key: 'before' | 'after'): number => {
      const value = body[key] ?? body.radius ?? 250;
      return typeof value === 'number' ? value : 250;
    };
    const runs = masterRuns(matching({ ...body, size: undefined }, assets));
    const anchor = String(body.assetId).split('_')[0];
    const at = runs.findIndex((run) => run[0]?.id === anchor);
    if (at < 0) return { items: [], hasBefore: false, hasAfter: false };
    const start = Math.max(0, at - reach('before'));
    const end = Math.min(runs.length, at + reach('after') + 1);
    return {
      items: runs.slice(start, end).flat(),
      hasBefore: start > 0,
      hasAfter: end < runs.length
    };
  };
  const searchMonths = (body: Record<string, unknown>) => {
    const counts = new Map<string, number>();
    for (const a of matching({ ...body, sort: { field: 'taken', direction: 'desc' } }, assets)) {
      if (a.copyOf) continue;
      const month = new Date(capturedAt(a)).toISOString().slice(0, 7);
      counts.set(month, (counts.get(month) ?? 0) + 1);
    }
    return {
      months: [...counts]
        .sort(([a], [b]) => b.localeCompare(a))
        .map(([month, count]) => ({ month, count }))
    };
  };

  const searchLocate = (body: Record<string, unknown>) => {
    const sort = { field: 'taken', direction: body.direction === 'asc' ? 'asc' : 'desc' };
    const month = String(body.month);
    const inMonth = masterRuns(matching({ ...body, sort, size: undefined }, assets)).filter(
      (run) => (run[0] ? new Date(capturedAt(run[0])).toISOString().slice(0, 7) : '') === month
    );
    const offset = typeof body.offset === 'number' ? body.offset : 0;
    return { assetId: inMonth[Math.min(offset, inMonth.length - 1)]?.[0]?.id ?? null };
  };

  const searchCounts = (body: Record<string, unknown>) => {
    const edges = (Array.isArray(body.edges) ? body.edges : []).map((edge) =>
      Date.parse(String(edge))
    );
    const taken = matching({ ...body, sort: undefined, size: undefined }, assets)
      .filter((a) => !a.copyOf)
      .map((a) => Date.parse(capturedAt(a)));
    return {
      counts: edges.slice(1).map((end, at) => {
        const start = edges[at] ?? end;
        return taken.filter((t) => t >= start && t < end).length;
      })
    };
  };

  let scopeHdr = false;
  await page.route('**/api/**', async (route) => {
    const req = route.request();
    const url = new URL(req.url());
    const p = url.pathname;
    const method = req.method();

    if (p === '/api/setup/status') return route.fulfill(json({ configured: true }));
    if (p === '/api/auth/me') return route.fulfill(json(SESSION_USER));
    if (p === '/api/masks/models' && method === 'GET') {
      return route.fulfill(
        json({
          runtime: 'cpu',
          enabled: false,
          models: [],
          active: {},
          semantic_classes: [],
          semantic_groups: [],
          people_masks: false,
          parts_masks: false,
          parts_available: false,
          parts: [],
          part_groups: []
        })
      );
    }
    if (p === '/api/auth/sessions' && method === 'GET') {
      return route.fulfill(json({ sessions: [] }));
    }
    if (p === '/api/immich/capabilities') {
      const structured = opts.structuredSearch ?? false;
      const structuredSmart = opts.structuredSmart ?? false;
      const albumPin = opts.albumPin ?? false;
      return route.fulfill(
        json({
          immich_version: structuredSmart || albumPin ? '4.0.0' : structured ? '3.2.2' : '3.1.0',
          external_host: 'photos.example.net',
          structured_search: structured,
          structured_smart: structuredSmart,
          album_pin: albumPin,
          tag_rename: opts.tagRename ?? false,
          smart_search: opts.smartSearch ?? true,
          ocr: opts.ocr ?? true,
          trash: opts.trash ?? true,
          trash_days: 30
        })
      );
    }

    if (p.startsWith('/api/search/') && method === 'POST') {
      const problem = searchShapeProblem(
        p,
        (req.postDataJSON() as Record<string, unknown>) ?? {},
        opts.structuredSearch ?? false,
        opts.structuredSmart ?? false
      );
      if (problem) {
        return route.fulfill({
          status: 422,
          contentType: 'application/json',
          body: JSON.stringify({ message: problem })
        });
      }
    }

    if (p === '/api/search/smart') {
      const body = (req.postDataJSON() as Record<string, unknown>) ?? {};
      if (opts.onSmart) opts.onSmart(body);
      if (opts.smartFails)
        return route.fulfill({ status: 500, contentType: 'application/json', body: '{}' });
      return route.fulfill(json(searchResult(body)));
    }
    if (p === '/api/search/metadata') {
      const body = (req.postDataJSON() as Record<string, unknown>) ?? {};
      if (opts.onMetadata) await opts.onMetadata(body);
      return route.fulfill(json(searchResult(body)));
    }
    if (p === '/api/search/statistics') {
      const filter =
        (
          (req.postDataJSON() as {
            filter?: ManagedFilter &
              ExifFilter & { albums?: IdSet; people?: IdSet; tags?: IdSet; media?: string };
          }) ?? {}
        ).filter ?? {};
      const matching = assets.filter(
        (a) =>
          matchesMedia(a, filter.media) &&
          matchesManagedTags(tagsOf(a.id, a.tags), filter) &&
          matchesIds(
            tagsOf(a.id, a.tags).map((t) => t.id),
            filter.tags
          ) &&
          matchesExif(a, filter) &&
          matchesPeople(a.id, filter.people) &&
          matchesAlbums(a.id, filter.albums)
      );
      return route.fulfill(json({ total: opts.total ?? matching.length }));
    }
    if (p === '/api/search/suggestions') {
      return route.fulfill(json(suggestions(assets, req.postDataJSON())));
    }
    if (p === '/api/search/window') {
      return route.fulfill(
        json(searchWindow((req.postDataJSON() as Record<string, unknown>) ?? {}))
      );
    }
    if (p === '/api/search/counts') {
      return route.fulfill(
        json(searchCounts((req.postDataJSON() as Record<string, unknown>) ?? {}))
      );
    }
    if (p === '/api/search/locate') {
      return route.fulfill(
        json(searchLocate((req.postDataJSON() as Record<string, unknown>) ?? {}))
      );
    }
    if (p === '/api/search/months') {
      return route.fulfill(
        json(searchMonths((req.postDataJSON() as Record<string, unknown>) ?? {}))
      );
    }
    if (p === '/api/edits') {
      const entries = opts.edits ?? [];
      const list = (items: unknown[]) => json({ render_revision: 'mock-l1', items });
      if (url.searchParams.get('with_assets') !== 'true') return route.fulfill(list(entries));
      const byId = new Map(expanded().map((a) => [a.id, a]));
      return route.fulfill(list(entries.map((e) => ({ ...e, asset: byId.get(e.id) }))));
    }
    if (p === '/api/hdr-files') {
      return route.fulfill(json({ ids: opts.hdrFiles ?? [], scanning: false }));
    }
    if (p === '/api/folders/paths') return route.fulfill(json([]));
    if (p === '/api/albums/membership' && method === 'POST') {
      const { ids } = req.postDataJSON() as { ids: string[] };
      const holding = (id: string) =>
        albums.filter(({ assetIds }) => assetIds.includes(id)).map(mockAlbumSummary);
      return route.fulfill(json(Object.fromEntries(ids.map((id) => [id, holding(id)]))));
    }
    if (p === '/api/tags/membership' && method === 'POST') {
      const { ids } = req.postDataJSON() as { ids: string[] };
      const tagged = (id: string) =>
        tagsOf(id, assets.find((a) => a.id === id)?.tags).map((t) => ({ ...t, createdAt: null }));
      return route.fulfill(json(Object.fromEntries(ids.map((id) => [id, tagged(id)]))));
    }
    if (p === '/api/albums' && method === 'POST') {
      const { albumName, description } = req.postDataJSON() as {
        albumName: string;
        description?: string;
      };
      const album = {
        id: `album-${albums.length + 1}`,
        albumName: albumName.trim(),
        description,
        assetIds: []
      };
      albums.push(album);
      return route.fulfill(json(mockAlbumSummary(album)));
    }
    if (p === '/api/albums') {
      const holding = url.searchParams.get('assetId')?.split('_')[0];
      return route.fulfill(
        json(
          albums
            .filter(({ assetIds }) => !holding || assetIds.includes(holding))
            .map(mockAlbumSummary)
        )
      );
    }
    const albumMembers = albums.find((album) => p === `/api/albums/${album.id}/assets`);
    if (albumMembers && (method === 'PUT' || method === 'DELETE')) {
      const ids = (req.postDataJSON() as { ids: string[] }).ids;
      const kept = albumMembers.assetIds.filter((id) => !ids.includes(id));
      const assetIds = method === 'PUT' ? [...kept, ...ids] : kept;
      albums.splice(albums.indexOf(albumMembers), 1, { ...albumMembers, assetIds });
      return route.fulfill(json(ids.map((id) => ({ id, success: true }))));
    }
    const albumDetail = albums.find((album) => p === `/api/albums/${album.id}`);
    if (albumDetail && method === 'GET') return route.fulfill(json(mockAlbumSummary(albumDetail)));
    if (albumDetail && method === 'PATCH') {
      const patch = req.postDataJSON() as Partial<MockAlbum>;
      const updated = { ...albumDetail, ...patch };
      albums.splice(albums.indexOf(albumDetail), 1, updated);
      return route.fulfill(json(mockAlbumSummary(updated)));
    }
    const albumGone = albums.find(
      (album) =>
        (method === 'DELETE' && p === `/api/albums/${album.id}`) ||
        (method === 'DELETE' && p === `/api/albums/${album.id}/membership`)
    );
    if (albumGone) {
      albums.splice(albums.indexOf(albumGone), 1);
      return route.fulfill({ status: 204, body: '' });
    }
    if (p === '/api/tags' && method === 'POST') {
      const body = req.postDataJSON() as { name: string; parentId?: string; color?: string };
      const parent = tagList.find((t) => t.id === body.parentId);
      const created: MockTag = {
        id: `mock-tag-${tagList.length + 1}`,
        name: body.name,
        value: parent ? `${parent.value}/${body.name}` : body.name,
        parentId: parent?.id ?? null,
        color: body.color ?? null,
        assetCount: 0
      };
      tagList.push(created);
      return route.fulfill(json({ ...created, createdAt: null }));
    }
    const targetTag = tagList.find((t) => p === `/api/tags/${t.id}`);
    if (targetTag && (method === 'PATCH' || method === 'DELETE')) {
      const branch = (t: MockTag): boolean =>
        t.id === targetTag.id || t.value.startsWith(`${targetTag.value}/`);
      if (method === 'DELETE') {
        tagList.splice(0, tagList.length, ...tagList.filter((t) => !branch(t)));
        return route.fulfill({ status: 204, body: '' });
      }
      const patch = req.postDataJSON() as { name?: string; color?: string | null };
      if (patch.color !== undefined) targetTag.color = patch.color;
      if (patch.name !== undefined) {
        const from = targetTag.value;
        const to = `${from.slice(0, from.length - targetTag.name.length)}${patch.name}`;
        for (const t of tagList.filter(branch)) t.value = `${to}${t.value.slice(from.length)}`;
        targetTag.name = patch.name;
      }
      return route.fulfill(json({ ...targetTag, createdAt: null }));
    }
    if (p === '/api/tags') {
      if (method === 'PUT') {
        const values = (req.postDataJSON() as { tags: string[] }).tags;
        const upserted = values.map((value) => {
          const existing = tagList.find((t) => t.value === value);
          if (existing) return existing;
          const tag = {
            id: `mock-tag-${tagList.length + 1}`,
            name: value.split('/').at(-1) ?? value,
            value
          };
          tagList.push(tag);
          return tag;
        });
        return route.fulfill(json(upserted.map((t) => ({ ...t, createdAt: null }))));
      }
      return route.fulfill(json(tagList.map((t) => ({ ...t, createdAt: null }))));
    }
    const tagAssetsMatch = p.match(/^\/api\/tags\/([^/]+)\/assets$/);
    if (tagAssetsMatch) {
      const [, tagId = ''] = tagAssetsMatch;
      const tag = tagList.find((t) => t.id === tagId);
      const added = method === 'PUT';
      const { ids = [] } = (req.postDataJSON() as { ids?: string[] } | null) ?? {};
      for (const assetId of ids) {
        const current = tagsOf(assetId, assets.find((a) => a.id === assetId)?.tags);
        assetTags.set(
          assetId,
          added && tag
            ? [...current.filter((t) => t.id !== tagId), tag]
            : current.filter((t) => t.id !== tagId)
        );
        opts.onTagAsset?.({ tagId, assetId, added });
      }
      return route.fulfill(json(ids.map((id) => ({ id, success: true }))));
    }
    if (p === '/api/map/config') {
      const style = opts.mapStyle ?? null;
      return route.fulfill(
        json({
          light: style,
          dark: style,
          source: style ? 'custom' : 'none',
          search: opts.mapSearch ?? false
        })
      );
    }
    if (p === '/api/map/markers') {
      const favorite = url.searchParams.get('favorite') === 'true';
      const markers = mapMarkers.filter(
        (marker) => !favorite || assets.find((a) => a.id === marker.id)?.isFavorite
      );
      return route.fulfill(
        json(markers.map((m) => ({ city: null, state: null, country: null, ...m })))
      );
    }
    if (p === '/api/assets/summaries' && method === 'POST') {
      const ids = (req.postDataJSON() as { ids: string[] }).ids;
      return route.fulfill(
        json(
          ids.flatMap((id) => {
            const found = assets.find((a) => a.id === id);
            return found ? [{ ...found, tags: tagsOf(found.id, found.tags) }] : [];
          })
        )
      );
    }
    if (p === '/api/map/search') {
      const q = (url.searchParams.get('q') ?? '').toLowerCase();
      return route.fulfill(
        json((opts.mapPlaces ?? []).filter((place) => place.name.toLowerCase().includes(q)))
      );
    }
    if (await places.handle(route, req, p, method)) return;
    if (replacing && (await replacing.handle(route, req, p, method))) return;
    if (await (opts.captureTime ?? new CaptureTimeMock()).handle(route, req, p, method)) return;
    if (p === '/api/map/reverse-geocode') {
      return route.fulfill(json(opts.placeName ?? null));
    }
    if (p === '/api/libraries/check') {
      return route.fulfill(json({ listed: true, libraries: [] }));
    }
    if (p === '/api/admin/map-settings') {
      if (method === 'PUT') {
        mapSettings = req.postDataJSON() as MockMapSettings;
        opts.onMapSettings?.(mapSettings);
      }
      return route.fulfill(json(mapSettings));
    }
    if (p === '/api/assets/locations' && method === 'PUT') {
      const { items } = req.postDataJSON() as { items: MockLocatedAsset[] };
      opts.onLocations?.(items);
      for (const { id, latitude, longitude } of items) placeAsset(id, latitude, longitude);
      return route.fulfill(json({ failed: [] }));
    }
    if (p === '/api/assets/location' && method === 'DELETE') {
      const { ids } = req.postDataJSON() as { ids: string[] };
      opts.onLocationRemoved?.(ids);
      for (const id of ids) unplaceAsset(id);
      return route.fulfill({ status: 204, body: '' });
    }
    if (p === '/api/people') {
      return route.fulfill(
        json(
          people
            .filter(({ name, isHidden }) => name !== '' && !isHidden)
            .map(({ id, name }) => ({
              id,
              name,
              isHidden: false,
              thumbnailPath: '',
              updatedAt: null
            }))
        )
      );
    }
    if (p === '/api/presets') {
      if (method === 'POST') {
        const body = (req.postDataJSON() as Record<string, unknown>) ?? {};
        opts.onPresetCreate?.(body);
        const created = {
          ...body,
          id: `preset-${presets.length + 1}`,
          favorite: false,
          created_at: '2024-01-01T00:00:00Z',
          updated_at: '2024-01-01T00:00:00Z'
        };
        presets.push(created);
        return route.fulfill({ ...json(created), status: 201 });
      }
      return route.fulfill(json(presets));
    }
    if (p === '/api/appearance') {
      if (method === 'PUT') {
        appearance = req.postDataJSON() as MockAppearance;
        opts.onAppearance?.(appearance);
      }
      return route.fulfill(json(appearance));
    }
    if (p === '/api/preferences') {
      if (method === 'PATCH') {
        const patch = req.postDataJSON() as Record<string, unknown>;
        opts.onPreferences?.(patch);
        preferences = { ...preferences, ...patch };
      }
      return route.fulfill(json(preferences));
    }
    if (p === '/api/export-outputs/query' && method === 'POST') {
      const query = req.postDataJSON() as EarlierExportsQuery;
      return route.fulfill(json(opts.earlierExports?.(query) ?? { photos: 0, files: [] }));
    }
    if (p === '/api/export-presets') {
      if (method === 'POST') {
        const created = {
          destination: 'download',
          replace_original: false,
          is_default: false,
          ...((req.postDataJSON() as Record<string, unknown>) ?? {}),
          id: `export-preset-${exportPresets.length + 1}`,
          created_at: '2024-01-01T00:00:00Z',
          updated_at: '2024-01-01T00:00:00Z'
        };
        exportPresets.push(created);
        return route.fulfill(json(created));
      }
      return route.fulfill(json(exportPresets));
    }
    if (p === '/api/export-presets/default' && method === 'PUT') {
      const { id } = req.postDataJSON() as { id: string | null };
      for (const preset of exportPresets) preset.is_default = preset.id === id;
      return route.fulfill({ status: 204, body: '' });
    }
    const exportPresetMatch = p.match(/^\/api\/export-presets\/([^/]+)$/);
    if (exportPresetMatch) {
      const idx = exportPresets.findIndex((e) => e.id === exportPresetMatch[1]);
      if (method === 'DELETE') {
        if (idx >= 0) exportPresets.splice(idx, 1);
        return route.fulfill({ status: 204, body: '' });
      }
      const updated = {
        ...exportPresets[idx],
        ...((req.postDataJSON() as Record<string, unknown>) ?? {})
      };
      exportPresets[idx] = updated;
      return route.fulfill(json(updated));
    }
    if (p === '/api/saved-views') {
      if (method === 'POST') {
        const body = req.postDataJSON() as { name: string; url: string };
        savedViewSeq += 1;
        const at = new Date(Date.UTC(2026, 0, 1, 0, 0, savedViewSeq)).toISOString();
        const created = {
          id: `saved-view-${savedViewSeq}`,
          name: body.name.trim(),
          url: body.url,
          created_at: at,
          updated_at: at
        };
        savedViews.push(created);
        return route.fulfill(json(created));
      }
      const listed = savedViews
        .slice()
        .sort(
          (a, b) =>
            a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }) ||
            a.created_at.localeCompare(b.created_at)
        );
      return route.fulfill(json(listed));
    }
    const savedViewMatch = p.match(/^\/api\/saved-views\/([^/]+)$/);
    if (savedViewMatch) {
      const idx = savedViews.findIndex((v) => v.id === savedViewMatch[1]);
      const found = savedViews[idx];
      if (!found) return route.fulfill(json({ error: 'not_found' }, 404));
      if (method === 'DELETE') {
        savedViews.splice(idx, 1);
        return route.fulfill({ status: 204, body: '' });
      }
      const body = req.postDataJSON() as { name: string; url: string };
      const updated = { ...found, name: body.name.trim(), url: body.url };
      savedViews[idx] = updated;
      return route.fulfill(json(updated));
    }
    if (p === '/api/luts') return route.fulfill(json(opts.luts ?? []));
    if (p === '/api/watermarks') {
      if (method === 'POST') {
        const created = {
          id: `wm-${watermarks.length + 1}`,
          name: url.searchParams.get('name') ?? '',
          width: 64,
          height: 32,
          size: req.postDataBuffer()?.length ?? 0,
          created_at: '2024-01-01T00:00:00Z'
        };
        watermarks.unshift(created);
        return route.fulfill({ ...json(created), status: 201 });
      }
      return route.fulfill(json(watermarks));
    }
    const watermarkMatch = p.match(/^\/api\/watermarks\/([^/]+)$/);
    if (watermarkMatch && method === 'DELETE') {
      const idx = watermarks.findIndex((w) => w.id === watermarkMatch[1]);
      if (idx >= 0) watermarks.splice(idx, 1);
      return route.fulfill({ status: 204, body: '' });
    }
    if (p === '/api/dcp') return route.fulfill(json(opts.dcpProfiles ?? []));
    if (p === '/api/dcp/match') return route.fulfill(json(opts.dcpMatch ?? null));
    if (p === '/api/dcp/fitting') return route.fulfill(json(opts.dcpFitting ?? autoFitting(opts)));
    if (p === '/api/jobs' && method === 'POST') {
      const body = JSON.parse(route.request().postData() ?? '{}') as {
        kind?: string;
        asset_ids?: string[];
      };
      return route.fulfill(
        json({
          id: 'job-queued',
          kind: body.kind ?? 'paste_edits',
          status: 'pending',
          target: {},
          params: {},
          total: body.asset_ids?.length ?? 0,
          completed: 0,
          failed: 0,
          cancelled_at: null,
          created_at: '2024-01-01T00:00:00Z',
          updated_at: '2024-01-01T00:00:00Z'
        })
      );
    }
    if (p === '/api/jobs') return route.fulfill(json([]));

    const presetMatch = p.match(/^\/api\/presets\/([^/]+)$/);
    if (presetMatch && method === 'DELETE') {
      opts.onPresetDelete?.(presetMatch[1]!);
      const idx = presets.findIndex((preset) => preset.id === presetMatch[1]);
      if (idx >= 0) presets.splice(idx, 1);
      return route.fulfill({ status: 204, body: '' });
    }
    if (presetMatch && method === 'PUT') {
      const body = JSON.parse(route.request().postData() ?? '{}');
      opts.onPresetUpdate?.(presetMatch[1]!, body);
      const idx = presets.findIndex((preset) => preset.id === presetMatch[1]);
      const updated = { ...(presets[idx] ?? {}), ...body };
      if (idx >= 0) presets[idx] = updated;
      return route.fulfill(json(updated));
    }

    const favoriteMatch = p.match(/^\/api\/presets\/([^/]+)\/favorite$/);
    if (favoriteMatch && method === 'PUT') {
      const body = JSON.parse(route.request().postData() ?? '{}') as { favorite?: unknown };
      const idx = presets.findIndex((preset) => preset.id === favoriteMatch[1]);
      if (idx < 0) return route.fulfill({ status: 404, body: '{}' });
      presets[idx] = { ...presets[idx], favorite: body.favorite === true };
      return route.fulfill(json(presets[idx]));
    }

    const assetMatch = p.match(/^\/api\/assets\/([^/]+)$/);
    if (assetMatch) {
      const id = assetMatch[1];
      const asset = assets.find((a) => a.id === id) ?? ASSET_SUMMARY;
      if (method === 'PUT' && (req.postDataJSON() as { rating?: unknown } | null)?.rating === 0) {
        return route.fulfill({ status: 400, body: '{}' });
      }
      return route.fulfill(
        json({
          ...ASSET_DETAIL,
          ...asset,
          originalMimeType: 'image/x-sony-arw',
          tags: tagsOf(asset.id, 'tags' in asset ? asset.tags : undefined)
        })
      );
    }

    const copiesMatch = p.match(/^\/api\/assets\/([^/]+)\/copies$/);
    if (copiesMatch) {
      const source = copiesMatch[1]!.split('_')[0]!;
      if (method === 'POST') {
        const body = (req.postDataJSON() as { name?: string } | null) ?? {};
        const record = {
          id: `${source}_${copies.filter((c) => c.source_asset_id === source).length + 1}`,
          source_asset_id: source,
          name: body.name ?? null,
          created_at: '2024-01-01T00:00:00Z'
        };
        copies.push(record);
        return route.fulfill({ ...json(record), status: 201 });
      }
      return route.fulfill(json(copies.filter((c) => c.source_asset_id === source)));
    }

    if ((p === '/api/trash' || p === '/api/trash/restore') && method === 'POST') {
      const { ids } = req.postDataJSON() as { ids: string[] };
      for (const id of ids) {
        if (p === '/api/trash') trashed.add(id);
        else trashed.delete(id);
      }
      return route.fulfill(json({ count: ids.length }));
    }

    const copyMatch = p.match(/^\/api\/copies\/([^/]+)$/);
    if (copyMatch) {
      const idx = copies.findIndex((c) => c.id === copyMatch[1]);
      if (method === 'DELETE') {
        if (idx >= 0) copies.splice(idx, 1);
        return route.fulfill({ status: 204, body: '' });
      }
      const body = (req.postDataJSON() as { name?: string | null } | null) ?? {};
      if (idx >= 0) copies[idx] = { ...copies[idx]!, name: body.name ?? null };
      return route.fulfill(json(copies[idx]));
    }

    if (p.match(/^\/api\/assets\/[^/]+\/faces$/)) {
      return route.fulfill(json(opts.faces ?? []));
    }

    const editsMatch = p.match(/^\/api\/assets\/([^/]+)\/edits$/);
    if (editsMatch) {
      if (method === 'DELETE') return route.fulfill({ status: 204, body: '' });
      if (method === 'PUT') {
        const body = (req.postDataJSON() as Record<string, unknown> | null) ?? {};
        if (opts.onSave) opts.onSave(body);
        const record = opts.editRecord ?? NEUTRAL_RECORD;
        return route.fulfill(
          json({
            ...record,
            asset_id: editsMatch[1],
            manifest: body.manifest ?? record.manifest
          })
        );
      }
      return route.fulfill(
        json({ ...(opts.editRecord ?? NEUTRAL_RECORD), asset_id: editsMatch[1] })
      );
    }

    if (p.match(/^\/api\/assets\/[^/]+\/edits\/history$/)) {
      if (opts.onHistory) return opts.onHistory(route);
      return route.fulfill(json([]));
    }

    if (p.match(/^\/api\/assets\/[^/]+\/snapshots$/) && method === 'GET') {
      return route.fulfill(json([]));
    }

    if (p.match(/^\/api\/assets\/[^/]+\/edits\/restore$/)) {
      if (opts.onRestore) return opts.onRestore(route);
      return route.fulfill(json(null));
    }

    if (p.match(/^\/api\/assets\/[^/]+\/edits\/white-balance\/as-shot$/)) {
      return route.fulfill(json(opts.asShot ?? { raw: true, kelvin: 5200, tint: 8 }));
    }

    if (p.match(/^\/api\/assets\/[^/]+\/edits\/white-balance(\/auto)?$/)) {
      if (opts.onWhiteBalance) return opts.onWhiteBalance(route);
      return route.fulfill(json({ mode: 'absolute', kelvin: 4300, tint: 6 }));
    }

    if (p.match(/^\/api\/assets\/[^/]+\/export$/)) {
      if (opts.onExport) return opts.onExport(route);
      return route.fulfill({
        status: 200,
        contentType: 'image/jpeg',
        headers: { 'content-disposition': 'attachment; filename="IMG_0001_edit.jpg"' },
        body: JPEG_BLOB
      });
    }

    const scope = p.match(/^\/api\/assets\/[^/]+\/preview\/meta\/[^/]+\/scope\/([a-z]+)$/);
    if (scope) {
      return route.fulfill({
        status: 200,
        contentType: 'application/octet-stream',
        body: scopePayload(scope[1] ?? 'waveform', scopeHdr ? opts.scopeHeadroom : 0)
      });
    }

    if (p.match(/^\/api\/assets\/[^/]+\/preview\/hdr$/)) {
      const frame =
        url.searchParams.get('hdr') === 'true' && url.searchParams.get('clip') !== 'true';
      return route.fulfill(json(opts.previewHdr ? { ...opts.previewHdr, frame } : null));
    }
    if (p.match(/^\/api\/assets\/[^/]+\/preview\/meta\//)) {
      const size = opts.sourceSize ?? { w: 6000, h: 4000 };
      return route.fulfill(
        json({
          width: size.w,
          height: size.h,
          source_w: size.w,
          source_h: size.h,
          renderer: 'cpu',
          is_raw: true,
          histogram: null,
          linear_histogram: null,
          has_scopes: true,
          ...(opts.previewMeta ?? {})
        })
      );
    }

    if (p.match(/^\/api\/assets\/[^/]+\/preview$/)) {
      if (method === 'POST') {
        const body = req.postDataJSON() as PreviewRequest | null;
        if (body && (body.max_edge < 64 || body.max_edge > 65535)) {
          return route.fulfill({ status: 400, body: `max_edge out of range: ${body.max_edge}` });
        }
        if (body) scopeHdr = !!(body.hdr || body.hdr_range);
        if (body && opts.onPreview) opts.onPreview(body);
        const frame = !!body?.hdr && !body.clip_warn && !body.gamut_warn;
        if (body && opts.previewRender) {
          return route.fulfill({
            status: 200,
            contentType: 'image/png',
            headers: frameHeaders(frame),
            body: opts.previewRender(body)
          });
        }
        return route.fulfill(previewPng(frame));
      }
      opts.onRenderUrl?.(url);
      const asked =
        url.searchParams.get('hdr') === 'true' && url.searchParams.get('clip') !== 'true';
      return route.fulfill(previewPng(asked));
    }
    if (p.match(/^\/api\/assets\/[^/]+\/preview/)) return route.fulfill(previewPng());
    const thumbnailMatch = p.match(
      /^\/api\/assets\/([^/]+)\/(?:thumbnail|thumb|edited-thumb|hdr-thumb)$/
    );
    if (thumbnailMatch) {
      opts.onRenderUrl?.(url);
      const body = opts.thumbnailRender?.(thumbnailMatch[1]!) ?? PNG_1X1;
      return route.fulfill({ status: 200, contentType: 'image/png', body });
    }
    if (p.match(/^\/api\/assets\/[^/]+\/presets\/[^/]+\/thumb$/)) {
      return route.fulfill({ status: 200, contentType: 'image/png', body: PNG_1X1 });
    }

    return route.fulfill(json({}));
  });
}

export async function openPresetStrip(page: Page): Promise<Locator> {
  await page.getByRole('button', { name: 'Show presets' }).click();
  return page.getByRole('region', { name: 'Presets' });
}

export async function presetAction(page: Page, item: string): Promise<void> {
  await page.getByRole('region', { name: 'Presets' }).getByRole('button', { name: item }).click();
}

export async function presetMenuAction(page: Page, item: string): Promise<void> {
  await presetAction(page, 'Preset actions');
  await page.locator('[data-popover-content]').getByRole('button', { name: item }).click();
}

export async function openPresetMenu(page: Page, preset: string): Promise<Locator> {
  await presetAction(page, `Actions for ${preset}`);
  return page.locator('[data-popover-content]');
}

export async function gotoAsset(page: Page): Promise<void> {
  await page.goto(`/assets/${ASSET_ID}`);
  await expect(page.getByRole('button', { name: /^Back/ })).toBeVisible();
  const toolbar = page.getByRole('navigation', { name: 'Editor toolbar' });
  await expect(toolbar.getByText(ASSET_SUMMARY.originalFileName)).toBeVisible();
}

export async function openAccountMenu(page: Page): Promise<Locator> {
  await page
    .getByRole('navigation', { name: 'Global navigation' })
    .getByRole('button', { name: ACCOUNT_NAME })
    .click();
  const menu = page
    .locator('[data-popover-content]')
    .filter({ has: page.getByRole('radiogroup', { name: 'Theme' }) });
  await expect(menu).toBeVisible();
  return menu;
}

export function settingsGroup(page: Page, title: string): Locator {
  return page.getByRole('main').getByRole('region', { name: title, exact: true });
}

export function settingsPages(page: Page): Locator {
  return page.getByRole('navigation', { name: 'Settings pages' });
}

export async function openFilters(page: Page, ...sections: string[]): Promise<Locator> {
  await page.getByRole('button', { name: /^Filters/ }).click();
  const name = 'Filters';
  const panel = page
    .getByRole('complementary', { name, exact: true })
    .or(page.getByRole('dialog', { name, exact: true }));
  for (const title of sections) await filterSection(panel, title).click();
  return panel;
}

export function filterSection(scope: Page | Locator, title: string): Locator {
  const escaped = title.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return scope.getByRole('button', { name: new RegExp(`^${escaped}( |$)`) });
}

export async function clippedBy(target: Locator, reach = 0): Promise<number> {
  return target.evaluate((element, reach) => {
    const box = element.getBoundingClientRect();
    const past = (clip: { top: number; right: number; bottom: number; left: number }) =>
      Math.max(
        clip.top - box.top + reach,
        box.bottom + reach - clip.bottom,
        clip.left - box.left + reach,
        box.right + reach - clip.right
      );
    let cut = past({ top: 0, left: 0, right: innerWidth, bottom: innerHeight });
    for (let up = element.parentElement; up && up !== document.body; up = up.parentElement) {
      const style = getComputedStyle(up);
      if (style.overflowX === 'visible' && style.overflowY === 'visible') continue;
      cut = Math.max(cut, past(up.getBoundingClientRect()));
    }
    return cut;
  }, reach);
}

export async function focusRingClipped(target: Locator): Promise<string> {
  await target.focus();
  const reach = await target.evaluate((el) => {
    const style = getComputedStyle(el);
    const spreads = [...style.boxShadow.matchAll(/0px 0px 0px (\d+(?:\.\d+)?)px/g)].map((m) =>
      Number(m[1])
    );
    return style.outlineStyle !== 'none'
      ? parseFloat(style.outlineWidth) + parseFloat(style.outlineOffset)
      : Math.max(0, ...spreads);
  });
  if (reach <= 0) return `no ring (${reach})`;
  return (await clippedBy(target, reach)) > 0 ? 'clipped' : '';
}

export function gridTileLink(page: Page, index = 0): Locator {
  return page.locator('[role="group"][data-name] > a').nth(index);
}

export async function openLoupeFromGrid(page: Page, index = 0): Promise<void> {
  await gridTileLink(page, index).click({ position: { x: 8, y: 8 } });
}
