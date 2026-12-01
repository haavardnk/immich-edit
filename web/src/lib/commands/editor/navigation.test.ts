import type { CommandTrigger } from '#lib/commands/types.ts';
import { browsing, type BrowsePager } from '#lib/stores/browsing.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import { goto } from '$app/navigation';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { NAVIGATION_COMMANDS } from './navigation';

const route = vi.hoisted(() => ({
  page: { url: new URL('http://localhost/assets/a?from=%2Fphotos'), params: { id: 'a' } }
}));

vi.mock('$app/state', () => route);
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));

function asset(id: string): AssetSummary {
  return { id, type: id.startsWith('v') ? 'VIDEO' : 'IMAGE' } as AssetSummary;
}

function load(ids: string[], pages: string[][]): void {
  const pending = [...pages];
  const pager: BrowsePager = {
    get hasMore() {
      return pending.length > 0;
    },
    hasPrevious: false,
    loadingMore: false,
    loadMore: () => {
      const page = pending.shift();
      if (!page) return Promise.resolve(false);
      browsing.assets = [...browsing.assets, ...page.map(asset)];
      return Promise.resolve(true);
    },
    loadPrevious: () => Promise.resolve(false),
    loadEdge: () => Promise.resolve(false),
    jumpTo: () => Promise.resolve(false)
  };
  browsing.set(ids.map(asset), pager);
}

const navigate = NAVIGATION_COMMANDS.find((command) => command.id === 'editor.navigate')!;

function step(key: 'ArrowLeft' | 'ArrowRight'): void {
  navigate.run({ key, code: key, shiftKey: false, repeat: false } as CommandTrigger);
}

const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve));

beforeEach(() => {
  route.page.params.id = 'a';
});

afterEach(() => {
  browsing.clear();
  vi.mocked(goto).mockClear();
});

describe('editor stepping', () => {
  it('skips videos to the next photo', () => {
    load(['a', 'v1', 'b'], []);
    step('ArrowRight');
    expect(goto).toHaveBeenCalledWith('/assets/b?from=%2Fphotos', { replace: true });
  });

  it('keeps loading pages of videos until a photo arrives', async () => {
    load(['a', 'v1'], [['v2'], ['v3'], ['c']]);
    step('ArrowRight');
    await settle();
    expect(goto).toHaveBeenCalledWith('/assets/c?from=%2Fphotos', { replace: true });
  });

  it('stays put when only videos remain', async () => {
    load(['v0', 'a', 'v1'], [['v2']]);
    step('ArrowRight');
    step('ArrowLeft');
    await settle();
    expect(goto).not.toHaveBeenCalled();
  });
});
