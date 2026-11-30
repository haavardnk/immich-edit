import { mdiBookshelf, mdiImageAlbum, mdiImageMultipleOutline, mdiMagnify } from '@mdi/js';

export type NavTabId = 'photos' | 'albums' | 'search' | 'library';

export type NavTab = {
  id: NavTabId;
  href: string;
  label: string;
  icon: string;
};

export const NAV_TABS: readonly NavTab[] = [
  { id: 'photos', href: '/photos', label: 'Photos', icon: mdiImageMultipleOutline },
  { id: 'albums', href: '/albums', label: 'Albums', icon: mdiImageAlbum },
  { id: 'search', href: '/search', label: 'Search', icon: mdiMagnify },
  { id: 'library', href: '/library', label: 'Library', icon: mdiBookshelf }
];

const TAB_ROOTS: readonly { tab: NavTabId; roots: readonly string[] }[] = [
  { tab: 'photos', roots: ['/photos'] },
  { tab: 'albums', roots: ['/albums'] },
  { tab: 'search', roots: ['/search'] },
  {
    tab: 'library',
    roots: ['/library', '/favorites', '/map', '/people', '/tags', '/folders', '/edited']
  }
];

function within(pathname: string, root: string): boolean {
  return pathname === root || pathname.startsWith(`${root}/`);
}

export function isTabRoot(pathname: string): boolean {
  return NAV_TABS.some((tab) => tab.href === pathname);
}

export function activeTab(pathname: string): NavTabId | null {
  return TAB_ROOTS.find(({ roots }) => roots.some((root) => within(pathname, root)))?.tab ?? null;
}

function tabIndex(pathname: string): number {
  const tab = activeTab(pathname);
  return NAV_TABS.findIndex(({ id }) => id === tab);
}

export function tabStep(from: string, to: string): number {
  const before = tabIndex(from);
  const after = tabIndex(to);
  if (before < 0 || after < 0) return 0;
  return Math.sign(after - before);
}

export function crossesTabs(from: string, to: string): boolean {
  return tabStep(from, to) !== 0;
}
