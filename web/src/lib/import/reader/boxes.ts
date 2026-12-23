import { bytesToHex } from '@noble/hashes/utils.js';
import { readTiff } from './exif.ts';
import { xmpRating, type Shot } from './shot.ts';
import { lenient, part, text, type Source } from './source.ts';

interface Box {
  kind: string;
  at: number;
  end: number;
}

const MAX_BOXES = 2000;
const EPOCH_1904 = 2_082_844_800;

const CANON = '85c0b687820f11e08111f4ce462b6a48';
const CANON_PREVIEW = 'eaf42b5e1c984b88b9fbb7dc406e4d16';
const XMP = 'be7acfcb97a942e89c71999491e3afac';

async function boxes(src: Source, from: number, end: number): Promise<Box[]> {
  const found: Box[] = [];
  for (let at = from; at + 8 <= end && found.length < MAX_BOXES;) {
    const box = await lenient(boxAt(src, at, end));
    if (!box) break;
    found.push(box);
    at = box.end;
  }
  return found;
}

async function boxAt(src: Source, start: number, end: number): Promise<Box | undefined> {
  const head = await src.read(start, 8);
  const short = head.getUint32(0);
  const size = short === 1 ? await wide(src, start + 8) : short || end - start;
  let at = start + (short === 1 ? 16 : 8);
  if (start + size < at) return undefined;
  let kind = text(part(head, 4, 4));
  if (kind === 'uuid') {
    const id = await src.read(at, 16);
    kind = bytesToHex(new Uint8Array(id.buffer, id.byteOffset, 16));
    at += 16;
  }
  return { kind, at, end: Math.min(start + size, end) };
}

async function wide(src: Source, at: number): Promise<number> {
  return Number((await src.read(at, 8)).getBigUint64(0));
}

export async function readBoxes(src: Source, shot: Shot): Promise<void> {
  for (const { kind, at, end } of await boxes(src, 0, src.size)) {
    if (kind === 'moov') await readMovie(src, await boxes(src, at, end), shot);
    if (kind === 'meta') await readItems(src, await boxes(src, at + 4, end), shot);
    if (kind === XMP) shot.rating = xmpRating(text(await src.read(at, end - at))) || shot.rating;
    if (kind === CANON_PREVIEW) {
      const [preview] = await boxes(src, at + 8, end);
      if (preview) pushImage(preview, shot);
    }
  }
}

function pushImage({ at, end }: Box, shot: Shot): void {
  shot.previews.push({ offset: at + 16, length: end - at - 16 });
}

async function readMovie(src: Source, parts: Box[], shot: Shot): Promise<void> {
  const canon = parts.find(({ kind }) => kind === CANON);
  if (canon) {
    for (const box of await boxes(src, canon.at, canon.end)) {
      if (box.kind === 'CMT1' || box.kind === 'CMT2') await lenient(readTiff(src, box.at, shot));
      if (box.kind === 'THMB') pushImage(box, shot);
    }
    return;
  }
  const header = parts.find(({ kind }) => kind === 'mvhd');
  if (!header) return;
  const { at } = header;
  const long = (await src.read(at, 1)).getUint8(0) === 1;
  const view = await src.read(at, long ? 32 : 20);
  const created = long ? await wide(src, at + 4) : view.getUint32(4);
  const length = long ? await wide(src, at + 24) : view.getUint32(16);
  if (created > EPOCH_1904) shot.taken = new Date((created - EPOCH_1904) * 1000).toISOString();
  const scale = view.getUint32(long ? 20 : 12);
  if (scale && length) shot.seconds = length / scale;
}

async function readItems(src: Source, parts: Box[], shot: Shot): Promise<void> {
  const names = parts.find(({ kind }) => kind === 'iinf');
  const places = parts.find(({ kind }) => kind === 'iloc');
  if (!names || !places) return;
  const kinds = await itemKinds(src, names);
  for (const { id, offset, length } of await itemPlaces(src, places)) {
    const kind = kinds.get(id);
    if (kind === 'Exif') {
      const skip = (await src.read(offset, 4)).getUint32(0);
      await lenient(readTiff(src, offset + 4 + skip, shot));
    }
    if (kind === 'mime') {
      shot.rating = xmpRating(text(await src.read(offset, length))) || shot.rating;
    }
    if (kind === 'jpeg') shot.previews.push({ offset, length });
  }
}

async function itemKinds(src: Source, { at, end }: Box): Promise<Map<number, string>> {
  const long = (await src.read(at, 1)).getUint8(0) > 0;
  const kinds = new Map<number, string>();
  for (const item of await boxes(src, at + (long ? 8 : 6), end)) {
    const view = await src.read(item.at, 12);
    if (view.getUint8(0) === 2) kinds.set(view.getUint16(4), text(part(view, 8, 4)));
  }
  return kinds;
}

interface Place {
  id: number;
  offset: number;
  length: number;
}

async function itemPlaces(src: Source, { at, end }: Box): Promise<Place[]> {
  const view = await src.read(at, end - at);
  const version = view.getUint8(0);
  const sizes = view.getUint16(4);
  const [offsetSize, lengthSize, baseSize] = [sizes >> 12, (sizes >> 8) & 15, (sizes >> 4) & 15];
  const indexSize = version ? sizes & 15 : 0;
  const idSize = version < 2 ? 2 : 4;
  let pos = 6;
  const take = (size: number): number => {
    let value = 0;
    for (const stop = pos + size; pos < stop; pos++) value = value * 256 + view.getUint8(pos);
    return value;
  };
  return Array.from({ length: Math.min(take(idSize), MAX_BOXES) }, () => {
    const id = take(idSize);
    const inFile = !version || (take(2) & 15) === 0;
    take(2);
    const base = take(baseSize);
    const extents = take(2);
    take(indexSize);
    const offset = base + take(offsetSize);
    const length = take(lengthSize);
    pos += (extents - 1) * (indexSize + offsetSize + lengthSize);
    return { id: inFile ? id : -1, offset, length };
  });
}
