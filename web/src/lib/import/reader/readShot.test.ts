import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { readShot } from './readShot.ts';
import type { Source } from './source.ts';

const FIXTURES = fileURLToPath(
  new URL('../../../../../crates/raw-pipeline/tests/fixtures/', import.meta.url)
);
const MAX_READ = 256 * 1024;

const CAMERA_FILES: [name: string, taken: string, previewSizes: number[]][] = [
  ['Apple_iPhone_8_4-3.dng', '2018-11-07T14:43:14', []],
  ['Canon_EOS_5D_3-2.cr2', '2013-06-08T11:14:40', [2673, 1696014]],
  ['Canon_EOS_R6_3-2.cr3', '2021-05-12T12:21:21', [16008, 389456]],
  ['DJI_FC7303_16-9.dng', '2021-09-17T17:06:00', [9648, 289203]],
  ['Fujifilm_FinePix_S5000_4-3.raf', '2007-09-12T03:59:21', [8390, 489938]],
  ['Fujifilm_X-T2_14bit_14bit_compressed_3-2.raf', '2017-01-14T17:43:41', [8872, 869978]],
  ['LG_Nexus_5X_4-3.dng', '2017-02-14T17:06:37', []],
  ['Leica_M8_8bit_8bit_uncompressed_3-2.dng', '2018-07-08T10:30:28', []],
  ['Nikon_D2H_12bit_12bit_compressed_Lossy_type_1_3-2.nef', '2005-09-24T13:23:28', [108601]],
  ['Olympus_E-M1MarkII_16bit_4-3.orf', '2017-11-30T20:21:16', [962726]],
  ['Panasonic_DMC-LX7_1-1.rw2', '2023-11-18T09:49:12', [937984]],
  ['Pentax_K10D_12bit_12bit_compressed_3-2.pef', '2014-08-13T13:01:27', [6717, 1348879]],
  ['Ricoh_GR_12bit_4-3.dng', '2017-01-27T12:50:00', [71191]],
  ['Sony_ILCE-7S_14bit_14bit_compressed_3-2.arw', '2017-07-13T16:58:28', [8908, 734118]],
  ['cat.hif', '2020-09-14T11:09:34', [8192]],
  ['pug.heic', '2023-02-21T14:33:08', []],
  ['seine_sdr_gainmap_srgb.jpg', '2023-08-05T17:16:53', [14587, 142972]],
  ['xiaomi.heic', '2023-04-27T19:44:18', [13244]]
];

function fixture(name: string): Buffer {
  return readFileSync(FIXTURES + name);
}

function sourceOf(bytes: Buffer): Source {
  return {
    size: bytes.length,
    read: async (offset, length) =>
      new DataView(Uint8Array.from(bytes.subarray(offset, offset + length)).buffer)
  };
}

function counted(file: Source): { file: Source; bytesRead: () => number } {
  let total = 0;
  const read: Source['read'] = (offset, length) => {
    total += length;
    return file.read(offset, length);
  };
  return { file: { size: file.size, read }, bytesRead: () => total };
}

function withRating(name: string, tag: number, rating: number): Buffer {
  const bytes = fixture(name);
  const entry = bytes.indexOf(Buffer.from([tag & 255, tag >> 8, 4, 0, 1, 0, 0, 0]));
  bytes.writeUInt32LE(rating, entry + 8);
  return bytes;
}

function u16(value: number): Buffer {
  return Buffer.from([value >> 8, value & 255]);
}

function u32(value: number): Buffer {
  return Buffer.concat([u16(value >>> 16), u16(value & 0xffff)]);
}

function box(kind: string, ...parts: Buffer[]): Buffer {
  const body = Buffer.concat(parts);
  return Buffer.concat([u32(8 + body.length), Buffer.from(kind), body]);
}

function longVideo(brand: string, version: 0 | 1): Source {
  const created = Date.UTC(2026, 4, 1, 10, 20, 30) / 1000 + 2_082_844_800;
  const header = Buffer.alloc(100);
  header.writeUInt8(version);
  if (version === 0) [created, 0, 600, 1500].forEach((n, i) => header.writeUInt32BE(n, 4 + i * 4));
  else {
    header.writeBigUInt64BE(BigInt(created), 4);
    header.writeUInt32BE(600, 20);
    header.writeBigUInt64BE(1500n, 24);
  }
  const start = box('ftyp', Buffer.from(brand));
  const media = Buffer.from([0, 0, 0, 1, ...Buffer.from('mdat'), 0, 0, 0, 2, 0, 0, 0, 0]);
  const movie = box('moov', box('mvhd', header));
  const movieAt = start.length + 2 * 2 ** 32;
  const chunks: [number, Buffer][] = [
    [0, Buffer.concat([start, media])],
    [movieAt, movie]
  ];
  return {
    size: movieAt + movie.length,
    read: async (offset, length) => {
      const range = Buffer.alloc(length);
      for (const [at, chunk] of chunks) {
        const from = Math.max(offset - at, 0);
        if (from < chunk.length && at < offset + length)
          chunk.copy(range, at + from - offset, from);
      }
      return new DataView(Uint8Array.from(range).buffer);
    }
  };
}

function noise(seed: number, length: number): Buffer {
  let state = seed;
  return Buffer.from(
    Array.from({ length }, () => {
      state = (Math.imul(state, 1103515245) + 12345) >>> 0;
      return state >>> 24;
    })
  );
}

