import { MediaQuery } from 'svelte/reactivity';
import { showsGainMaps } from '#lib/device/gainMapBrowser.ts';
import { readStored, writeStored } from '#lib/utils/storage.ts';

type BrandedNavigator = Navigator & { userAgentData?: { brands?: { brand: string }[] } };

export type GridHdr = 'limited' | 'full' | 'off';

export const GRID_HDR_CHOICES: readonly GridHdr[] = ['limited', 'full', 'off'];

export const GRID_HDR_LABELS: Readonly<Record<GridHdr, string>> = {
  limited: 'Limited',
  full: 'Full',
  off: 'Off'
};

const STORAGE_KEY = 'immich-edit:hdr-grid';

function browserShowsGainMaps(): boolean {
  if (typeof navigator === 'undefined') return false;
  const brands = (navigator as BrandedNavigator).userAgentData?.brands ?? [];
  return showsGainMaps(
    brands.map(({ brand }) => brand),
    navigator.userAgent,
    navigator.maxTouchPoints
  );
}

function limitsRange(): boolean {
  return typeof CSS !== 'undefined' && CSS.supports('dynamic-range-limit', 'constrained');
}

function storedGrid(): GridHdr {
  const stored = readStored<{ grid: GridHdr }>(STORAGE_KEY)?.grid;
  return stored && GRID_HDR_CHOICES.includes(stored) ? stored : 'limited';
}

class HdrDisplay {
  readonly #screen = new MediaQuery('dynamic-range: high', false);
  readonly browser = browserShowsGainMaps();
  readonly limits = limitsRange();
  gridChoice = $state<GridHdr>(storedGrid());

  get screen(): boolean {
    return this.#screen.current;
  }

  get shows(): boolean {
    return this.screen && this.browser;
  }

  get grid(): boolean {
    if (!this.shows || this.gridChoice === 'off') return false;
    return this.gridChoice === 'full' || this.limits;
  }

  get tileRange(): string {
    return this.gridChoice === 'limited' ? 'hdr-limited' : '';
  }

  setGridChoice(choice: GridHdr): void {
    this.gridChoice = choice;
    writeStored(STORAGE_KEY, { grid: choice });
  }
}

export const hdrDisplay = new HdrDisplay();
