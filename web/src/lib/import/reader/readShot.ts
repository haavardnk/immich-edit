import { readBoxes } from './boxes.ts';
import { readTiff } from './exif.ts';
import { measured, readJpeg } from './jpeg.ts';
import { emptyShot, type Preview, type ReadShot, type Shot } from './shot.ts';
import { lenient, part, text, windowed, type Source } from './source.ts';

export async function readShot(file: Source): Promise<ReadShot> {
  const src = windowed(file);
  const shot = emptyShot();
  await lenient(readFile(src, shot));
  if (shot.rating > 5) shot.rating = 0;
  const { spans, ...facts } = shot;
  const previews = new Map<number, Preview>();
  for (const span of spans) {
    const preview = await lenient(measured(src, span));
    if (preview) previews.set(span.offset, preview);
  }
  return { ...facts, previews: [...previews.values()].sort((a, b) => a.length - b.length) };
}

async function readFile(src: Source, shot: Shot): Promise<void> {
  const head = await src.read(0, 16);
  const magic = head.getUint16(0);
  if (magic === 0xffd8) {
    shot.spans.push({ offset: 0, length: src.size });
    return readJpeg(src, 0, shot);
  }
  if (magic === 0x4949 || magic === 0x4d4d) return readTiff(src, 0, shot);
  if (text(part(head, 4, 4)) === 'ftyp') return readBoxes(src, shot);
  if (text(head) !== 'FUJIFILMCCD-RAW ') return;
  const jpeg = await src.read(84, 8);
  const offset = jpeg.getUint32(0);
  shot.spans.push({ offset, length: jpeg.getUint32(4) });
  await readJpeg(src, offset, shot);
}
