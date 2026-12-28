import { goto } from '$app/navigation';
import type { Card } from '#lib/import/card.ts';
import { importModule } from '#lib/import/module.svelte.ts';
import type { ImportItem } from '#lib/import/shots.ts';
import { navHistory } from '#lib/stores/navHistory.ts';

export interface ImportGridHost {
  move: (key: string) => void;
  scrollTo: (id: string) => void;
  cancelDrag: () => boolean;
}

class ImportView {
  activeId = $state<string | null>(null);
  previewing = $state(false);
  grid: ImportGridHost | null = null;
  toggleZoom: (() => void) | null = null;

  readonly items = $derived<readonly ImportItem[]>(importModule.scan?.shown ?? []);
  readonly index = $derived(this.items.findIndex(({ id }) => id === this.activeId));
  readonly current = $derived(this.items[Math.max(0, this.index)] ?? null);

  readonly place = $derived(`${Math.max(0, this.index) + 1} of ${this.items.length}`);

  near = (delta: number): ImportItem | null => this.items[Math.max(0, this.index) + delta] ?? null;

  step = (delta: number): void => {
    const next = this.near(delta);
    if (next) this.activeId = next.id;
  };

  toggle = (): void => {
    if (this.current) importModule.scan?.check(this.current.id, false);
  };

  open = (id: string | null = this.current?.id ?? null): void => {
    if (!id) return;
    this.activeId = id;
    this.previewing = true;
  };

  toGrid = (): void => {
    this.previewing = false;
  };

  reset = (): void => {
    this.previewing = false;
    this.activeId = null;
  };

  close = (): void => {
    if (this.grid?.cancelDrag()) return;
    navHistory.back('/photos');
  };
}

export const importView = new ImportView();

export function importCard(card: Promise<Card | null>): void {
  importView.reset();
  void goto('/import');
  void importModule.open(card);
}
