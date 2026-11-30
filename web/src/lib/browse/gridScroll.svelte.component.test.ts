import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const afterCallbacks: Array<() => void> = [];

vi.mock('$app/navigation', () => ({
  afterNavigate: (callback: () => void) => {
    afterCallbacks.push(callback);
  }
}));

import { createDayGridLayout } from '#lib/browse/dayLayout.ts';
import { GridScroll, type GridScrollLayout } from '#lib/browse/gridScroll.svelte.ts';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import type { AssetSummary } from '#lib/types/album.ts';

const PAD = 8;
const GAP = 4;

type BoxState = {
  width: number;
  clientHeight: number;
  rootHeight: number;
  scrollHeight: number;
  clampScroll: boolean;
  scrollTop: number;
};

function makeItems(count: number): AssetSummary[] {
  return Array.from({ length: count }, (_, index) => asset(`a-${index}`));
}

function setupScroller(state: BoxState): { parent: HTMLElement; root: HTMLElement } {
  const parent = document.createElement('div');
  parent.style.overflowY = 'auto';
  const root = document.createElement('div');
  parent.append(root);
  document.body.append(parent);

  Object.defineProperties(parent, {
    clientHeight: { get: () => state.clientHeight, configurable: true },
    scrollHeight: { get: () => state.scrollHeight, configurable: true },
    scrollTop: {
      get: () => state.scrollTop,
      set: (value: number) => {
        const max = state.clampScroll ? Math.max(0, state.scrollHeight - state.clientHeight) : 0;
        state.scrollTop = Math.max(0, Math.min(value, max));
      },
      configurable: true
    }
  });
  Object.defineProperty(root, 'clientWidth', { get: () => state.width, configurable: true });
  parent.getBoundingClientRect = () =>
    ({
      top: 0,
      bottom: state.clientHeight,
      left: 0,
      right: state.width,
      width: state.width,
      height: state.clientHeight
    }) as DOMRect;
  root.getBoundingClientRect = () =>
    ({
      top: -state.scrollTop,
      bottom: state.rootHeight - state.scrollTop,
      left: 0,
      right: state.width,
      width: state.width,
      height: state.rootHeight
    }) as DOMRect;

  return { parent, root };
}

function layoutFor(items: readonly AssetSummary[], width: number): GridScrollLayout {
  const geometry = createDayGridLayout(items, null, {
    width: Math.max(0, width - PAD * 2),
    rowHeight: 120,
    rowTolerance: 0.25,
    gap: GAP,
    headerHeight: 36
  });
  return { ...geometry, totalHeight: PAD * 2 + geometry.height };
}

let cleanup: (() => void) | null = null;
let detach: (() => void) | null = null;

beforeEach(() => {
  afterCallbacks.length = 0;
  window.history.replaceState(null, '', '/photos');
  browseView.lastGridPath = '/photos';
  browseView.setActive(null);
  browseView.setGridAnchor('/photos', null);
});

afterEach(() => {
  detach?.();
  detach = null;
  cleanup?.();
  cleanup = null;
  document.body.innerHTML = '';
  browseView.setGridAnchor('/photos', null);
  browseView.setActive(null);
  browseView.lastGridPath = null;
});

