import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as searchApi from '#lib/api/search.ts';
import { runSearch } from '#lib/browse/sources.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import type { SearchPage } from '#lib/types/search.ts';

vi.mock('#lib/api/search.ts', async (importOriginal) => {
  const actual = await importOriginal<typeof import('#lib/api/search.ts')>();
  return { ...actual, searchMetadata: vi.fn(), searchSmart: vi.fn() };
});

const metadata = vi.mocked(searchApi.searchMetadata);
const smart = vi.mocked(searchApi.searchSmart);

function found(nextCursor: string | null): SearchPage {
  return { items: [], nextCursor };
}

describe('runSearch smart fallback', () => {
  beforeEach(() => {
    metadata.mockReset();
    smart.mockReset();
    vi.spyOn(toasts, 'push').mockImplementation(() => undefined);
  });

  it('tags the cursor of a first page that fell back to file names', async () => {
    smart.mockRejectedValue(new Error('down'));
    metadata.mockResolvedValue(found('abc'));

    const page = await runSearch('red car', 'context', {}, undefined);

    expect(page.nextCursor).toBe('filename:abc');
    expect(metadata.mock.calls[0]?.[0]).toMatchObject({ filter: { filename: 'red car' } });
    expect(toasts.push).toHaveBeenCalledOnce();
  });

  it('keeps paging file names from a tagged cursor without asking smart search', async () => {
    metadata.mockResolvedValue(found(null));

    const page = await runSearch('red car', 'context', {}, 'filename:abc');

    expect(page.nextCursor).toBeNull();
    expect(smart).not.toHaveBeenCalled();
    expect(metadata.mock.calls[0]?.[0]).toMatchObject({
      cursor: 'abc',
      filter: { filename: 'red car' }
    });
  });

  it('still fails a later smart page instead of switching search', async () => {
    smart.mockRejectedValue(new Error('down'));

    await expect(runSearch('red car', 'context', {}, 'smart-cursor')).rejects.toThrow('down');
    expect(metadata).not.toHaveBeenCalled();
  });

  it('names the Immich language of the browser', async () => {
    smart.mockResolvedValue(found(null));
    vi.spyOn(navigator, 'language', 'get').mockReturnValue('nb');

    await runSearch('hund', 'context', {}, undefined);

    expect(smart.mock.calls[0]?.[0]).toMatchObject({ text: 'hund', language: 'nb-NO' });
  });
});
