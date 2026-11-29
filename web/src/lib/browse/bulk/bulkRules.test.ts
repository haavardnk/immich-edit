import { describe, expect, it } from 'vitest';
import { fileStem, multiDetail, scopeLine } from './bulkRules';

describe('scopeLine', () => {
  it.each([
    ['part of the view is loaded', 200, 1204, true, 'of 1204'],
    ['everything is loaded', 1204, 1204, false, 'of 1204'],
    ['the total is unknown while pages remain', 200, undefined, true, null],
    ['the total is unknown and every page is loaded', 30, undefined, false, 'of 30']
  ])('reads %s', (_name, loaded, total, partial, expected) => {
    expect(scopeLine(loaded, total, partial)).toBe(expected);
  });
});

describe('multiDetail', () => {
  it.each([
    ['compare', 2, 4, null],
    ['compare', 14, 4, 'first 2'],
    ['compare', 14, 9, 'first 2'],
    ['survey', 3, 4, null],
    ['survey', 14, 4, 'first 4'],
    ['survey', 9, 9, null],
    ['survey', 14, 9, 'first 9']
  ] as const)('labels %s with %i picked over %i panes', (mode, count, panes, expected) => {
    expect(multiDetail(mode, count, panes)).toBe(expected);
  });
});

describe('fileStem', () => {
  it.each([
    ['IMG_4120.ARW', 'IMG_4120'],
    ['archive.tar.gz', 'archive.tar'],
    ['.hidden', '.hidden'],
    ['README', 'README']
  ])('strips the extension of %s', (name, expected) => {
    expect(fileStem(name)).toBe(expected);
  });
});
