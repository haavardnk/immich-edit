import { readMakerNote } from './makerNote.ts';
import { exifTime, xmpRating, type Shot } from './shot.ts';
import { lenient, type Source } from './source.ts';
import { Tiff, type Ifd } from './tiff.ts';

const MAX_IFDS = 24;
const PREVIEW_TAGS = [
  [0x201, 0x202],
  [0x111, 0x117]
] as const;

export async function readTiff(src: Source, base: number, shot: Shot): Promise<void> {
  const { tiff, first } = await Tiff.open(src, base);
  const root = await tiff.ifd(first);
  const make = (await root.text(0x10f)).trim();
  const orientation = await root.number(0x112);
  if (orientation >= 1 && orientation <= 8) shot.orientation = orientation;
  shot.rating =
    xmpRating((await lenient(root.text(0x2bc))) ?? '') ||
    (await root.number(0x4746)) ||
    shot.rating;
  shot.previews.push(...root.block(0x2e));
  const queue = [first];
  const done = new Set([0]);
  for (let offset = queue.shift(); offset !== undefined; offset = queue.shift()) {
    if (done.has(offset) || done.size > MAX_IFDS) continue;
    done.add(offset);
    const ifd = await lenient(tiff.ifd(offset));
    if (ifd) queue.push(...((await lenient(readIfd(tiff, ifd, make, shot))) ?? []));
  }
}

async function readIfd(tiff: Tiff, ifd: Ifd, make: string, shot: Shot): Promise<number[]> {
  shot.taken = exifTime(await ifd.text(0x9003)) ?? shot.taken;
  for (const [offset, length] of PREVIEW_TAGS) {
    shot.previews.push(...(await ifd.spans(offset, length)));
  }
  for (const { offset } of ifd.block(0x927c)) {
    await lenient(readMakerNote(tiff, offset, make, shot));
  }
  return [await ifd.number(0x8769), ...(await ifd.numbers(0x14a)), ifd.next];
}
