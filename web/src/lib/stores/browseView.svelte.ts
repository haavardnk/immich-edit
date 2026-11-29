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
import type { Layout, LayoutMode } from '#lib/device/layoutRules.ts';
import { ui } from '#lib/stores/ui.svelte.ts';
import type { TileAnchor } from '#lib/browse/gridZoom.ts';
import { nextTileInfo, tileInfoFrom, type TileInfo } from '#lib/browse/tileOverlay.ts';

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
  tileInfo = $state<TileInfo>('icons');
  #filtersDocked = $state(false);
  #filtersSheet = $state(false);
  #viewDocked = $state(false);
  #viewSheet = $state(false);
  #compact = $state(false);
  #mode: LayoutMode | null = null;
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
    this.tileInfo = tileInfoFrom(stored?.tileInfo) ?? this.tileInfo;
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
    this.setTileInfo(nextTileInfo(this.tileInfo));
  }

  setTileInfo(info: TileInfo): void {
    this.tileInfo = info;
    this.persist();
  }

  get filtersOpen(): boolean {
    return this.#compact ? this.#filtersSheet : this.#filtersDocked;
  }

  setFiltersOpen(open: boolean): void {
    if (open) this.#closeView();
    else this.filterPage = null;
    if (this.#compact) {
      this.#filtersSheet = open;
      return;
    }
    this.#filtersDocked = open;
    this.persist();
  }

  get viewOpen(): boolean {
    return this.#compact ? this.#viewSheet : layout.wide && this.#viewDocked;
  }

  setViewOpen(open: boolean): void {
    if (!open) {
      this.#closeView();
      return;
    }
    this.setFiltersOpen(false);
    if (this.#compact) this.#viewSheet = true;
    else this.#viewDocked = true;
  }

  #closeView(): void {
    this.#viewSheet = false;
    this.#viewDocked = false;
  }

  setLayout({ mode, compact }: Pick<Layout, 'mode' | 'compact'>): void {
    if (mode !== this.#mode || compact !== this.#compact) this.filterPage = null;
    this.#mode = mode;
    if (compact === this.#compact) return;
    this.#compact = compact;
    this.#filtersSheet = false;
    this.#viewSheet = false;
    this.#infoSheet = false;
  }

  navigated(from: URL | undefined, to: URL | undefined): void {
    if (from?.pathname !== to?.pathname) this.filterPage = null;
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
