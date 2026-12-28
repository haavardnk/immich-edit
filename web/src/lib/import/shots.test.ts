import type { CardFile } from '#lib/import/card.ts';
import {
  cameraTime,
  dayBatches,
  entriesOf,
  extensionCounts,
  groupShots,
  mediaText,
  readItem,
  shotLabel,
  leftOutText,
  withPairs,
  type ImportItem
} from '#lib/import/shots.ts';
import { describe, expect, it } from 'vitest';

const ACCEPTED = new Set(['cr3', 'jpg', 'mp4', 'heic']);
const NOON = Date.UTC(2026, 11, 22, 12);

function entry(path: string, size = 10): CardFile {
  const name = path.slice(path.lastIndexOf('/') + 1);
  return { path, file: new File([new Uint8Array(size)], name, { lastModified: NOON }) };
}

function paths(files: readonly CardFile[]): string[] {
  return files.map(({ path }) => path);
}

function itemsOf(...names: string[]): ImportItem[] {
  return groupShots(
    names.map((name) => entry(name)),
    ACCEPTED
  ).shots.map((shot) => readItem(shot, null));
}

describe('groupShots', () => {
  it('joins the files of one shot and shows the JPEG', () => {
    const { shots, left } = groupShots(
      [entry('DCIM/A.CR3'), entry('DCIM/a.JPG'), entry('DCIM/A.xmp'), entry('OTHER/A.JPG')],
      ACCEPTED
    );
    expect(shots.map((shot) => paths(shot.files))).toEqual([
      ['DCIM/A.CR3', 'DCIM/a.JPG', 'DCIM/A.xmp'],
      ['OTHER/A.JPG']
    ]);
    const [pair] = shots;
    expect(pair).toMatchObject({ name: 'A.CR3', folder: 'DCIM', pair: true, video: false });
    expect(pair?.look.path).toBe('DCIM/a.JPG');
    expect(pair && shotLabel(pair)).toBe('A.CR3 + JPG');
    expect(left).toEqual([]);
  });

  it('gives an XMP named after the whole file to that shot', () => {
    const { shots } = groupShots(
      [entry('A.JPG.CR3'), entry('A.JPG'), entry('A.JPG.xmp')],
      ACCEPTED
    );
    expect(shots.find((shot) => shot.name === 'A.JPG')?.files).toHaveLength(2);
  });

  it('leaves unknown, empty and stray files on the card', () => {
    const { shots, left } = groupShots(
      [entry('A.WAV'), entry('B.JPG', 0), entry('C.xmp'), entry('README'), entry('D.MP4')],
      ACCEPTED
    );
    expect(shots.map((shot) => [shot.name, shot.video])).toEqual([['D.MP4', true]]);
    expect(paths(left)).toEqual(['A.WAV', 'B.JPG', 'README', 'C.xmp']);
  });
});

describe('withPairs', () => {
  const files = (names: string[], pairs: Parameters<typeof withPairs>[1]): string[] =>
    itemsOf(...names).flatMap((item) => paths(withPairs(item, pairs).files));

  it('keeps the RAW or the JPEG with the sidecars that belong to it', () => {
    const pair = ['A.CR3', 'A.JPG', 'A.xmp', 'A.CR3.xmp', 'A.JPG.xmp'];
    expect(files(pair, 'raw')).toEqual(['A.CR3', 'A.xmp', 'A.CR3.xmp']);
    expect(files(pair, 'jpeg')).toEqual(['A.JPG', 'A.xmp', 'A.JPG.xmp']);
    expect(files(pair, 'separate')).toEqual(pair);
  });

  it('never leaves out a photo that has one file', () => {
    expect(files(['A.CR3', 'B.JPG', 'C.MP4'], 'raw')).toEqual(['A.CR3', 'B.JPG', 'C.MP4']);
    expect(files(['A.CR3', 'B.JPG', 'C.MP4'], 'jpeg')).toEqual(['A.CR3', 'B.JPG', 'C.MP4']);
  });

  it('counts what is left out', () => {
    const items = itemsOf('A.CR3', 'A.JPG', 'B.CR3').map((item) => withPairs(item, 'raw'));
    expect(leftOutText(items, 'raw')).toBe('1 JPEG file');
    expect(items[0]?.look.path).toBe('A.JPG');
    expect(leftOutText(itemsOf('A.CR3', 'A.JPG'), 'stack')).toBeNull();
  });
});

describe('readItem', () => {
  it('turns the layout of a rotated photo', () => {
    const [shot] = groupShots([entry('A.JPG')], ACCEPTED).shots;
    if (!shot) throw new Error('no shot');
    const item = readItem(shot, {
      taken: '2026-05-01T10:20:30',
      orientation: 6,
      rating: 3,
      seconds: null,
      camera: { model: '', focal: null, exposure: null, aperture: null, iso: null },
      previews: [{ offset: 0, length: 5, width: 300, height: 200, turned: false }]
    });
    expect(item.shape.exifInfo?.exifImageWidth).toBeCloseTo(2 / 3);
    expect(item).toMatchObject({ taken: '2026-05-01T10:20:30', rating: 3, known: 'new' });
  });

  it('falls back to the time of the file', () => {
    const local = new Date(NOON - new Date(NOON).getTimezoneOffset() * 60_000);
    expect(cameraTime(null, NOON)).toBe(local.toISOString().slice(0, 19));
    expect(cameraTime('2026-05-01T10:20:30', NOON)).toBe('2026-05-01T10:20:30');
  });

  it('asks for a restore only when the photo is in the trash', () => {
    const [item] = itemsOf('A.JPG');
    if (!item) throw new Error('no item');
    expect(entriesOf(item)[0]).toMatchObject({ path: 'A.JPG', size: 10, restore: false });
    expect(entriesOf({ ...item, known: 'trashed' })[0]?.restore).toBe(true);
  });
});

describe('dayBatches', () => {
  it('keeps each batch within 30 days', () => {
    const items = Array.from({ length: 65 }, (_, index) => {
      const [item] = itemsOf(`${index}.JPG`);
      const day = new Date(Date.UTC(2026, 0, 1 + index)).toISOString().slice(0, 19);
      return { ...(item as ImportItem), taken: day };
    });
    expect(dayBatches(items.reverse()).map((batch) => batch.length)).toEqual([30, 30, 5]);
  });
});

it('names what is chosen and what is left', () => {
  expect(mediaText(itemsOf('A.JPG', 'B.JPG', 'C.MP4'))).toBe('2 photos, 1 video');
  expect(mediaText(itemsOf('C.MP4'))).toBe('1 video');
  expect(extensionCounts([entry('A.LRV'), entry('B.WAV'), entry('C.WAV')])).toBe('2 WAV and 1 LRV');
});