describe('GridScroll', () => {
  it('keeps the pending anchor when mounted at zero width and restores once laid out', () => {
    const items = makeItems(60);
    const full = layoutFor(items, 390);
    const targetIndex = 24;
    const expectedTop = full.boxes[targetIndex]!.top + PAD;
    browseView.setGridAnchor('/photos', {
      id: items[targetIndex]!.id,
      index: targetIndex,
      ratio: 0,
      offset: 0
    });

    const state: BoxState = {
      width: 0,
      clientHeight: 700,
      rootHeight: PAD * 2,
      scrollHeight: PAD * 2,
      clampScroll: true,
      scrollTop: 0
    };
    const { root } = setupScroller(state);

    let scroll!: GridScroll;
    cleanup = $effect.root(() => {
      scroll = new GridScroll({
        items: () => items,
        layout: () => layoutFor(items, scroll.width),
        pad: PAD,
        gap: GAP,
        loadMore: () => undefined,
        loadPrevious: () => undefined,
        loadingMore: () => false,
        loadingPrevious: () => false
      });
    });

    detach = scroll.attach(root);
    expect(state.scrollTop).toBe(0);

    state.width = 390;
    state.rootHeight = full.totalHeight;
    state.scrollHeight = full.totalHeight;
    scroll.onResize();

    expect(state.scrollTop).toBeCloseTo(expectedTop, 1);
  });

  it('re-restores in afterNavigate if scrollTop was reset to zero after an early restore', () => {
    const items = makeItems(60);
    const full = layoutFor(items, 390);
    const targetIndex = 20;
    const expectedTop = full.boxes[targetIndex]!.top + PAD;
    browseView.setGridAnchor('/photos', {
      id: items[targetIndex]!.id,
      index: targetIndex,
      ratio: 0,
      offset: 0
    });

    const state: BoxState = {
      width: 390,
      clientHeight: 700,
      rootHeight: full.totalHeight,
      scrollHeight: full.totalHeight,
      clampScroll: true,
      scrollTop: 0
    };
    const { root } = setupScroller(state);

    let scroll!: GridScroll;
    cleanup = $effect.root(() => {
      scroll = new GridScroll({
        items: () => items,
        layout: () => layoutFor(items, scroll.width),
        pad: PAD,
        gap: GAP,
        loadMore: () => undefined,
        loadPrevious: () => undefined,
        loadingMore: () => false,
        loadingPrevious: () => false
      });
    });

    detach = scroll.attach(root);
    expect(state.scrollTop).toBeCloseTo(expectedTop, 1);

    state.scrollTop = 0;
    afterCallbacks.forEach((callback) => callback());
    expect(state.scrollTop).toBeCloseTo(expectedTop, 1);
  });

  it('keeps the saved anchor when a scroll event fires while layout has no boxes', () => {
    const items = makeItems(60);
    const full = layoutFor(items, 390);
    const state: BoxState = {
      width: 390,
      clientHeight: 700,
      rootHeight: full.totalHeight,
      scrollHeight: full.totalHeight,
      clampScroll: true,
      scrollTop: 0
    };
    const { parent, root } = setupScroller(state);

    let scroll!: GridScroll;
    cleanup = $effect.root(() => {
      scroll = new GridScroll({
        items: () => items,
        layout: () => layoutFor(items, scroll.width),
        pad: PAD,
        gap: GAP,
        loadMore: () => undefined,
        loadPrevious: () => undefined,
        loadingMore: () => false,
        loadingPrevious: () => false
      });
    });

    detach = scroll.attach(root);
    state.scrollTop = 600;
    parent.dispatchEvent(new Event('scroll'));
    const saved = browseView.getGridAnchor('/photos');
    expect(saved).not.toBeNull();

    state.width = 0;
    parent.dispatchEvent(new Event('scroll'));
    expect(browseView.getGridAnchor('/photos')).toEqual(saved);
  });

  it('keeps the pending anchor when scrollTop cannot land yet and retries on resize', () => {
    const items = makeItems(60);
    const full = layoutFor(items, 390);
    const targetIndex = 24;
    const expectedTop = full.boxes[targetIndex]!.top + PAD;
    browseView.setGridAnchor('/photos', {
      id: items[targetIndex]!.id,
      index: targetIndex,
      ratio: 0,
      offset: 0
    });

    const state: BoxState = {
      width: 390,
      clientHeight: 700,
      rootHeight: full.totalHeight,
      scrollHeight: full.totalHeight,
      clampScroll: false,
      scrollTop: 0
    };
    const { root } = setupScroller(state);

    let scroll!: GridScroll;
    cleanup = $effect.root(() => {
      scroll = new GridScroll({
        items: () => items,
        layout: () => layoutFor(items, scroll.width),
        pad: PAD,
        gap: GAP,
        loadMore: () => undefined,
        loadPrevious: () => undefined,
        loadingMore: () => false,
        loadingPrevious: () => false
      });
    });

    detach = scroll.attach(root);
    expect(state.scrollTop).toBe(0);

    state.clampScroll = true;
    scroll.onResize();
    expect(state.scrollTop).toBeCloseTo(expectedTop, 1);
  });
});
