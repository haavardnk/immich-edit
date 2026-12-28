import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ExternalLibrary } from '#lib/api/libraries.ts';
import type { ImportItem } from '#lib/import/shots.ts';

const api = vi.hoisted(() => ({
  checkLibraries: vi.fn(),
  confirmLibrary: vi.fn(),
  importLayout: vi.fn()
}));
vi.mock('#lib/api/libraries.ts', () => api);
vi.mock('#lib/api/imports.ts', () => ({ importLayout: api.importLayout }));

const { dateFolderText, importDestination, layoutGroups } =
  await import('#lib/import/destination.svelte.ts');
const { ApiError } = await import('#lib/api/client.ts');
const { importOptions } = await import('#lib/import/options.svelte.ts');

const item = (folder: string, taken: string, ...names: string[]): ImportItem =>
  ({ folder, taken, files: names.map((path) => ({ path })) }) as ImportItem;
const library = (id: string, mine: boolean, ...paths: ExternalLibrary['paths']) => ({
  id,
  name: id,
  owner: 'Hanne',
  mine,
  paths
});
const READY = { path: '/mnt/a', status: 'ready', free: 10 } as const;

describe('import destination', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.clearAllMocks();
    importOptions.deselect();
    importDestination.list = null;
    importDestination.plan(null, []);
    api.importLayout.mockResolvedValue({ folders: [], excluded_by: null });
  });

  it('counts photos per day and folder', () => {
    const groups = layoutGroups([
      item('B', '2026-12-22T10:00:00', 'B/1.CR3', 'B/1.JPG'),
      item('A', '2026-12-22T09:00:00', 'A/1.MP4'),
      item('B', '2026-12-22T08:00:00', 'B/2.CR3')
    ]);
    expect(groups).toEqual([
      { folder: 'A', date: '2026-12-22', count: 1, extensions: ['mp4'] },
      { folder: 'B', date: '2026-12-22', count: 2, extensions: ['cr3', 'jpg'] }
    ]);
    expect(dateFolderText('{yyyy}/{yyyy}-{mm}-{dd}', '2026-12-22')).toBe('2026/2026-12-22');
  });

  it('offers only ready folders of the own libraries and picks the first', async () => {
    api.checkLibraries.mockResolvedValue({
      listed: true,
      libraries: [
        library('theirs', false, READY),
        library('mine', true, { path: '/mnt/x', status: 'not_mounted' }, READY)
      ]
    });
    importDestination.use(true);
    await vi.runAllTimersAsync();
    expect(importDestination.choices).toEqual([
      { id: 'mine:/mnt/a', library: 'mine', root: '/mnt/a', name: 'mine · /mnt/a', free: 10 }
    ]);
    expect(importOptions.form.destination).toMatchObject({ library: 'mine', root: '/mnt/a' });
    expect(importDestination.choice?.id).toBe('mine:/mnt/a');

    api.checkLibraries.mockResolvedValue({ listed: true, libraries: [] });
    await importDestination.check();
    expect(importDestination.choice).toBeNull();
    expect(importOptions.toLibrary).toBe(true);
    importDestination.use(false);
    expect(importOptions.toLibrary).toBe(false);
  });

  it('asks once for the last plan and drops late answers', async () => {
    const destination = {
      library: 'mine',
      root: '/mnt/a',
      folder: '',
      organize: 'date' as const,
      date_folders: '{yyyy}'
    };
    const items = [item('A', '2026-12-22T09:00:00')];
    let late: (layout: unknown) => void = () => undefined;
    api.importLayout.mockReturnValueOnce(new Promise((resolve) => (late = resolve)));
    importDestination.plan({ ...destination, folder: 'N' }, items);
    importDestination.plan(destination, items);
    await vi.advanceTimersByTimeAsync(300);
    expect(api.importLayout).toHaveBeenCalledTimes(1);

    api.importLayout.mockRejectedValueOnce(new Error('can not be a folder'));
    importDestination.plan({ ...destination, folder: '.x' }, items);
    await vi.advanceTimersByTimeAsync(300);
    late({ folders: [], excluded_by: null });
    await vi.runAllTimersAsync();
    expect(importDestination.error).toBe('can not be a folder');
    expect(importDestination.layout).toBeNull();
  });

  it('offers to ask again when the server did not answer', async () => {
    const destination = {
      library: 'mine',
      root: '/mnt/a',
      folder: '',
      organize: 'flat' as const,
      date_folders: '{yyyy}'
    };
    const items = [item('A', '2026-12-22T09:00:00')];
    api.importLayout.mockRejectedValueOnce(new Error('offline'));
    importDestination.plan(destination, items);
    await vi.runAllTimersAsync();
    expect(importDestination).toMatchObject({ error: 'offline', unanswered: true });
    importDestination.retry();
    await vi.runAllTimersAsync();
    expect(importDestination).toMatchObject({ error: null, unanswered: false });

    api.importLayout.mockRejectedValueOnce(new ApiError(400, 'bad_request', 'wrong folder'));
    importDestination.plan({ ...destination, folder: '.x' }, items);
    await vi.runAllTimersAsync();
    expect(importDestination).toMatchObject({ error: 'wrong folder', unanswered: false });
  });
});
