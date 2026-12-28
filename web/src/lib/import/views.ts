import type { CardScan, CardView } from '#lib/import/scan.svelte.ts';
import { TILE_ICONS } from '#lib/import/tileIcons.ts';
import { mdiImageOutline } from '@mdi/js';

export interface CardViewChoice {
  value: CardView;
  label: string;
  icon: string;
  count: number;
}

export function cardViews({ fresh, held, passing }: CardScan): CardViewChoice[] {
  return [
    { value: 'new', label: 'New', icon: TILE_ICONS.new, count: fresh.length },
    { value: 'known', label: 'In Immich', icon: TILE_ICONS.known, count: held.length },
    { value: 'all', label: 'All', icon: mdiImageOutline, count: passing.length }
  ];
}
