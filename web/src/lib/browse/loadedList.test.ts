import { readFilterParams } from '#lib/browse/filterParams.ts';
import { fieldKey } from '#lib/browse/sortAssets.ts';
import { LoadedList } from '#lib/browse/loadedList.svelte.ts';
import { browseControls } from '#lib/stores/browseControls.svelte.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { asset } from '#lib/testing/assets.ts';
import { beforeEach, describe, expect, it } from 'vitest';

function listed(...ids: string[]): LoadedList {
  const list = new LoadedList(() => fieldKey('taken'));
  list.set(ids.map((id) => ({ ...asset(id), originalFileName: id })));
  list.arrange();
  return list;
}

const idsOf = (list: LoadedList): string[] => list.shown.map(({ id }) => id).sort();

beforeEach(() =>
  browseControls.enter('collection', readFilterParams(new URL('http://localhost/folders')))
);

describe('LoadedList', () => {
  it('loses what the shared list loses, also after sorting again', () => {
    const list = listed('a', 'b', 'c');
    browsing.removeMany(new Set(['b']));
    expect(idsOf(list)).toEqual(['a', 'c']);
    list.arrange();
    expect(idsOf(list)).toEqual(['a', 'c']);
  });

  it('gets back what is restored', () => {
    const list = listed('a', 'b', 'c');
    browsing.reinsert(browsing.removeMany(new Set(['b'])));
    list.arrange();
    expect(idsOf(list)).toEqual(['a', 'b', 'c']);
  });

  it('gets back what is restored after sorting again', () => {
    const list = listed('a', 'b', 'c');
    const removal = browsing.removeMany(new Set(['b']));
    list.arrange();
    browsing.reinsert(removal);
    expect(idsOf(list)).toEqual(['a', 'b', 'c']);
    expect(browsing.assets).toBe(list.shown);
  });

  it('keeps a new copy beside its photo after sorting again', () => {
    const list = listed('a', 'b');
    browsing.insertCopy('a~1', 'a', null);
    list.arrange();
    const ids = list.shown.map(({ id }) => id);
    expect(ids).toHaveLength(3);
    expect(ids.indexOf('a~1')).toBe(ids.indexOf('a') + 1);
  });

  it('gives nothing back to a list that was replaced', () => {
    const list = listed('a', 'b');
    const removal = browsing.removeMany(new Set(['b']));
    list.set([{ ...asset('c'), originalFileName: 'c' }]);
    list.arrange();
    browsing.reinsert(removal);
    expect(idsOf(list)).toEqual(['c']);
  });

  it('starts over with a new list', () => {
    const list = listed('a', 'b');
    browsing.removeMany(new Set(['b']));
    list.set([asset('b')]);
    list.arrange();
    expect(idsOf(list)).toEqual(['b']);
  });
});
