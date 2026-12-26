import type { Shot } from './shot.ts';
import { text } from './source.ts';
import { Tiff } from './tiff.ts';

export async function readMakerNote(
  { src, base, little }: Tiff,
  start: number,
  make: string,
  shot: Shot
): Promise<void> {
  const name = text(await src.read(start, 10));
  if (name.startsWith('OLYMPUS') || name.startsWith('OM SYSTEM')) {
    const note = new Tiff(src, start, little);
    const main = await note.ifd(name.startsWith('OM') ? 16 : 12);
    const settings = await note.ifd(await main.number(0x2020));
    shot.previews.push(...(await settings.spans(0x101, 0x102)));
  } else if (name.startsWith('Nikon')) {
    const { tiff, first } = await Tiff.open(src, start + 10);
    const preview = await tiff.ifd(await (await tiff.ifd(first)).number(0x11));
    shot.previews.push(...(await preview.spans(0x201, 0x202)));
  } else if (name.startsWith('FUJIFILM')) {
    const main = await new Tiff(src, start, true).ifd(12);
    shot.rating = (await main.number(0x1431)) || shot.rating;
  } else if (make === 'SONY') {
    const at = start - base + (name.startsWith('SONY') ? 12 : 0);
    const main = await new Tiff(src, base, little).ifd(at);
    shot.rating = (await main.number(0x2002)) || shot.rating;
  }
}
