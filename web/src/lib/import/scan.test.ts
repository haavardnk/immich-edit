import type { ImportServer, KnownPhoto } from '#lib/api/imports.ts';
import { importChecks } from '#lib/import/checks.ts';
import type { ReadShot } from '#lib/import/reader/shot.ts';
import { CardScan } from '#lib/import/scan.svelte.ts';
import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from 'vitest';

const api = vi.hoisted(() => ({ knownPhotos: vi.fn() }));
vi.mock('#lib/api/imports.ts', () => api);

const SERVER: ImportServer = { extensions: ['jpg', 'cr3'], room: null, cloudflare: false };

const read: Record<string, Partial<ReadShot>> = {
  'A.JPG': { taken: '2026-12-22T10:00:00', rating: 4 },
  'B.JPG': { taken: '2026-12-22T11:00:00' },
  'C.JPG': { taken: '2026-12-21T09:00:00' },
  'D.JPG': { taken: '2026-12-20T09:00:00' }
};

function answers(known: Record<string, KnownPhoto>): void {
  api.knownPhotos.mockImplementation((files: { path: string }[]) =>
    Promise.resolve(files.map(({ path }) => known[path] ?? null))
  );
}

function scanOf(paths: string[], server = SERVER, shot?: () => Promise<ReadShot>): CardScan {
  const files = paths.map((path) => ({
    path,
    file: new File([new Uint8Array(10)], path.split('/').at(-1) ?? path)
  }));
  return new CardScan({ name: 'CARD', files }, server, {
    shot: (blob) =>
      shot?.() ??
      Promise.resolve({
        orientation: 1,
        rating: 0,
        seconds: null,
        previews: [],
        ...read[(blob as File).name]
      } as ReadShot),
    sha1: () => Promise.reject(new Error('unused'))
  });
}

async function scanned(paths: string[], server = SERVER): Promise<CardScan> {
  const scan = scanOf(paths, server);
  await scan.run();
  return scan;
}

const ids = (items: readonly { name: string }[]): string[] => items.map(({ name }) => name);

beforeEach(() => {
  api.knownPhotos.mockReset();
  answers({});
});

