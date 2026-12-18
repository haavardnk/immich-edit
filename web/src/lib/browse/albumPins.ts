import type { AlbumSummary } from '#lib/types/album.ts';

export type AlbumGroup = 'pinned' | 'albums';

export type AlbumEntry =
  | { kind: 'heading'; key: AlbumGroup; label: string }
  | { kind: 'album'; key: string; album: AlbumSummary };

const HEADINGS: Readonly<Record<AlbumGroup, string>> = { pinned: 'Pinned', albums: 'Albums' };

export function pinnedFirst(albums: readonly AlbumSummary[]): AlbumSummary[] {
  return [
    ...albums.filter((album) => album.isPinned),
    ...albums.filter((album) => !album.isPinned)
  ];
}

function heading(key: AlbumGroup): AlbumEntry {
  return { kind: 'heading', key, label: HEADINGS[key] };
}

function entry(album: AlbumSummary): AlbumEntry {
  return { kind: 'album', key: album.id, album };
}

export function albumEntries(albums: readonly AlbumSummary[], grouped: boolean): AlbumEntry[] {
  const pinned = albums.filter((album) => album.isPinned);
  if (!grouped || pinned.length === 0) return albums.map(entry);
  const rest = albums.filter((album) => !album.isPinned);
  return [
    heading('pinned'),
    ...pinned.map(entry),
    ...(rest.length > 0 ? [heading('albums'), ...rest.map(entry)] : [])
  ];
}
