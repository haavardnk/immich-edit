import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { browseView } from '#lib/stores/browseView.svelte.ts';
import { selection } from '#lib/stores/selection.svelte.ts';
import { session } from '#lib/stores/session.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import { bulkScope } from './bulkScope.svelte';
import { bulkActions } from './bulkActions.svelte';

const meta = vi.hoisted(() => ({ setRating: vi.fn(async () => true) }));
const grid = vi.hoisted(() => ({ openMulti: vi.fn() }));
const bin = vi.hoisted(() => ({ request: vi.fn(async () => true) }));
const loupe = vi.hoisted(() => ({ closeToGrid: vi.fn() }));

vi.mock('#lib/browse/bulkMeta.ts', () => meta);
vi.mock('#lib/browse/gridActions.ts', () => grid);
vi.mock('#lib/browse/loupeActions.ts', () => loupe);
vi.mock('#lib/stores/trash.svelte.ts', () => ({ trash: bin }));

const SHARED_COPY = '6f1a2b3c-4d5e-4f60-8a71-b2c3d4e5f607_1';
const ITEMS = [
  ...['a', 'b', 'c', 'd', 'e'].map((id) => asset(id)),
  { ...asset('f'), ownerId: 'partner' },
  { ...asset(SHARED_COPY), ownerId: 'partner' }
];
let selectingAll = false;
let detach = (): void => {};
const selectAll = vi.fn(async () => true);
const cancelSelectAll = vi.fn();

beforeEach(() => {
  session.set({ id: 'me', email: 'me@x', name: 'Me', is_admin: false, auth_kind: 'password' });
  selection.clear();
  selectingAll = false;
  detach = bulkScope.attach({
    items: () => ITEMS,
    selectingAll: () => selectingAll,
    selectAll,
    cancelSelectAll,
    partial: () => false,
    loadingMore: () => false,
    total: () => ITEMS.length
  });
});

afterEach(() => {
  detach();
  vi.clearAllMocks();
});

describe('bulkActions', () => {
  it('selects all through the grid so the whole view loads first', async () => {
    await bulkActions.selectAll();
    expect(selectAll).toHaveBeenCalledTimes(1);
  });

  it('does not start select all again while it is running', async () => {
    selectingAll = true;
    await bulkActions.selectAll();
    expect(selectAll).not.toHaveBeenCalled();
  });

  it('writes to the picked photos once at a time', async () => {
    selection.replace(['a', 'b']);
    let release = (): void => {};
    meta.setRating.mockImplementationOnce(
      () => new Promise<boolean>((resolve) => (release = () => resolve(true)))
    );
    const first = bulkActions.setRating(4);
    expect(bulkActions.busy).toBe(true);
    await bulkActions.setRating(2);
    release();
    await first;
    expect(meta.setRating).toHaveBeenCalledTimes(1);
    expect(meta.setRating).toHaveBeenCalledWith(['a', 'b'], 4);
    expect(bulkActions.busy).toBe(false);
  });

  it('opens compare and survey over the listed photos', () => {
    bulkActions.multi('survey');
    expect(grid.openMulti).toHaveBeenCalledWith('survey', ITEMS);
  });

  it('asks to trash only the picked photos', () => {
    selection.replace(['b', 'd']);
    bulkActions.trash();
    expect(bin.request).toHaveBeenCalledWith([ITEMS[1], ITEMS[3]]);
  });

  it('explains instead of acting on photos shared by another user', () => {
    const shared = vi.spyOn(toasts, 'push');
    selection.replace(['f']);
    expect(bulkActions.explain('metadata')).toBe(false);
    bulkActions.trash();
    expect(bin.request).not.toHaveBeenCalled();
    expect(shared).toHaveBeenCalledTimes(2);
    selection.replace(['a']);
    expect(bulkActions.explain('metadata')).toBe(true);
    shared.mockRestore();
  });

  it('offers to deselect the shared photos and keeps the rest', () => {
    const push = vi.spyOn(toasts, 'push');
    selection.replace(['a', 'f', 'unloaded']);

    expect(bulkActions.explain('metadata')).toBe(false);
    const action = push.mock.calls[0]?.[2]?.action;
    expect(action?.label).toBe('Deselect shared');
    action?.run();

    expect([...selection.selected]).toEqual(['a', 'unloaded']);
    expect(bulkActions.explain('metadata')).toBe(true);
    push.mockRestore();
  });

  it('deselects copies of shared photos too and keeps the range anchor', () => {
    selection.replace(['a', 'f', SHARED_COPY, 'b'], 'a');

    bulkActions.deselect('shared');

    expect([...selection.selected]).toEqual(['a', 'b']);
    expect(selection.anchorId).toBe('a');
  });

  it('replaces the owner toast instead of stacking it when the action is tried again', () => {
    toasts.items = [];
    selection.replace(['a', 'f']);

    bulkActions.explain('metadata');
    bulkActions.explain('metadata');

    expect(
      toasts.items.filter((toast) => toast.message === bulkScope.reason('metadata'))
    ).toHaveLength(1);
    toasts.items = [];
  });

  it('offers no deselect when every selected photo is shared', () => {
    const push = vi.spyOn(toasts, 'push');
    selection.replace(['f']);

    bulkActions.explain('metadata');

    expect(push.mock.calls[0]?.[2]?.action).toBeUndefined();
    push.mockRestore();
  });

  it('clears the selection and select mode', () => {
    selection.enterMode();
    selection.toggle('a');
    bulkActions.clear();
    expect(selection.selecting).toBe(false);
    expect(cancelSelectAll).not.toHaveBeenCalled();
  });

  it('cancels a running select all and leaves select mode', () => {
    selection.enterMode();
    selection.toggle('a');
    selectingAll = true;
    bulkActions.clear();
    expect(cancelSelectAll).toHaveBeenCalledTimes(1);
    expect([...selection.selected]).toEqual([]);
    expect(selection.mode).toBe(false);
  });

  it('closes an open loupe on Back and keeps selecting', () => {
    selection.enterMode();
    selection.toggle('a');
    browseView.openLoupe('a');
    bulkActions.back();
    expect(loupe.closeToGrid).toHaveBeenCalledTimes(1);
    expect([...selection.selected]).toEqual(['a']);
    browseView.closeLoupe();
  });

  it('leaves select mode on Back with no loupe open', () => {
    selection.enterMode();
    selection.toggle('a');
    bulkActions.back();
    expect(loupe.closeToGrid).not.toHaveBeenCalled();
    expect(selection.selecting).toBe(false);
  });
});
