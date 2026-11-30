import { describe, expect, it } from 'vitest';
import { pageDirection, pageMotion } from './pageDirection.ts';

const TABS = new Set(['/photos', '/albums', '/search', '/library']);
const SIDEBAR = new Set([
  ...TABS,
  '/favorites',
  '/people',
  '/tags',
  '/folders',
  '/edited',
  '/settings'
]);

function url(path: string): URL {
  return new URL(path, 'https://app.test');
}

function direction(from: string, to: string, roots: ReadonlySet<string> = TABS): string {
  return pageDirection(url(from), url(to), roots);
}

describe('pageDirection', () => {
  it.each([
    ['/photos', '/albums'],
    ['/search', '/library'],
    ['/albums/a', '/search'],
    ['/photos', '/favorites'],
    ['/albums', '/folders?path=a/b']
  ])('moves to the next tab from %s to %s', (from, to) => {
    expect(direction(from, to)).toBe('next-tab');
    expect(direction(to, from)).toBe('previous-tab');
  });

  it('keeps sibling pages within one tab side by side', () => {
    expect(direction('/people/a', '/tags/b')).toBe('sibling');
  });

  it.each([
    ['/library', '/people'],
    ['/people', '/people/a'],
    ['/library', '/people/a'],
    ['/albums', '/albums/a'],
    ['/photos', '/settings'],
    ['/library', '/folders?path=a/b']
  ])('pushes from %s into %s', (from, to) => {
    expect(direction(from, to)).toBe('forward');
    expect(direction(to, from)).toBe('back');
  });

  it('treats sidebar destinations as roots outside the compact layout', () => {
    expect(direction('/photos', '/people', SIDEBAR)).toBe('next-tab');
    expect(direction('/people', '/favorites', SIDEBAR)).toBe('sibling');
    expect(direction('/people', '/people/a', SIDEBAR)).toBe('forward');
    expect(direction('/settings/diagnostics', '/settings', SIDEBAR)).toBe('back');
  });

  it.each([
    ['/photos', '/photos?favorite=true'],
    ['/folders?path=a', '/folders?path=a/b'],
    ['/photos', '/assets/a'],
    ['/assets/a', '/albums/b']
  ])('keeps %s to %s still', (from, to) => {
    expect(direction(from, to)).toBe('none');
  });
});

describe('pageMotion', () => {
  it.each([
    ['none', true, null],
    ['sibling', true, 'fade'],
    ['sibling', false, 'fade'],
    ['next-tab', true, 'slide-next'],
    ['previous-tab', true, 'slide-previous'],
    ['next-tab', false, 'fade'],
    ['previous-tab', false, 'fade'],
    ['forward', true, 'push'],
    ['back', true, 'pop'],
    ['forward', false, 'rise'],
    ['back', false, 'sink']
  ] as const)('maps %s on compact=%s to %s', (from, compact, motion) => {
    expect(pageMotion(from, compact)).toBe(motion);
  });
});
