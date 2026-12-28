import { knownPhotos, type ImportServer, type Pairs } from '#lib/api/imports.ts';
import { anyReadable, type Card, type CardFile } from '#lib/import/card.ts';
import type { ReadShot } from '#lib/import/reader/shot.ts';
import type { Readers } from '#lib/import/readers.ts';
import {
  dayBatches,
  entriesOf,
  extensionOf,
  groupShots,
  readItem,
  withPairs,
  type CardShot,
  type ImportItem,
  type Known
} from '#lib/import/shots.ts';
import { SelectionStore } from '#lib/stores/selection.svelte.ts';
import { runPool } from '#lib/utils/pool.ts';

export type CardView = 'new' | 'known' | 'all';

const READS = 4;
const CHECK_AFTER = 200;
const LOOK_MS = 2000;

function newestFirst(a: ImportItem, b: ImportItem): number {
  if (a.taken !== b.taken) return a.taken < b.taken ? 1 : -1;
  return a.id < b.id ? 1 : -1;
}

export class CardScan {
  #read = $state.raw<ImportItem[]>([]);
  #found = $state.raw<ReadonlyMap<string, Known>>(new Map());
  #pairs = $state<Pairs>('stack');
  view = $state<CardView>('new');
  minRating = $state(0);
  offFolders = $state.raw<ReadonlySet<string>>(new Set());
  busy = $state(true);
  unchecked = $state(false);
  removed = $state(false);
  readonly selection = new SelectionStore({ followAnchor: true });
  readonly name: string;
  readonly total: number;
  readonly size: number;
  readonly left: readonly CardFile[];
  readonly server: ImportServer;
  #shots: CardShot[];
  #readers: Readers;
  #stopped = false;
  #watch: ReturnType<typeof setInterval> | null = null;
  #checks: Promise<void> = Promise.resolve();

  readonly items = $derived(this.#read.map((item) => this.#seen(item)));
  readonly folders = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const { folder } of this.items) counts.set(folder, (counts.get(folder) ?? 0) + 1);
    return [...counts].sort(([a], [b]) => (a < b ? -1 : 1));
  });
  readonly rated = $derived(this.items.some((item) => item.rating > 0));
  readonly passing = $derived(
    this.items.filter((item) => item.rating >= this.minRating && !this.offFolders.has(item.folder))
  );
  readonly fresh = $derived(this.passing.filter((item) => item.known === 'new'));
  readonly held = $derived(this.passing.filter((item) => item.known !== 'new'));
  readonly trashed = $derived(this.passing.filter((item) => item.known === 'trashed'));
  readonly shown = $derived(
    this.view === 'all' ? this.passing : this.view === 'new' ? this.fresh : this.held
  );
  readonly #shownIds = $derived(this.shown.map(({ id }) => id));
  readonly chosen = $derived(this.passing.filter((item) => this.selection.has(item.id)));
  readonly chosenSize = $derived(this.chosen.reduce((sum, item) => sum + item.size, 0));

  constructor(card: Card, server: ImportServer, readers: Readers) {
    const { shots, left } = groupShots(card.files, new Set(server.extensions));
    this.name = card.name;
    this.server = server;
    this.left = left;
    this.total = shots.length;
    this.size = shots.reduce((sum, shot) => sum + shot.size, 0);
    this.#shots = shots.sort((a, b) => b.main.file.lastModified - a.main.file.lastModified);
    this.#readers = readers;
  }

  run = async (): Promise<void> => {
    let read: ImportItem[] = [];
    const flush = (): void => {
      const batch = read;
      read = [];
      if (batch.length === 0) return;
      this.#read = [...this.#read, ...batch].sort(newestFirst);
      this.#checks = this.#checks.then(() => this.#check(batch));
    };
    await runPool(this.#shots, READS, async (shot) => {
      const facts = await this.#facts(shot);
      if (this.#stopped) return;
      read.push(readItem(shot, facts));
      if (read.length >= CHECK_AFTER) flush();
    });
    flush();
    await this.#checks;
    this.busy = false;
  };

  watch = (): void => {
    if (this.#stopped || this.#watch !== null) return;
    this.#watch = setInterval(() => void this.#look(), LOOK_MS);
  };

  stop = (): void => {
    this.#stopped = true;
    if (this.#watch !== null) clearInterval(this.#watch);
  };

  usePairs = (pairs: Pairs): void => {
    if (pairs === this.#pairs) return;
    const before = new Map(this.items.map((item) => [item.id, item.known]));
    this.#pairs = pairs;
    const turned = this.items.filter(({ id, known }) => before.get(id) !== known);
    const ids = (fresh: boolean): string[] =>
      turned.filter(({ known }) => (known === 'new') === fresh).map(({ id }) => id);
    this.selection.mark(ids(false), false);
    this.selection.mark(ids(true), true);
  };

  toggleFolder = (folder: string): void => {
    const next = new Set(this.offFolders);
    if (!next.delete(folder)) next.add(folder);
    this.offFolders = next;
  };

  check = (id: string, extend: boolean): void => {
    if (extend) this.selection.range(this.#shownIds, id);
    else this.selection.toggle(id);
  };

  rangeTo = (id: string): ReadonlySet<string> => this.selection.rangeTarget(this.#shownIds, id);

  selectAll = (): void => {
    this.selection.replace(
      this.fresh.map((item) => item.id),
      null
    );
  };

  restoreTrashed = (): void => {
    this.selection.setMany(
      this.trashed.map((item) => item.id),
      true
    );
  };

  async #look(): Promise<void> {
    const shots = this.#shots;
    const sample = new Set([shots[0], shots[shots.length >> 1], shots.at(-1)]);
    const files = [...sample].flatMap((shot) => shot?.look.file ?? []);
    this.removed = files.length > 0 && !(await anyReadable(files));
  }

  async #facts(shot: CardShot): Promise<ReadShot | null> {
    while (!this.#stopped) {
      const read = await this.#readers.shot(shot.look.file).catch(() => null);
      if (read?.taken || read?.previews.length) return read;
      await this.#look();
      if (!this.removed) return read;
      await new Promise((resolve) => setTimeout(resolve, LOOK_MS));
    }
    return null;
  }

  #seen(read: ImportItem): ImportItem {
    const item = withPairs(read, this.#pairs);
    const states = item.files
      .filter(({ path }) => extensionOf(path) !== 'xmp')
      .map(({ path }) => this.#found.get(path));
    if (states.includes(undefined)) return item;
    return { ...item, known: states.includes('trashed') ? 'trashed' : 'known' };
  }

  async #check(read: readonly ImportItem[]): Promise<void> {
    const found = new Map(this.#found);
    for (const batch of dayBatches(read)) {
      if (this.#stopped) return;
      const files = batch.flatMap(entriesOf).filter((entry) => extensionOf(entry.path) !== 'xmp');
      try {
        const answers = await knownPhotos(files);
        files.forEach(({ path }, i) => {
          const answer = answers[i];
          if (answer) found.set(path, answer.trashed ? 'trashed' : 'known');
        });
      } catch {
        this.unchecked = true;
      }
    }
    this.#found = found;
    const ids = new Set(read.map(({ id }) => id));
    this.selection.mark(
      this.items.filter(({ id, known }) => ids.has(id) && known === 'new').map(({ id }) => id),
      true
    );
  }
}
