import { readTiff } from './exif.ts';
import { xmpRating, type Shot, type Span } from './shot.ts';
import { lenient, part, text, type Source } from './source.ts';

interface Segment {
  marker: number;
  at: number;
  length: number;
}

const APP1 = 0xffe1;
const LOSSLESS = 0xffc3;
const SCAN = 0xffda;
const NOT_FRAMES = new Set([0xffc4, 0xffc8, 0xffcc]);
const XMP_HEADER = 'http://ns.adobe.com/xap/1.0/\0';

async function* segments(src: Source, base: number): AsyncGenerator<Segment> {
  for (let at = base + 2, marker = 0; marker !== SCAN;) {
    const head = await src.read(at, 4);
    marker = head.getUint16(0);
    if (marker < 0xff00) return;
    if (marker === 0xffff) {
      at += 1;
      continue;
    }
    const length = head.getUint16(2);
    yield { marker, at: at + 4, length: length - 2 };
    at += 2 + length;
  }
}

export async function readJpeg(src: Source, base: number, shot: Shot): Promise<void> {
  for await (const { marker, at, length } of segments(src, base)) {
    if (marker !== APP1) continue;
    const body = await src.read(at, length);
    const name = text(body);
    if (name === 'Exif') await lenient(readTiff(src, at + 6, shot));
    else if (`${name}\0` === XMP_HEADER) {
      const xmp = part(body, XMP_HEADER.length, length - XMP_HEADER.length);
      shot.rating = xmpRating(text(xmp)) || shot.rating;
    }
  }
}

export async function isPreview(src: Source, { offset, length }: Span): Promise<boolean> {
  if (offset + length > src.size) return false;
  if ((await src.read(offset, 2)).getUint16(0) !== 0xffd8) return false;
  for await (const { marker } of segments(src, offset)) {
    const frame = marker >= 0xffc0 && marker <= 0xffcf && !NOT_FRAMES.has(marker);
    if (frame) return marker !== LOSSLESS;
  }
  return false;
}
