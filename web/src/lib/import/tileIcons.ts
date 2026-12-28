import type { Known } from '#lib/import/shots.ts';
import { mdiCloudCheckOutline, mdiCreationOutline, mdiTrashCanOutline } from '@mdi/js';

export const TILE_ICONS: Record<Known, string> = {
  new: mdiCreationOutline,
  known: mdiCloudCheckOutline,
  trashed: mdiTrashCanOutline
};