describe('CardScan', () => {
  it('shows new photos first, newest first and checked', async () => {
    answers({
      'C.JPG': { asset_id: 'c', trashed: false },
      'D.JPG': { asset_id: 'd', trashed: true }
    });
    const scan = await scanned(['C.JPG', 'A.JPG', 'B.JPG', 'D.JPG']);
    expect(ids(scan.shown)).toEqual(['B.JPG', 'A.JPG']);
    expect(ids(scan.chosen)).toEqual(['B.JPG', 'A.JPG']);
    expect(ids(scan.held)).toEqual(['C.JPG', 'D.JPG']);
    scan.restoreTrashed();
    expect(ids(scan.chosen)).toEqual(['B.JPG', 'A.JPG', 'D.JPG']);
    scan.selectAll();
    expect(ids(scan.chosen)).toEqual(['B.JPG', 'A.JPG']);
  });

  it('counts a pair as known only when both files are', async () => {
    answers({ 'A.JPG': { asset_id: 'a', trashed: false } });
    const scan = await scanned(['A.JPG', 'A.CR3']);
    expect(ids(scan.fresh)).toEqual(['A.CR3']);
  });

  it('compares and imports only the wanted file of a pair', async () => {
    answers({ 'A.CR3': { asset_id: 'a', trashed: false } });
    const scan = await scanned(['A.JPG', 'A.CR3', 'B.JPG', 'B.CR3']);
    expect(scan.chosen).toHaveLength(2);
    scan.usePairs('raw');
    expect(ids(scan.chosen)).toEqual(['B.CR3']);
    expect(ids(scan.held)).toEqual(['A.CR3']);
    expect(scan.chosen[0]).toMatchObject({ leftOut: 1, size: 10, pair: false });
    scan.usePairs('jpeg');
    expect(ids(scan.chosen)).toEqual(['B.JPG', 'A.JPG']);
    scan.usePairs('stack');
    expect(scan.chosen.map(({ files }) => files.length)).toEqual([2, 2]);
  });

  it('keeps a photo left out when the wanted file changes', async () => {
    const scan = await scanned(['A.JPG', 'A.CR3']);
    scan.selection.clear();
    scan.usePairs('raw');
    expect(scan.chosen).toEqual([]);
  });

  it('imports only what passes the folder and rating filters', async () => {
    const scan = await scanned(['X/A.JPG', 'X/B.JPG', 'Y/C.JPG']);
    expect(scan.folders).toEqual([
      ['X', 2],
      ['Y', 1]
    ]);
    scan.toggleFolder('Y');
    expect(ids(scan.chosen)).toEqual(['B.JPG', 'A.JPG']);
    scan.minRating = 3;
    expect(ids(scan.chosen)).toEqual(['A.JPG']);
    scan.toggleFolder('Y');
    scan.minRating = 0;
    expect(scan.chosen).toHaveLength(3);
  });

  it('gives a range the state of the photo it started from', async () => {
    const scan = await scanned(['A.JPG', 'B.JPG', 'C.JPG', 'D.JPG']);
    const [first, , third] = scan.shown;
    scan.check(first?.id ?? '', false);
    scan.check(third?.id ?? '', true);
    expect(ids(scan.chosen)).toEqual(['D.JPG']);
  });

  it('shortens a range from the photo it started at', async () => {
    const scan = await scanned(['A.JPG', 'B.JPG', 'C.JPG', 'D.JPG']);
    const at = (index: number): string => scan.shown[index]?.id ?? '';
    scan.selection.clear();
    scan.check(at(0), false);
    scan.check(at(3), true);
    expect(scan.chosen).toHaveLength(4);
    scan.check(at(1), true);
    expect(scan.chosen.map(({ id }) => id)).toEqual([at(0), at(1)]);
  });

  describe('when the drive goes away', () => {
    let readable: MockInstance<Blob['arrayBuffer']>;
    const gone = (): Promise<never> => Promise.reject(new Error('gone'));

    beforeEach(() => {
      vi.useFakeTimers();
      readable = vi.spyOn(Blob.prototype, 'arrayBuffer');
      readable.mockResolvedValue(new ArrayBuffer(1));
    });

    afterEach(() => {
      vi.useRealTimers();
      readable.mockRestore();
    });

    it('notices while choosing, and when it is back', async () => {
      const scan = await scanned(['A.JPG']);
      scan.watch();
      readable.mockImplementation(gone);
      await vi.advanceTimersByTimeAsync(2000);
      expect(scan.removed).toBe(true);
      readable.mockResolvedValue(new ArrayBuffer(1));
      await vi.advanceTimersByTimeAsync(2000);
      expect(scan.removed).toBe(false);
      scan.stop();
      expect(vi.getTimerCount()).toBe(0);
    });

    it('waits with reading and then reads the same photo', async () => {
      readable.mockImplementation(gone);
      const shot = vi.fn(() => gone() as Promise<ReadShot>);
      const scan = scanOf(['A.JPG'], SERVER, shot);
      const reading = scan.run();
      await vi.advanceTimersByTimeAsync(2000);
      expect(scan.items).toHaveLength(0);
      expect(scan.busy).toBe(true);
      readable.mockResolvedValue(new ArrayBuffer(1));
      shot.mockResolvedValue({ ...read['A.JPG'], previews: [], orientation: 1 } as never);
      await vi.advanceTimersByTimeAsync(2000);
      await reading;
      expect(ids(scan.items)).toEqual(['A.JPG']);
      expect(scan.items[0]?.rating).toBe(4);
    });
  });

  it('treats photos as new when Immich cannot be asked', async () => {
    api.knownPhotos.mockRejectedValue(new Error('down'));
    const scan = await scanned(['A.JPG']);
    expect(ids(scan.chosen)).toEqual(['A.JPG']);
    expect(importChecks(scan).map(({ id }) => id)).toEqual(['unchecked']);
  });

  it('warns when the choice does not fit in the account', async () => {
    const scan = await scanned(['A.JPG', 'B.JPG'], { ...SERVER, room: 15 });
    expect(importChecks(scan)).toMatchObject([{ id: 'room', color: 'danger' }]);
    scan.check(scan.shown[0]?.id ?? '', false);
    expect(importChecks(scan)).toEqual([]);
  });
});