describe('readShot', () => {
  it.each(CAMERA_FILES)('finds the date and previews of %s', async (name, taken, sizes) => {
    const bytes = fixture(name);
    const { file, bytesRead } = counted(sourceOf(bytes));
    const shot = await readShot(file);
    expect(shot).toMatchObject({ taken, orientation: 1, rating: 0, seconds: null });
    expect(shot.previews.map(({ length }) => length)).toEqual(sizes);
    for (const { offset, width, height } of shot.previews) {
      expect(bytes.readUInt16BE(offset)).toBe(0xffd8);
      expect(Math.min(width, height)).toBeGreaterThan(100);
    }
    expect(bytesRead()).toBeLessThanOrEqual(MAX_READ);
  });

  it('reads the orientation', async () => {
    const shot = await readShot(sourceOf(fixture('imageio_gainmap_rot.jpg')));
    expect(shot.orientation).toBe(6);
    expect(shot.previews.at(-1)?.turned).toBe(true);
  });

  it('knows a camera preview has no rotation of its own', async () => {
    const [name] = CAMERA_FILES[0]!;
    const shot = await readShot(sourceOf(fixture(name)));
    expect(shot.previews.map(({ turned }) => turned)).not.toContain(true);
  });

  it('reads a rating from XMP', async () => {
    const shot = await readShot(sourceOf(fixture('paris_lightroom.jpg')));
    expect(shot.rating).toBe(4);
  });

  it.each([
    ['Sony_ILCE-7S_14bit_14bit_compressed_3-2.arw', 0x2002],
    ['Fujifilm_X-T2_14bit_14bit_compressed_3-2.raf', 0x1431]
  ])('reads the rating %s was given in the camera', async (name, tag) => {
    const shot = await readShot(sourceOf(withRating(name, tag, 3)));
    expect(shot.rating).toBe(3);
  });

  it.each([
    ['isom', 0],
    ['isom', 1],
    ['qt  ', 0]
  ] as const)(
    'reads the date and length of a long %s video, header v%i',
    async (brand, version) => {
      const { file, bytesRead } = counted(longVideo(brand, version));
      const shot = await readShot(file);
      expect(shot).toMatchObject({ taken: '2026-05-01T10:20:30.000Z', seconds: 2.5 });
      expect(bytesRead()).toBeLessThanOrEqual(MAX_READ);
    }
  );

  it.each(CAMERA_FILES)('survives a truncated %s', async (name) => {
    const bytes = fixture(name);
    for (const length of [0, 1, 9, 100, 1000, 10_000, 50_000]) {
      const { previews } = await readShot(sourceOf(bytes.subarray(0, length)));
      for (const span of previews) expect(span.offset + span.length).toBeLessThanOrEqual(length);
    }
  });

  it.each([
    ['nothing known', ''],
    ['a JPEG', '\xff\xd8\xff\xe1'],
    ['a TIFF', 'II*\0\x08\0\0\0'],
    ['a Fujifilm RAW', 'FUJIFILMCCD-RAW '],
    ['a movie', '\0\0\0\x10ftypisom\0\0\0\0']
  ])('gives up quietly on noise that starts like %s', async (_, start) => {
    for (let seed = 1; seed <= 50; seed++) {
      const { file, bytesRead } = counted(
        sourceOf(Buffer.concat([Buffer.from(start, 'latin1'), noise(seed, 100_000)]))
      );
      const shot = await readShot(file);
      expect(shot.previews).toEqual([]);
      expect(bytesRead()).toBeLessThanOrEqual(4 * 1024 * 1024);
    }
  });

  it('gives up quickly on many previews that share one long run of segments', async () => {
    const run = Buffer.concat([
      Buffer.from([0xff, 0xd8]),
      Buffer.alloc(3_000_000, Buffer.from([0xff, 0xe2, 0, 2]))
    ]);
    const items = Array.from({ length: 1000 }, (_, id) => id);
    const info = items.map((id) =>
      box('infe', u32(0x02000000), u16(id), u16(0), Buffer.from('jpeg'))
    );
    const place = (at: number): Buffer[] =>
      items.map((id) => Buffer.concat([u16(id), u16(0), u16(1), u32(at), u32(run.length)]));
    const meta = (at: number): Buffer =>
      box(
        'meta',
        u32(0),
        box('iinf', u32(0), u16(items.length), ...info),
        box('iloc', u32(0), u16(0x4400), u16(items.length), ...place(at))
      );
    const start = Buffer.concat([box('ftyp', Buffer.from('heic'), u32(0)), meta(0)]).length;
    const file = Buffer.concat([box('ftyp', Buffer.from('heic'), u32(0)), meta(start), run]);
    expect((await readShot(sourceOf(file))).previews).toEqual([]);
  });

  it('keeps what it read before a broken last box', async () => {
    const video = longVideo('isom', 0);
    const stub = Buffer.concat([u32(12), Buffer.from('uuid'), u32(0)]);
    const read: Source['read'] = async (offset, length) =>
      offset < video.size
        ? video.read(offset, Math.min(length, video.size - offset))
        : sourceOf(stub).read(offset - video.size, length);
    const shot = await readShot({ size: video.size + stub.length, read });
    expect(shot.seconds).toBe(2.5);
  });

  it('skips fill bytes between JPEG segments', async () => {
    const bytes = fixture('paris_lightroom.jpg');
    const filled = Buffer.concat([
      bytes.subarray(0, 2),
      Buffer.from([0xff, 0xff]),
      bytes.subarray(2)
    ]);
    expect((await readShot(sourceOf(filled))).rating).toBe(4);
  });

  it('ignores a rating no camera gives', async () => {
    const name = 'Sony_ILCE-7S_14bit_14bit_compressed_3-2.arw';
    const shot = await readShot(sourceOf(withRating(name, 0x2002, 4_000_000_000)));
    expect(shot.rating).toBe(0);
  });

  it('reports a card that stops answering', async () => {
    const unplugged = { size: 1000, read: () => Promise.reject(new Error('card removed')) };
    await expect(readShot(unplugged)).rejects.toThrow('card removed');
  });
});
