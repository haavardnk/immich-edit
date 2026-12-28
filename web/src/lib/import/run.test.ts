import { ApiError } from '#lib/api/client.ts';
import type { ImportFile, ImportRecord } from '#lib/api/imports.ts';
import type { CardFile } from '#lib/import/card.ts';
import type { Readers } from '#lib/import/readers.ts';
import { ImportRun } from '#lib/import/run.svelte.ts';
import { groupShots, readItem } from '#lib/import/shots.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const api = vi.hoisted(() => ({
  sendChunk: vi.fn(),
  finishImport: vi.fn(),
  getImport: vi.fn()
}));
vi.mock('#lib/api/imports.ts', () => api);
vi.mock('#lib/stores/jobs.svelte.ts', () => ({ jobs: { jobs: [], items: {} } }));

const readers: Readers = {
  shot: () => Promise.reject(new Error('unused')),
  sha1: async (blob) => String((await blob.arrayBuffer()).byteLength)
};

const TAKEN = 1_798_000_000_000;

const received = new Map<number, number>();

function cardFile(path: string, size: number): CardFile {
  return { path, file: new File([new Uint8Array(size)], path, { lastModified: TAKEN }) };
}

function unreadable(path: string, size: number): CardFile {
  const { file } = cardFile(path, size);
  file.slice = () => {
    const blob = new Blob(['x']);
    blob.arrayBuffer = () => Promise.reject(new DOMException('gone', 'NotReadableError'));
    return blob;
  };
  return { path, file };
}

function runOf(files: CardFile[], stored: Partial<ImportFile>[] = []): ImportRun {
  const byPath = new Map(files.map(({ path, file }) => [path, file]));
  const items = groupShots(files, new Set(['jpg'])).shots.map((shot) => readItem(shot, null));
  const record = {
    id: 'import',
    name: 'CARD',
    job_id: null,
    finished_at: null,
    size: files.reduce((sum, { file }) => sum + file.size, 0),
    files: files.map(({ path, file }, position) => ({
      position,
      shot: position + 1,
      path,
      size: file.size,
      modified_at: new Date(file.lastModified).toISOString(),
      received: 0,
      state: 'receiving',
      ...stored[position]
    }))
  } as unknown as ImportRecord;
  api.finishImport.mockResolvedValue({ ...record, finished_at: 'now' });
  return new ImportRun(record, items, readers, { files: byPath });
}

function accept(_: string, position: number, chunk: { offset: number; blob: Blob }): number {
  const at = received.get(position) ?? 0;
  if (chunk.offset !== at)
    throw new ApiError(409, 'chunk_offset', 'offset', undefined, { received: at });
  received.set(position, at + chunk.blob.size);
  return at + chunk.blob.size;
}

beforeEach(() => {
  received.clear();
  api.sendChunk
    .mockReset()
    .mockImplementation(async (...args) => accept(...(args as Parameters<typeof accept>)));
  api.finishImport.mockReset();
  vi.useFakeTimers({ shouldAdvanceTime: true, advanceTimeDelta: 200 });
});

