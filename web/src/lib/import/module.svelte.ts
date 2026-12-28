import { stayWhile } from '#lib/api/client.ts';
import {
  createImport,
  discardImport,
  importServer,
  listImports,
  resumeImport,
  type ImportSummary
} from '#lib/api/imports.ts';
import type { Card } from '#lib/import/card.ts';
import { importOptions } from '#lib/import/options.svelte.ts';
import { pictures } from '#lib/import/pictures.ts';
import { readers } from '#lib/import/readers.ts';
import { isJobActive } from '#lib/api/jobs.ts';
import { ImportRun } from '#lib/import/run.svelte.ts';
import { CardScan } from '#lib/import/scan.svelte.ts';
import { entriesOf, extensionOf, groupShots, readItem, withFiles } from '#lib/import/shots.ts';
import { jobs } from '#lib/stores/jobs.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';

class ImportModule {
  scan = $state.raw<CardScan | null>(null);
  run = $state.raw<ImportRun | null>(null);
  runs = $state.raw<ImportRun[]>([]);
  past = $state.raw<ImportSummary[]>([]);
  opening = $state(false);
  starting = $state(false);
  #queue: Promise<void> = Promise.resolve();
  #open = false;

  readonly copying = $derived(this.runs.filter((run) => run.active));
  readonly ahead = $derived.by(() => {
    const [first] = this.copying;
    return first && this.run && first !== this.run && this.run.active ? first : null;
  });

  constructor() {
    stayWhile(() => this.copying.length > 0);
  }

  open = async (picked: Promise<Card | null> | Card | null): Promise<void> => {
    this.opening = true;
    try {
      const card = await picked;
      if (!card) return;
      const scan = new CardScan(card, await importServer(), readers);
      this.leave();
      this.scan = scan;
      void scan.run();
      if (this.#open) scan.watch();
    } catch (e) {
      toasts.fail('Could not open the folder', e);
    } finally {
      this.opening = false;
    }
  };

  leave = (): void => {
    this.scan?.stop();
    this.scan = null;
    this.run = null;
    this.runs = this.copying;
    if (this.runs.length === 0) pictures.clear();
  };

  hide = (): void => {
    this.#open = false;
    if (this.run?.settled) this.leave();
    this.scan?.stop();
    this.scan = null;
    this.run = null;
    if (this.runs.length === 0) pictures.clear();
  };

  show = (): void => {
    this.#open = true;
    this.scan?.watch();
    if (this.scan || this.run) return;
    this.run = this.copying[0] ?? this.runs.at(-1) ?? null;
  };

  start = async (): Promise<void> => {
    const { scan } = this;
    if (!scan || scan.busy || this.starting) return;
    this.starting = true;
    try {
      const items = scan.chosen;
      const options = importOptions.form;
      const record = await createImport(scan.name, items.flatMap(entriesOf), options);
      importOptions.remember();
      scan.stop();
      if (this.scan === scan) this.scan = null;
      const files = new Map(
        items.flatMap((item) => item.files.map(({ path, file }) => [path, file] as const))
      );
      this.#enqueue(new ImportRun(record, items, readers, { files, left: scan.left, options }));
    } catch (e) {
      toasts.fail('Could not start the import', e);
    } finally {
      this.starting = false;
    }
  };

  wake = (): void => {
    for (const run of this.copying) run.wake();
  };

  continue = async (summary: ImportSummary, picked: Promise<Card | null>): Promise<void> => {
    this.opening = true;
    try {
      const card = await picked;
      if (!card) return;
      const [record, server] = await Promise.all([resumeImport(summary.id), importServer()]);
      const wanted = new Set(record.files.map((file) => extensionOf(file.path)));
      const paths = new Set(record.files.map((file) => file.path));
      const items = groupShots(card.files, wanted)
        .shots.filter((shot) => shot.files.some(({ path }) => paths.has(path)))
        .map((shot) =>
          readItem(
            withFiles(shot, ({ path }) => paths.has(path)),
            null
          )
        );
      const run = new ImportRun(record, items, readers, {
        left: groupShots(card.files, new Set(server.extensions)).left
      });
      if (run.relink(card) === 0) {
        toasts.push('warn', `None of the missing files are in ${card.name}`);
        return;
      }
      this.#enqueue(run);
    } catch (e) {
      toasts.fail('Could not continue the import', e);
    } finally {
      this.opening = false;
    }
  };

  again = async (run: ImportRun): Promise<void> => {
    if (!run.job || !isJobActive(run.job.status)) {
      await this.resend(run.record);
      await run.refresh().catch(() => undefined);
    }
    if (run.copiedShots === run.total || run.active) return;
    run.requeue();
    this.#enqueue(run);
  };

  relink = async (run: ImportRun, picked: Promise<Card | null>): Promise<void> => {
    try {
      const card = await picked;
      if (card && run.relink(card) === 0) {
        toasts.push('warn', `None of the missing files are in ${card.name}`);
      }
    } catch (e) {
      toasts.fail('Could not open the folder', e);
    }
  };

  resend = async (summary: ImportSummary): Promise<void> => {
    try {
      await resumeImport(summary.id);
      await Promise.all([jobs.load(), this.refresh()]);
    } catch (e) {
      toasts.fail('Could not continue the import', e);
    }
  };

  discard = async (summary: ImportSummary): Promise<void> => {
    try {
      await discardImport(summary.id);
      await this.refresh();
    } catch (e) {
      toasts.fail('Could not remove the import', e);
    }
  };

  refresh = async (): Promise<void> => {
    try {
      this.past = await listImports();
    } catch (e) {
      toasts.fail('Could not load earlier imports', e);
    }
  };

  #enqueue(run: ImportRun): void {
    this.run = run;
    this.runs = [...this.runs.filter((other) => other.active && other !== run), run];
    void jobs.load();
    this.#queue = this.#queue.then(async () => {
      try {
        await run.copy();
      } catch (e) {
        toasts.fail('The import stopped', e);
      }
      void jobs.load();
      void this.refresh();
    });
  }
}

export const importModule = new ImportModule();
