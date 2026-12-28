import { importLayout, type Destination, type Layout, type LayoutGroup } from '#lib/api/imports.ts';
import { checkLibraries, confirmLibrary, type LibraryList } from '#lib/api/libraries.ts';
import { importOptions } from '#lib/import/options.svelte.ts';
import { extensionOf, type ImportItem } from '#lib/import/shots.ts';
import { ApiError } from '#lib/api/client.ts';
import { folderFixes } from '#lib/settings/libraryStatus.ts';
import { errorMessage } from '#lib/utils/errors.ts';
import { sameValue } from '#lib/utils/sameValue.ts';

const PLAN_AFTER_MS = 200;

export const DATE_FOLDERS = [
  '{yyyy}/{yyyy}-{mm}-{dd}',
  '{yyyy}/{mm}/{dd}',
  '{yyyy}/{mm}',
  '{yyyy}-{mm}-{dd}'
];

export interface DestinationChoice {
  id: string;
  library: string;
  root: string;
  name: string;
  free: number;
}

interface Plan {
  destination: Destination;
  groups: LayoutGroup[];
}

export function layoutGroups(items: readonly ImportItem[]): LayoutGroup[] {
  const groups = new Map<string, LayoutGroup>();
  for (const { folder, taken, files } of items) {
    const date = taken.slice(0, 10);
    const key = `${date}/${folder}`;
    const group = groups.get(key) ?? { folder, date, count: 0, extensions: [] };
    group.count += 1;
    for (const { path } of files) {
      const extension = extensionOf(path);
      if (!group.extensions.includes(extension)) group.extensions.push(extension);
    }
    groups.set(key, group);
  }
  return [...groups.values()].sort((a, b) =>
    `${a.date}/${a.folder}` < `${b.date}/${b.folder}` ? -1 : 1
  );
}

export function dateFolderText(pattern: string, date: string): string {
  const [year = '', month = '', day = ''] = date.split('-');
  return pattern.replaceAll('{yyyy}', year).replaceAll('{mm}', month).replaceAll('{dd}', day);
}

class ImportDestination {
  list = $state.raw<LibraryList | null>(null);
  busy = $state(false);
  failure = $state<string | null>(null);
  layout = $state.raw<Layout | null>(null);
  error = $state<string | null>(null);
  unanswered = $state(false);
  #plan: Plan | null = null;
  #timer: ReturnType<typeof setTimeout> | undefined;

  readonly #mine = $derived(
    (this.list?.libraries ?? [])
      .filter(({ mine }) => mine)
      .flatMap((library) => library.paths.map((entry) => ({ library, entry })))
  );
  readonly choices = $derived<DestinationChoice[]>(
    this.#mine.flatMap(({ library, entry }) =>
      entry.status === 'ready'
        ? [
            {
              id: `${library.id}:${entry.path}`,
              library: library.id,
              root: entry.path,
              name: library.paths.length > 1 ? `${library.name} · ${entry.path}` : library.name,
              free: entry.free
            }
          ]
        : []
    )
  );
  readonly fixes = $derived(folderFixes(this.#mine));
  readonly choice = $derived.by(() => {
    const { destination } = importOptions.form;
    return (
      this.choices.find(
        ({ library, root }) => library === destination?.library && root === destination.root
      ) ?? null
    );
  });

  check = async (first?: () => Promise<void>): Promise<void> => {
    if (this.busy) return;
    this.busy = true;
    this.failure = null;
    try {
      await first?.();
      this.list = await checkLibraries();
      const [only] = this.choices;
      if (importOptions.toLibrary && !importOptions.form.destination && only) this.choose(only);
    } catch (e) {
      this.failure = errorMessage(e);
    } finally {
      this.busy = false;
    }
  };

  confirm = (library: string): Promise<void> => this.check(() => confirmLibrary(library));

  use = (external: boolean): void => {
    importOptions.useLibrary(external);
    const [first] = this.choices;
    if (external && first) this.choose(first);
    if (external) void this.check();
  };

  choose = ({ library, root }: DestinationChoice): void => {
    const { destination } = importOptions.form;
    importOptions.useLibrary(true, {
      organize: destination?.organize ?? 'date',
      date_folders: destination?.date_folders ?? (DATE_FOLDERS[0] as string),
      folder: '',
      library,
      root
    });
  };

  set = (patch: Partial<Destination>): void => {
    const { destination } = importOptions.form;
    if (destination) importOptions.set({ destination: { ...destination, ...patch } });
  };

  plan = (destination: Destination | null, items: readonly ImportItem[]): void => {
    const plan = destination && { destination, groups: layoutGroups(items) };
    if (sameValue(plan, this.#plan)) return;
    this.#plan = plan;
    clearTimeout(this.#timer);
    if (plan) this.#timer = setTimeout(() => void this.#load(plan), PLAN_AFTER_MS);
    else this.#show(null, null);
  };

  retry = (): void => {
    if (this.#plan) void this.#load(this.#plan);
  };

  async #load(plan: Plan): Promise<void> {
    try {
      const layout = await importLayout(plan.destination, plan.groups);
      if (this.#plan === plan) this.#show(layout, null);
    } catch (e) {
      if (this.#plan !== plan) return;
      this.#show(null, errorMessage(e));
      this.unanswered = !(e instanceof ApiError && e.status === 400);
    }
  }

  #show(layout: Layout | null, error: string | null): void {
    this.layout = layout;
    this.error = error;
    this.unanswered = false;
  }
}

export const importDestination = new ImportDestination();
