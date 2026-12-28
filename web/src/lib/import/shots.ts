import { countOf } from '#lib/utils/plural.ts';
import type { ImportEntry, Pairs } from '#lib/api/imports.ts';
import type { CardFile } from '#lib/import/card.ts';
import { fmtAperture, fmtFocal, fmtShutter } from '#lib/utils/exif.ts';
import type { GridAsset } from '#lib/browse/assetGridLayout.ts';
import type { Camera, Preview, ReadShot } from '#lib/import/reader/shot.ts';

export type Known = 'new' | 'known' | 'trashed';

export interface CardShot {
  id: string;
  name: string;
  folder: string;
  files: CardFile[];
  main: CardFile;
  look: CardFile;
  video: boolean;
  pair: boolean;
  size: number;
}

export interface ShotFacts {
  taken: string;
  orientation: number;
  rating: number;
  seconds: number | null;
  camera: Camera | null;
  previews: Preview[] | null;
}

export interface ImportItem extends CardShot, ShotFacts {
  known: Known;
  leftOut: number;
  localDateTime: string;
  exifInfo: null;
  shape: GridAsset;
}

const VIDEO = new Set(
  '3gp 3gpp avi flv insv m2t m2ts m4v mkv mov mp4 mpe mpeg mpg mts mxf ts vob webm wmv'.split(' ')
);
const IMAGE = new Set(
  'jpg jpeg jpe mpo png webp avif gif heic heif hif insp jxl jp2 tif tiff bmp psd svg'.split(' ')
);
const SIDECAR = 'xmp';

export function extensionOf(path: string): string {
  const name = path.slice(path.lastIndexOf('/') + 1);
  const dot = name.lastIndexOf('.');
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : '';
}

export function fileName(path: string): string {
  return path.slice(path.lastIndexOf('/') + 1);
}

export function folderOf(path: string): string {
  return path.slice(0, Math.max(0, path.lastIndexOf('/')));
}

function stem(path: string): string {
  const extension = extensionOf(path);
  return (extension ? path.slice(0, -extension.length - 1) : path).toLowerCase();
}

export function groupShots(
  files: readonly CardFile[],
  accepted: ReadonlySet<string>
): { shots: CardShot[]; left: CardFile[] } {
  const left: CardFile[] = [];
  const sidecars: CardFile[] = [];
  const groups = new Map<string, CardFile[]>();
  const byFile = new Map<string, CardFile[]>();
  for (const entry of files) {
    const extension = extensionOf(entry.path);
    if (extension === SIDECAR) sidecars.push(entry);
    else if (!accepted.has(extension) || entry.file.size === 0) left.push(entry);
    else {
      const group = groups.get(stem(entry.path)) ?? [];
      group.push(entry);
      groups.set(stem(entry.path), group);
      byFile.set(entry.path.toLowerCase(), group);
    }
  }
  for (const entry of sidecars) {
    const group = byFile.get(stem(entry.path)) ?? groups.get(stem(entry.path));
    if (group && entry.file.size > 0) group.push(entry);
    else left.push(entry);
  }
  return { shots: [...groups].map(([id, group]) => shotOf(id, group)), left };
}

function kindOf({ path }: CardFile): 'sidecar' | 'video' | 'image' | 'raw' {
  const extension = extensionOf(path);
  if (extension === SIDECAR) return 'sidecar';
  if (VIDEO.has(extension)) return 'video';
  return IMAGE.has(extension) ? 'image' : 'raw';
}

export function withFiles<T extends CardShot>(shot: T, wanted: (file: CardFile) => boolean): T {
  return { ...shot, ...shotOf(shot.id, shot.files.filter(wanted)), look: shot.look };
}

export function withPairs(item: ImportItem, pairs: Pairs): ImportItem {
  if (!item.pair || pairs === 'stack' || pairs === 'separate') return item;
  const unwanted = pairs === 'raw' ? 'image' : 'raw';
  const out = new Set(
    item.files.filter((file) => kindOf(file) === unwanted).map(({ path }) => path.toLowerCase())
  );
  const keeps = (file: CardFile): boolean =>
    !out.has(file.path.toLowerCase()) && !(kindOf(file) === 'sidecar' && out.has(stem(file.path)));
  return { ...withFiles(item, keeps), leftOut: out.size };
}

export function leftOutText(items: readonly ImportItem[], pairs: Pairs | undefined): string | null {
  const count = items.reduce((sum, item) => sum + item.leftOut, 0);
  return count > 0 ? countOf(count, pairs === 'raw' ? 'JPEG file' : 'RAW file') : null;
}

