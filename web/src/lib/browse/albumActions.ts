import type { MenuActionInfo, MenuGroups } from '#lib/browse/menuActions.ts';
import type { AlbumRole } from '#lib/types/album.ts';
import {
  mdiDeleteOutline,
  mdiImageMultipleOutline,
  mdiLogout,
  mdiPencilOutline,
  mdiPinOffOutline,
  mdiPinOutline,
  mdiText
} from '@mdi/js';

export type AlbumAction = 'open' | 'pin' | 'unpin' | 'rename' | 'describe' | 'delete' | 'leave';

export type AlbumMenuPlace = 'list' | 'page';

export const ALBUM_ACTIONS: Readonly<Record<AlbumAction, MenuActionInfo>> = {
  open: { label: 'Open album', icon: mdiImageMultipleOutline, danger: false },
  pin: { label: 'Pin to top', icon: mdiPinOutline, danger: false },
  unpin: { label: 'Unpin', icon: mdiPinOffOutline, danger: false },
  rename: { label: 'Rename', icon: mdiPencilOutline, danger: false },
  describe: { label: 'Edit description', icon: mdiText, danger: false },
  delete: { label: 'Delete album', icon: mdiDeleteOutline, danger: true },
  leave: { label: 'Leave album', icon: mdiLogout, danger: true }
};

const BY_ROLE: Readonly<Record<AlbumRole, MenuGroups<AlbumAction>>> = {
  owner: [['rename', 'describe'], ['delete']],
  editor: [['rename', 'describe'], ['leave']],
  viewer: [['leave']]
};

const SHARED_NOTE = 'For everyone in this album';

export type AlbumPin = 'pin' | 'unpin' | null;

export function albumPin(role: AlbumRole, pinnable: boolean, pinned: boolean): AlbumPin {
  if (!pinnable || role === 'viewer') return null;
  return pinned ? 'unpin' : 'pin';
}

export function albumMenu(
  role: AlbumRole,
  place: AlbumMenuPlace,
  pin: AlbumPin = null
): MenuGroups<AlbumAction> {
  const [first = [], ...rest] = BY_ROLE[role];
  const groups = pin ? [[pin, ...first], ...rest] : BY_ROLE[role];
  return place === 'list' ? [['open'], ...groups] : groups;
}

export function albumActionInfo(shared: boolean): Readonly<Record<AlbumAction, MenuActionInfo>> {
  if (!shared) return ALBUM_ACTIONS;
  return {
    ...ALBUM_ACTIONS,
    pin: { ...ALBUM_ACTIONS.pin, note: SHARED_NOTE },
    unpin: { ...ALBUM_ACTIONS.unpin, note: SHARED_NOTE }
  };
}