describe('ImportRun', () => {
  it('copies every file and finishes', async () => {
    const run = runOf([cardFile('A.JPG', 9_000_000), cardFile('B.JPG', 5)]);
    await run.copy();
    expect(run.state).toBe('copied');
    expect(run.copiedShots).toBe(2);
    expect([...received.values()].sort()).toEqual([5, 9_000_000]);
    expect(run.record.finished_at).toBe('now');
  });

  it('continues at the offset the server holds', async () => {
    received.set(0, 4);
    const run = runOf([cardFile('A.JPG', 10)]);
    await run.copy();
    expect(received.get(0)).toBe(10);
    expect(run.failed).toEqual([]);
  });

  it('skips files the server already has', async () => {
    const run = runOf(
      [cardFile('A.JPG', 10), cardFile('B.JPG', 10)],
      [{ state: 'sent', received: 10 }]
    );
    expect(run.copiedShots).toBe(1);
    await run.copy();
    expect([...received.keys()]).toEqual([1]);
  });

  it('waits out a lost connection and a full server', async () => {
    api.sendChunk
      .mockRejectedValueOnce(new TypeError('network'))
      .mockRejectedValueOnce(new ApiError(507, 'staging_full', 'full'));
    const run = runOf([cardFile('A.JPG', 10)]);
    await run.copy();
    expect(run.state).toBe('copied');
    expect(run.hold).toBeNull();
    expect(received.get(0)).toBe(10);
  });

  it('tries again at once when it is woken', async () => {
    vi.useFakeTimers();
    try {
      api.sendChunk.mockClear();
      api.sendChunk.mockRejectedValueOnce(new TypeError('network'));
      const run = runOf([cardFile('A.JPG', 10)]);
      const began = Date.now();
      const done = run.copy();
      await vi.waitFor(() => expect(run.hold).toBe('offline'), { interval: 1 });
      expect(api.sendChunk).toHaveBeenCalledTimes(1);
      run.wake();
      await done;
      expect(api.sendChunk).toHaveBeenCalledTimes(2);
      expect(Date.now() - began).toBeLessThan(500);
      expect(run.state).toBe('copied');
    } finally {
      vi.useRealTimers();
    }
  });

  it('lets the screen sleep while it cannot copy', async () => {
    api.sendChunk.mockRejectedValue(new ApiError(401, 'unauthorized', 'sign in'));
    const run = runOf([cardFile('A.JPG', 10)]);
    expect(run.moving).toBe(false);
    const done = run.copy();
    expect(run.moving).toBe(true);
    await vi.waitFor(() => expect(run.hold).toBe('signedOut'));
    expect(run.moving).toBe(false);
    run.stop();
    await done;
  });

  it('asks for a new sign-in when a proxy redirects', async () => {
    api.sendChunk.mockRejectedValue(new ApiError(0, 'unknown', 'redirect'));
    const run = runOf([cardFile('A.JPG', 10)]);
    const copying = run.copy();
    await vi.waitFor(() => expect(run.hold).toBe('signedOut'));
    run.stop();
    await copying;
    expect(run.state).toBe('stopped');
  });

  it('sends smaller pieces when a proxy refuses the size', async () => {
    api.sendChunk.mockImplementation(async (...args) => {
      const [id, position, chunk] = args as Parameters<typeof accept>;
      if (chunk.blob.size > 1_100_000) throw new ApiError(413, 'unknown', 'too large');
      return accept(id, position, chunk);
    });
    const run = runOf([cardFile('A.JPG', 5_000_000)]);
    await run.copy();
    expect(received.get(0)).toBe(5_000_000);
    expect(run.failed).toEqual([]);
  });

  it('sends smaller pieces after the server ran out of time', async () => {
    const sizes: number[] = [];
    api.sendChunk.mockImplementation(async (...args) => {
      const [id, position, chunk] = args as Parameters<typeof accept>;
      sizes.push(chunk.blob.size);
      if (chunk.blob.size > 2_100_000) throw new ApiError(408, 'timeout', 'too slow');
      return accept(id, position, chunk);
    });
    const run = runOf([cardFile('A.JPG', 5_000_000)]);
    await run.copy();
    expect(run.failed).toEqual([]);
    expect(received.get(0)).toBe(5_000_000);
    expect(sizes[1]).toBeLessThan(sizes[0] ?? 0);
  });

  it('waits when it is asked to slow down', async () => {
    api.sendChunk.mockRejectedValueOnce(new ApiError(429, 'unknown', 'slow down'));
    const run = runOf([cardFile('A.JPG', 10)]);
    await run.copy();
    expect(run.failed).toEqual([]);
    expect(run.state).toBe('copied');
  });

  it('forgets files that are no longer the same when the card is chosen again', async () => {
    const run = runOf([cardFile('A.JPG', 10), cardFile('B.JPG', 10)], [{ received: 4 }]);
    received.set(0, 4);
    const changed = new File([new Uint8Array(10)], 'A.JPG', { lastModified: TAKEN + 2000 });
    const card = { name: 'CARD', files: [{ path: 'A.JPG', file: changed }, cardFile('B.JPG', 10)] };
    expect(run.relink(card)).toBe(1);
    await run.copy();
    expect(run.failed.map(({ path }) => path)).toEqual(['A.JPG']);
    expect(received.get(0)).toBe(4);
  });

  it('says so when the file is fine but its check cannot run', async () => {
    const run = runOf([cardFile('A.JPG', 10), cardFile('B.JPG', 10)]);
    const { sha1 } = readers;
    readers.sha1 = () => Promise.reject(new Error('worker'));
    await run.copy();
    readers.sha1 = sha1;
    expect(run.failed[0]?.error).toContain('Reload the page');
  });

  it('fails one unreadable file and copies the rest, then tries it again', async () => {
    const run = runOf([unreadable('A.JPG', 10), cardFile('B.JPG', 10)]);
    await run.copy();
    expect(run.failed.map(({ path }) => path)).toEqual(['A.JPG']);
    expect(run.copiedShots).toBe(1);
    expect(api.finishImport).not.toHaveBeenCalled();
    expect(run.relink({ name: 'CARD', files: [cardFile('A.JPG', 10)] })).toBe(1);
    run.requeue();
    await run.copy();
    expect(run.failed).toEqual([]);
    expect(api.finishImport).toHaveBeenCalledOnce();
  });

  it('waits for the card when nothing on it can be read', async () => {
    const run = runOf([unreadable('A.JPG', 10), unreadable('B.JPG', 10)]);
    const copying = run.copy();
    await vi.waitFor(() => expect(run.hold).toBe('removed'));
    expect(run.failed).toEqual([]);
    run.relink({ name: 'CARD', files: [cardFile('X/A.JPG', 10), cardFile('X/B.JPG', 10)] });
    await copying;
    expect(run.state).toBe('copied');
    expect(run.copiedShots).toBe(2);
  });

  it('never continues a file with another one of the same name and size', () => {
    const run = runOf([cardFile('A.JPG', 10)], [{ received: 4 }]);
    const file = new File([new Uint8Array(10)], 'A.JPG', { lastModified: TAKEN + 2000 });
    expect(run.relink({ name: 'OTHER', files: [{ path: 'A.JPG', file }] })).toBe(0);
  });

  it('pauses, stops and starts again', async () => {
    const run = runOf([cardFile('A.JPG', 10)]);
    run.pause();
    const copying = run.copy();
    await vi.advanceTimersByTimeAsync(1000);
    expect(api.sendChunk).not.toHaveBeenCalled();
    run.stop();
    await copying;
    expect(run.state).toBe('stopped');
    run.requeue();
    await run.copy();
    expect(run.state).toBe('copied');
  });
});