function shotOf(id: string, files: CardFile[]): CardShot {
  const find = (kind: string): CardFile | undefined => files.find((f) => kindOf(f) === kind);
  const raw = find('raw');
  const image = find('image');
  const main = raw ?? image ?? find('video') ?? (files[0] as CardFile);
  return {
    id,
    files,
    main,
    look: image ?? main,
    name: fileName(main.path),
    folder: folderOf(main.path),
    video: !raw && !image,
    pair: raw !== undefined && image !== undefined,
    size: files.reduce((sum, { file }) => sum + file.size, 0)
  };
}

function wallClock(time: Date): string {
  return new Date(time.getTime() - time.getTimezoneOffset() * 60_000).toISOString().slice(0, 19);
}

export function cameraTime(taken: string | null, modified: number): string {
  if (!taken) return wallClock(new Date(modified));
  return taken.endsWith('Z') ? wallClock(new Date(taken)) : taken.slice(0, 19);
}

export function readItem(shot: CardShot, read: ReadShot | null): ImportItem {
  const largest = read?.previews.at(-1);
  const orientation = read?.orientation ?? 1;
  const ratio = largest ? largest.width / largest.height : shot.video ? 16 / 9 : 3 / 2;
  const taken = cameraTime(read?.taken ?? null, shot.main.file.lastModified);
  return {
    ...shot,
    taken,
    orientation,
    rating: read?.rating ?? 0,
    seconds: read?.seconds ?? null,
    camera: read?.camera ?? null,
    previews: read?.previews ?? null,
    known: 'new',
    leftOut: 0,
    localDateTime: `${taken}.000Z`,
    exifInfo: null,
    shape: {
      exifInfo: { exifImageWidth: orientation > 4 ? 1 / ratio : ratio, exifImageHeight: 1 }
    }
  };
}

export function entriesOf(item: ImportItem): ImportEntry[] {
  return item.files.map(({ path, file }) => ({
    path,
    size: file.size,
    modified_at: new Date(file.lastModified).toISOString(),
    captured_at: item.taken,
    restore: item.known === 'trashed'
  }));
}

const BATCH_DAYS = 30;
const BATCH_SHOTS = 500;

export function dayBatches(items: readonly ImportItem[]): ImportItem[][] {
  const batches: ImportItem[][] = [];
  const days = new Set<string>();
  let batch: ImportItem[] = [];
  for (const item of [...items].sort((a, b) => (a.taken < b.taken ? -1 : 1))) {
    const day = item.taken.slice(0, 10);
    if (batch.length >= BATCH_SHOTS || (!days.has(day) && days.size >= BATCH_DAYS)) {
      batches.push(batch);
      batch = [];
      days.clear();
    }
    days.add(day);
    batch.push(item);
  }
  if (batch.length > 0) batches.push(batch);
  return batches;
}

export function extensionCounts(files: readonly CardFile[]): string {
  const counts = new Map<string, number>();
  for (const { path } of files) {
    const kind = extensionOf(path).toUpperCase() || 'other';
    counts.set(kind, (counts.get(kind) ?? 0) + 1);
  }
  const parts = [...counts].sort((a, b) => b[1] - a[1]).map(([kind, count]) => `${count} ${kind}`);
  const shown = parts.slice(0, 3);
  if (parts.length > 3) shown.push('more');
  return shown.length > 1
    ? `${shown.slice(0, -1).join(', ')} and ${shown.at(-1)}`
    : (shown[0] ?? '');
}

export function shotLabel({ name, pair, files }: CardShot): string {
  if (!pair) return name;
  const image = files.map(({ path }) => extensionOf(path)).find((ext) => IMAGE.has(ext));
  return `${name} + ${(image ?? 'jpg').toUpperCase()}`;
}

export function takenText({ localDateTime }: ImportItem): string {
  const taken = new Date(localDateTime).toLocaleString('en-GB', {
    timeZone: 'UTC',
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit'
  });
  return taken.replace(' at ', ', ');
}

export function cameraText({ camera }: ImportItem): string {
  return [
    camera?.model,
    camera && fmtFocal(camera.focal),
    camera?.exposure ? fmtShutter(String(camera.exposure)) : null,
    camera && fmtAperture(camera.aperture),
    camera?.iso ? `ISO ${camera.iso}` : null
  ]
    .filter(Boolean)
    .join(' · ');
}

export function cameraLine(item: ImportItem): string {
  return [takenText(item), cameraText(item)].filter(Boolean).join(' · ');
}

export function mediaText(items: readonly Pick<CardShot, 'video'>[]): string {
  const videos = items.filter(({ video }) => video).length;
  const photos = items.length - videos;
  const parts = [
    photos > 0 || videos === 0 ? countOf(photos, 'photo') : null,
    videos > 0 ? countOf(videos, 'video') : null
  ];
  return parts.filter((part) => part !== null).join(', ');
}
