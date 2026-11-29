import { compare } from './compare.svelte';
import { readStored, writeStored } from '#lib/utils/storage.ts';
import { isFilterSectionId, type FilterSectionId } from '#lib/browse/filterSections.ts';
import {
  dayHeaderHeight,
  defaultGridSize,
  gridRowHeight,
  gridRowTolerance,
  isGridSize,
  type GridSize
} from '#lib/browse/gridSizes.ts';
import { layout } from '#lib/device/layout.svelte.ts';
import { ui } from '#lib/stores/ui.svelte.ts';
import type { TileAnchor } from '#lib/browse/gridZoom.ts';

export type TileInfo = 'none' | 'badges' | 'full';

const TILE_INFO_ORDER: TileInfo[] = ['none', 'badges', 'full'];

const STORAGE_KEY = 'immich-edit:browseView';

type Persisted = {
  filtersOpen: boolean;
  filterSections: FilterSectionId[];
  gridSizeChoice?: GridSize;
  loupeAutoAdvance: boolean;
  loupeInfoOpen: boolean;
  tileInfo: TileInfo;
};

class BrowseViewStore {
  #chosenSize = $state<GridSize | null>(null);
  activeId = $state<string | null>(null);
  loupeId = $state<string | null>(null);
  #infoDocked = $state(false);
  #infoSheet = $state(false);
  loupeTagsOpen = $state(false);
  loupeAutoAdvance = $state(false);
  tileInfo = $state<TileInfo>('badges');
  #filtersDocked = $state(false);
  #filtersSheet = $state(false);
  #compact = $state(false);
  filterSections = $state<FilterSectionId[]>([]);
  filterPage = $state<FilterSectionId | null>(null);
  editorReturnLoupeId = $state<string | null>(null);
  loupeReturn: { on: string; to: string } | null = null;
  lastGridPath = $state<string | null>(null);
  private gridAnchors = new Map<string, TileAnchor>();

  constructor() {
    const stored = readStored<Persisted>(STORAGE_KEY);
    const size = stored?.gridSizeChoice;
    if (isGridSize(size)) this.#chosenSize = size;
    if (typeof stored?.loupeAutoAdvance === 'boolean')
      this.loupeAutoAdvance = stored.loupeAutoAdvance;
    if (typeof stored?.loupeInfoOpen === 'boolean') this.#infoDocked = stored.loupeInfoOpen;
    if (stored?.tileInfo && TILE_INFO_ORDER.includes(stored.tileInfo))
      this.tileInfo = stored.tileInfo;
    if (typeof stored?.filtersOpen === 'boolean') this.#filtersDocked = stored.filtersOpen;
    if (Array.isArray(stored?.filterSections))
      this.filterSections = stored.filterSections.filter(isFilterSectionId);
  }

  private persist(): void {
    writeStored(STORAGE_KEY, {
      filtersOpen: this.#filtersDocked,
      filterSections: this.filterSections,
      gridSizeChoice: this.#chosenSize ?? undefined,
      loupeAutoAdvance: this.loupeAutoAdvance,
      loupeInfoOpen: this.#infoDocked,
      tileInfo: this.tileInfo
    } satisfies Persisted);
  }

  get gridSize(): GridSize {
    return this.#chosenSize ?? defaultGridSize(layout.mode);
  }

  get rowHeight(): number {
    return gridRowHeight(this.gridSize, layout);
  }

  get rowTolerance(): number {
    return gridRowTolerance(layout.phone);
  }

  get dayHeaderHeight(): number {
    return dayHeaderHeight(layout.mode);
  }

  setGridSize(size: GridSize): void {
    this.#chosenSize = size;
    this.persist();
  }

  setLoupeAutoAdvance(on: boolean): void {
    this.loupeAutoAdvance = on;
    this.persist();
  }

  get loupeInfoOpen(): boolean {
    return this.#compact ? this.#infoSheet : this.#infoDocked;
  }

  get loupeInfoSheet(): boolean {
    return this.#compact && this.#infoSheet;
  }

  setLoupeInfoOpen(open: boolean): void {
    if (this.#compact) {
      this.#infoSheet = open;
      return;
    }
    this.#infoDocked = open;
    this.persist();
  }

  toggleLoupeInfo(): void {
    this.setLoupeInfoOpen(!this.loupeInfoOpen);
  }

  get loupeFilmstripShown(): boolean {
    return this.#compact ? ui.loupeCompactFilmstrip : !ui.loupeFilmstripCollapsed;
  }

  toggleLoupeFilmstrip(): void {
    ui.toggleLoupeFilmstrip(this.#compact);
  }

  cycleTileInfo(): void {
    const next =
      TILE_INFO_ORDER[(TILE_INFO_ORDER.indexOf(this.tileInfo) + 1) % TILE_INFO_ORDER.length];
    if (next) this.setTileInfo(next);
  }

  setTileInfo(info: TileInfo): void {
    this.tileInfo = info;
    this.persist();
  }

  get filtersOpen(): boolean {
    return this.#compact ? this.#filtersSheet : this.#filtersDocked;
  }

  setFiltersOpen(open: boolean): void {
    if (!open) this.filterPage = null;
    if (this.#compact) {
      this.#filtersSheet = open;
      return;
    }
    this.#filtersDocked = open;
    this.persist();
  }

  setCompact(compact: boolean): void {
    if (compact === this.#compact) return;
    this.#compact = compact;
    this.#filtersSheet = false;
    this.#infoSheet = false;
  }

  setFilterSection(id: FilterSectionId, open: boolean): void {
    const rest = this.filterSections.filter((section) => section !== id);
    this.filterSections = open ? [...rest, id] : rest;
    this.persist();
  }

  setActive(id: string | null): void {
    this.activeId = id;
  }

  setLastGridPath(path: string): void {
    this.lastGridPath = path;
  }

  setGridAnchor(key: string, anchor: TileAnchor | null): void {
    if (!key) return;
    if (anchor) this.gridAnchors.set(key, anchor);
    else this.gridAnchors.delete(key);
  }

  getGridAnchor(key: string): TileAnchor | null {
    return this.gridAnchors.get(key) ?? null;
  }

  resetLoupeView(): void {
    compare.exit();
  }

  openLoupe(id: string): void {
    this.activeId = id;
    this.loupeId = id;
    this.resetLoupeView();
    this.loupeTagsOpen = false;
  }

  setEditorReturnLoupe(id: string | null): void {
    this.editorReturnLoupeId = id;
  }

  get loupeBehindEditor(): boolean {
    return this.loupeId !== null && this.loupeId === this.editorReturnLoupeId;
  }

  releaseLoupeBehindEditor(): void {
    if (this.loupeBehindEditor) this.closeLoupe();
  }

  consumeEditorReturnLoupe(id: string | null): boolean {
    const returnToLoupe = id !== null && this.editorReturnLoupeId === id;
    this.editorReturnLoupeId = null;
    return returnToLoupe;
  }

  closeLoupe(): void {
    if (this.loupeId) this.activeId = this.loupeId;
    this.loupeId = null;
    this.#infoSheet = false;
    this.resetLoupeView();
    this.loupeTagsOpen = false;
  }
}

export const browseView = new BrowseViewStore();
