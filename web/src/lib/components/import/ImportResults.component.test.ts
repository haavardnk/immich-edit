import type { ImportFile, ImportRecord } from '#lib/api/imports.ts';
import type { Readers } from '#lib/import/readers.ts';
import { ImportRun } from '#lib/import/run.svelte.ts';
import { groupShots, readItem } from '#lib/import/shots.ts';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ImportResults from './ImportResults.svelte';

const api = vi.hoisted(() => ({ getImport: vi.fn() }));
vi.mock('#lib/api/imports.ts', async (load) => ({ ...(await load<object>()), ...api }));

const readers: Readers = {
  shot: () => Promise.reject(new Error('unused')),
  sha1: () => Promise.reject(new Error('unused'))
};

let target: HTMLDivElement;
let component: Record<string, unknown> | null = null;

const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 20));

function runOf(stored: Partial<ImportFile>[]): ImportRun {
  const files = stored.map((_, index) => {
    const path = `IMG_${index}.JPG`;
    return { path, file: new File(['x'], path) };
  });
  const items = groupShots(files, new Set(['jpg'])).shots.map((shot) => readItem(shot, null));
  const record: ImportRecord = {
    id: 'import',
    name: 'CARD',
    options: {},
    created_at: '2026-12-22T10:00:00Z',
    finished_at: '2026-12-22T10:05:00Z',
    job_id: null,
    paused: false,
    total: files.length,
    staged: 0,
    sent: files.length,
    size: files.length,
    received: files.length,
    files: files.map(({ path }, position) => ({
      position,
      shot: position + 1,
      path,
      size: 1,
      modified_at: null,
      captured_at: null,
      received: 1,
      state: 'sent',
      asset_id: `asset-${position}`,
      added: true,
      ...stored[position]
    }))
  } as unknown as ImportRecord;
  api.getImport.mockImplementation(() => Promise.resolve({ ...record }));
  return new ImportRun(record, items, readers, {
    left: [{ path: 'SOUND.WAV', file: new File(['x'], 'SOUND.WAV') }]
  });
}

function countOf(label: string): string | null | undefined {
  const term = [...target.querySelectorAll('dt')].find((node) => node.textContent === label);
  return term?.nextElementSibling?.textContent;
}

beforeEach(() => {
  api.getImport.mockReset();
  target = document.createElement('div');
  document.body.appendChild(target);
});

afterEach(() => {
  if (component) void unmount(component);
  component = null;
  target.remove();
});

describe('ImportResults', () => {
  it('counts new photos apart from the ones Immich had', () => {
    component = mount(ImportResults, { target, props: { run: runOf([{}, { added: false }, {}]) } });
    flushSync();
    expect(countOf('Imported')).toBe('2');
    expect(countOf('Already in Immich')).toBe('1');
    expect(countOf('Failed')).toBeUndefined();
    expect(target.textContent).toContain('Your files are copied.');
    expect(target.textContent).toContain('1 file Immich does not accept was not copied.');
  });

  it('says when files wait on the server without a job', () => {
    component = mount(ImportResults, {
      target,
      props: { run: runOf([{}, { state: 'staged' }, { state: 'staged' }]) }
    });
    flushSync();
    expect(countOf('Imported')).toBe('1');
    expect(target.textContent).toContain('2 items not in Immich yet.');
    expect(target.textContent).toContain('Try again');
  });

  it('reads the import once when nothing more happens to it', async () => {
    component = mount(ImportResults, { target, props: { run: runOf([{}]) } });
    flushSync();
    await settle();
    flushSync();
    await settle();
    expect(api.getImport).toHaveBeenCalledOnce();
  });
});
