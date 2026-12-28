import type { ImportRecord } from '#lib/api/imports.ts';
import type { Card } from '#lib/import/card.ts';
import { importModule } from '#lib/import/module.svelte.ts';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const api = vi.hoisted(() => ({
  createImport: vi.fn(),
  discardImport: vi.fn(),
  finishImport: vi.fn(),
  getImport: vi.fn(),
  importServer: vi.fn(),
  knownPhotos: vi.fn(),
  listImports: vi.fn(),
  resumeImport: vi.fn(),
  sendChunk: vi.fn()
}));
const store = vi.hoisted(() => ({
  jobs: [] as { id: string; status: string; completed: number; failed: number }[],
  items: {},
  load: vi.fn()
}));
vi.mock('#lib/api/imports.ts', () => api);
vi.mock('#lib/stores/jobs.svelte.ts', () => ({ jobs: store }));
vi.mock('#lib/import/pictures.ts', () => ({ pictures: { clear: vi.fn() } }));
vi.mock('#lib/import/options.svelte.ts', () => ({
  importOptions: { form: {}, deselect: vi.fn() }
}));
vi.mock('#lib/import/readers.ts', () => ({
  readers: {
    shot: () => Promise.reject(new Error('unread')),
    sha1: (blob: Blob) => blob.arrayBuffer().then(() => 'sha1')
  }
}));

const TAKEN = 1_798_000_000_000;

function cardOf(...names: string[]): Card {
  return {
    name: 'CARD',
    files: names.map((path) => ({ path, file: new File(['x'], path, { lastModified: TAKEN }) }))
  };
}

function recordOf(card: Card, states: string[] = []): ImportRecord {
  return {
    id: 'import',
    name: card.name,
    job_id: 'job',
    finished_at: null,
    size: card.files.length,
    files: card.files.map(({ path }, position) => ({
      position,
      shot: position + 1,
      path,
      size: 1,
      modified_at: new Date(TAKEN).toISOString(),
      received: 0,
      state: states[position] ?? 'receiving'
    }))
  } as unknown as ImportRecord;
}

async function started(card: Card): Promise<void> {
  api.createImport.mockResolvedValue(recordOf(card));
  await importModule.open(card);
  await vi.waitFor(() => expect(importModule.scan?.busy).toBe(false));
  await importModule.start();
}

beforeEach(() => {
  importModule.runs.forEach((run) => run.stop());
  importModule.leave();
  for (const call of Object.values(api)) call.mockReset();
  store.jobs = [{ id: 'job', status: 'running', completed: 0, failed: 0 }];
  api.importServer.mockResolvedValue({ extensions: ['jpg'], room: null, cloudflare: false });
  api.knownPhotos.mockImplementation((files: unknown[]) => Promise.resolve(files.map(() => null)));
  api.listImports.mockResolvedValue([]);
  api.sendChunk.mockResolvedValue(1);
  api.finishImport.mockImplementation(() => Promise.resolve(recordOf(cardOf('A.JPG'), ['staged'])));
});

describe('importModule', () => {
  it('imports nothing before the whole card is read', async () => {
    let answer: (known: null[]) => void = () => undefined;
    api.knownPhotos.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    await importModule.open(cardOf('A.JPG', 'B.JPG'));
    await importModule.start();
    expect(api.createImport).not.toHaveBeenCalled();
    answer([null, null]);
  });

  it('never gives up on files that could not be copied', async () => {
    const card = cardOf('A.JPG', 'B.JPG');
    const broken = new Blob(['x']);
    broken.arrayBuffer = () => Promise.reject(new DOMException('gone', 'NotReadableError'));
    const second = card.files[1];
    if (second) second.file.slice = () => broken;
    await started(card);
    const { run } = importModule;
    await vi.waitFor(() => expect(run?.state).toBe('copied'));
    expect(run?.failed).toHaveLength(1);
    importModule.leave();
    expect(api.finishImport).not.toHaveBeenCalled();
  });

  it('shows an import again while Immich still takes its files', async () => {
    await started(cardOf('A.JPG'));
    const { run } = importModule;
    await vi.waitFor(() => expect(run?.state).toBe('copied'));
    importModule.hide();
    expect(importModule.run).toBeNull();
    importModule.show();
    expect(importModule.run).toBe(run);
  });

  it('continues with a new job and counts what stays on the card', async () => {
    const card = cardOf('A.JPG', 'B.JPG', 'NOTE.WAV');
    const half = recordOf(cardOf('A.JPG', 'B.JPG'), ['sent']);
    api.resumeImport.mockResolvedValue(half);
    await importModule.continue({ id: 'import' } as never, Promise.resolve(card));
    expect(api.resumeImport).toHaveBeenCalledWith('import');
    expect(importModule.run?.left.map(({ path }) => path)).toEqual(['NOTE.WAV']);
    await vi.waitFor(() => expect(importModule.run?.state).toBe('copied'));
    expect(api.sendChunk).toHaveBeenCalledOnce();
  });

  it('keeps a card that was opened while the last one was starting', async () => {
    await importModule.open(cardOf('A.JPG'));
    await vi.waitFor(() => expect(importModule.scan?.busy).toBe(false));
    let create: (record: ImportRecord) => void = () => undefined;
    api.createImport.mockReturnValue(new Promise((resolve) => (create = resolve)));
    const starting = importModule.start();
    await importModule.open({ ...cardOf('C.JPG'), name: 'SECOND' });
    create(recordOf(cardOf('A.JPG')));
    await starting;
    expect(importModule.scan?.name).toBe('SECOND');
  });
});
