import { ApiError } from '#lib/api/client.ts';
import {
  finishImport,
  getImport,
  sendChunk,
  type ImportFile,
  type ImportOptions,
  type ImportRecord
} from '#lib/api/imports.ts';
import { isJobActive } from '#lib/api/jobs.ts';
import { anyReadable, readable, type Card, type CardFile } from '#lib/import/card.ts';
import { ChunkSize } from '#lib/import/chunkSize.ts';
import type { Readers } from '#lib/import/readers.ts';
import { fileName, type ImportItem } from '#lib/import/shots.ts';
import { jobs } from '#lib/stores/jobs.svelte.ts';
import { errorMessage } from '#lib/utils/errors.ts';
import { runPool } from '#lib/utils/pool.ts';

export type RunState = 'queued' | 'copying' | 'stopped' | 'copied';
export type Hold = 'offline' | 'signedOut' | 'full' | 'removed';
export type CopyState = 'waiting' | 'copying' | 'copied' | 'failed';

export interface ShotProgress {
  state: CopyState;
  progress: number;
}

export interface CopyFile {
  position: number;
  modified: number | null;
  shot: number;
  path: string;
  size: number;
  received: number;
  state: CopyState;
  file: File | null;
  error: string | null;
}

const FILES_AT_ONCE = 3;
const CHUNK_TIMEOUT_MS = 90_000;
const REDRAW_MS = 150;
const RATE_WINDOW_MS = 10_000;
const RETRY_MS = 1_000;
const MAX_RETRY_MS = 15_000;
const MAX_MISMATCHES = 5;
const TIMEOUTS = new Set([408, 504, 524]);
const PASSING = new Set([401, 408, 429]);

class Stopped extends Error {}

function copyFile(file: ImportFile, from: File | undefined): CopyFile {
  const { position, shot, path, size, modified_at, received, state } = file;
  const copied = state === 'staged' || state === 'sent';
  return {
    position,
    shot,
    path,
    size,
    modified: modified_at === null ? null : Date.parse(modified_at),
    received,
    state: copied ? 'copied' : 'waiting',
    file: from ?? null,
    error: null
  };
}

function recordShots(files: readonly ImportFile[]): ImportFile[][] {
  const shots = new Map<number, ImportFile[]>();
  for (const file of files) shots.set(file.shot, [...(shots.get(file.shot) ?? []), file]);
  return [...shots.values()];
}

function modified(file: File): number {
  return file.lastModified;
}

function fileKey(path: string, size: number, time: number | null): string {
  return `${fileName(path)}|${size}|${time}`;
}

async function unreadReason(blob: Blob | undefined): Promise<string> {
  if (!blob) return 'The file was not found.';
  return (await readable(blob))
    ? 'Could not be checked. Reload the page, then continue the import.'
    : 'The file could not be read.';
}

function shotProgress(files: readonly CopyFile[]): ShotProgress {
  const size = files.reduce((sum, file) => sum + file.size, 0);
  const received = files.reduce((sum, file) => sum + file.received, 0);
  const has = (state: CopyState): boolean => files.some((file) => file.state === state);
  const state = has('failed')
    ? 'failed'
    : has('copying')
      ? 'copying'
      : has('waiting')
        ? 'waiting'
        : 'copied';
  return { state, progress: size > 0 ? received / size : 0 };
}

export class ImportRun {
  state = $state<RunState>('queued');
  hold = $state<Hold | null>(null);
  paused = $state(false);
  record = $state.raw<ImportRecord>() as ImportRecord;
  readonly items: readonly ImportItem[];
  readonly left: readonly CardFile[];
  readonly options: ImportOptions | null;
  #files: CopyFile[];
  #tick = $state(0);
  #drawn = 0;
  #drawing: ReturnType<typeof setTimeout> | null = null;
  #readers: Readers;
  #chunk = new ChunkSize();
  #abort = new AbortController();
  #resume: (() => void) | null = null;
  #open: Promise<void> = Promise.resolve();
  #sent: { at: number; bytes: number }[] = [];
  #waits = new Set<() => void>();

  readonly files = $derived.by(() => {
    void this.#tick;
    return this.#files.map((file) => ({ ...file }));
  });
  readonly failed = $derived(this.files.filter((file) => file.state === 'failed'));
  readonly copiedBytes = $derived(this.files.reduce((sum, file) => sum + file.received, 0));
  readonly bytesPerSecond = $derived.by(() => {
    void this.#tick;
    const [first] = this.#sent;
    if (!first) return 0;
    const seconds = (Date.now() - first.at) / 1000;
    return seconds < 1 ? 0 : this.#sent.reduce((sum, part) => sum + part.bytes, 0) / seconds;
  });
  readonly shots = $derived.by(() => {
    const shots = new Map<number, CopyFile[]>();
    for (const file of this.files) {
      const group = shots.get(file.shot);
      if (group) group.push(file);
      else shots.set(file.shot, [file]);
    }
    return shots;
  });
  readonly copiedShots = $derived(
    [...this.shots.values()].filter((files) => files.every(({ state }) => state === 'copied'))
      .length
  );
  readonly progress = $derived.by(() => {
    const byItem = new Map<string, ShotProgress>();
    const items = new Map(this.items.map((item) => [item.main.path, item.id]));
    for (const files of this.shots.values()) {
      const id = files.map((file) => items.get(file.path)).find((found) => found !== undefined);
      if (id) byItem.set(id, shotProgress(files));
    }
    return byItem;
  });
  readonly job = $derived(jobs.jobs.find(({ id }) => id === this.record.job_id) ?? null);
  readonly sentShots = $derived(
    recordShots(this.record.files).filter((shot) => shot.every(({ state }) => state === 'sent'))
  );
  readonly unsentShots = $derived(
    recordShots(this.record.files).filter((shot) => shot.some(({ state }) => state === 'staged'))
  );
  readonly added = $derived(Math.max(this.job?.completed ?? 0, this.sentShots.length));
  readonly settled = $derived(
    this.state === 'copied' &&
      (this.job === null ||
        !isJobActive(this.job.status) ||
        this.job.completed + this.job.failed >= this.copiedShots)
  );
  readonly secondsLeft = $derived(
    this.bytesPerSecond > 0 ? (this.record.size - this.copiedBytes) / this.bytesPerSecond : null
  );

  constructor(
    record: ImportRecord,
    items: readonly ImportItem[],
    readers: Readers,
    extra: {
      files?: ReadonlyMap<string, File>;
      left?: readonly CardFile[];
      options?: ImportOptions;
    } = {}
  ) {
    this.record = record;
    this.items = items;
    this.left = extra.left ?? [];
    this.options = extra.options ?? null;
    this.#readers = readers;
    this.#files = record.files.map((file) => copyFile(file, extra.files?.get(file.path)));
  }

  get total(): number {
    return this.shots.size;
  }

  get active(): boolean {
    return this.state === 'copying' || this.state === 'queued';
  }

  get moving(): boolean {
    const waits = this.hold === 'signedOut' || this.hold === 'full';
    return this.state === 'copying' && !this.paused && !waits;
  }

  copy = async (): Promise<void> => {
    if (this.state !== 'queued') return;
    this.state = 'copying';
    try {
      const open = this.#files.filter((file) => file.state === 'waiting');
      let failure: unknown = null;
      await runPool(open, FILES_AT_ONCE, async (file) => {
        if (failure) return;
        await this.#copyFile(file).catch((e: unknown) => (failure ??= e));
      });
      if (failure) throw failure;
      if (this.#files.every((file) => file.state === 'copied')) await this.#finish();
      this.state = 'copied';
    } catch (e) {
      this.state = 'stopped';
      if (!(e instanceof Stopped)) throw e;
    } finally {
      this.#draw(true);
    }
  };

  pause = (): void => {
    if (this.paused) return;
    this.paused = true;
    this.#open = new Promise((resolve) => (this.#resume = resolve));
  };

  resume = (): void => {
    this.paused = false;
    this.hold = null;
    this.#sent = [];
    this.#resume?.();
    this.#resume = null;
  };

  wake = (): void => {
    for (const end of this.#waits) end();
  };

  stop = (): void => {
    this.#abort.abort();
    this.wake();
    if (this.state === 'queued') this.state = 'stopped';
    this.resume();
  };

  requeue = (): void => {
    for (const file of this.#files) {
      if (file.state !== 'copied') Object.assign(file, { state: 'waiting', error: null });
    }
    this.#abort = new AbortController();
    this.state = 'queued';
    this.#draw(true);
  };

  relink = (card: Card): number => {
    const byPath = new Map(card.files.map((entry) => [entry.path, entry.file]));
    const byName = new Map(
      card.files.map((entry) => [
        fileKey(entry.path, entry.file.size, modified(entry.file)),
        entry.file
      ])
    );
    const matches = this.#files.map((file) => {
      const key = fileKey(file.path, file.size, file.modified);
      const same = byPath.get(file.path);
      return same && fileKey(file.path, same.size, modified(same)) === key ? same : byName.get(key);
    });
    const found = this.#files.filter((file, i) => file.state !== 'copied' && matches[i]).length;
    if (found === 0) return 0;
    this.#files.forEach((file, i) => (file.file = matches[i] ?? null));
    this.resume();
    return found;
  };

  refresh = async (): Promise<void> => {
    this.record = await getImport(this.record.id);
  };

  async #finish(): Promise<void> {
    for (let wait = RETRY_MS; ; wait = Math.min(MAX_RETRY_MS, wait * 2)) {
      try {
        this.record = await finishImport(this.record.id);
        this.hold = null;
        return;
      } catch (e) {
        if (e instanceof ApiError && e.status === 404) throw e;
        if (this.#abort.signal.aborted) throw new Stopped();
        await this.#wait(this.#holdFor(e), wait);
      }
    }
  }

  async #copyFile(file: CopyFile): Promise<void> {
    file.state = 'copying';
    this.#draw();
    let trouble = 0;
    let mismatches = 0;
    while (file.received < file.size) {
      await this.#open;
      if (this.#abort.signal.aborted) {
        file.state = 'waiting';
        throw new Stopped();
      }
      const blob = file.file?.slice(file.received, file.received + this.#chunk.bytes);
      const sha1 = blob && (await this.#readers.sha1(blob).catch(() => null));
      if (!blob || !sha1) {
        if (await this.#cardGone(file)) continue;
        this.#fail(file, await unreadReason(blob));
        return;
      }
      const began = Date.now();
      try {
        const signal = AbortSignal.any([this.#abort.signal, AbortSignal.timeout(CHUNK_TIMEOUT_MS)]);
        const chunk = { offset: file.received, blob, sha1 };
        const received = await sendChunk(this.record.id, file.position, chunk, signal);
        this.#chunk.sent(blob.size, Date.now() - began);
        this.#moved(received - file.received);
        file.received = received;
        trouble = 0;
        if (!this.paused) this.hold = null;
      } catch (e) {
        if (this.#abort.signal.aborted) continue;
        if (e instanceof ApiError) {
          if (e.code === 'chunk_offset') {
            file.received = (e.body as { received: number }).received;
            continue;
          }
          if (e.code === 'chunk_mismatch' && ++mismatches < MAX_MISMATCHES) continue;
          if (e.status === 413 && this.#chunk.refused()) continue;
          if (e.status === 404) throw e;
          if (TIMEOUTS.has(e.status)) this.#chunk.slow();
          else if (e.status >= 400 && e.status < 500 && !PASSING.has(e.status)) {
            this.#fail(
              file,
              e.status === 413
                ? 'A proxy in front of immich-edit refuses uploads of 1 MB.'
                : errorMessage(e)
            );
            return;
          }
        } else this.#chunk.slow();
        const wait = Math.min(MAX_RETRY_MS, RETRY_MS * 2 ** trouble);
        trouble = (await this.#wait(this.#holdFor(e), wait)) ? 0 : trouble + 1;
      }
      this.#draw();
    }
    file.state = 'copied';
    this.#draw();
  }

  #holdFor(e: unknown): Hold {
    if (!(e instanceof ApiError)) return 'offline';
    if (e.status === 401 || e.status === 0) return 'signedOut';
    return e.status === 507 ? 'full' : 'offline';
  }

  async #wait(hold: Hold, ms: number): Promise<boolean> {
    this.hold = hold;
    this.#sent = [];
    this.#draw(true);
    if (this.#abort.signal.aborted) return true;
    return new Promise((resolve) => {
      const end = (woken: boolean): void => {
        clearTimeout(timer);
        this.#waits.delete(wake);
        resolve(woken);
      };
      const wake = (): void => end(true);
      const timer = setTimeout(() => end(false), ms);
      this.#waits.add(wake);
    });
  }

  async #cardGone(file: CopyFile): Promise<boolean> {
    if (!file.file) return false;
    if (this.hold === 'removed') return true;
    const others = this.#files
      .filter((other) => other !== file && other.file)
      .sort((a, b) => Number(a.state === 'copied') - Number(b.state === 'copied'))
      .slice(0, 3);
    if (others.length === 0) return false;
    if (await anyReadable(others.flatMap(({ file: other }) => other ?? []))) return false;
    this.pause();
    this.hold = 'removed';
    return true;
  }

  #fail(file: CopyFile, error: string): void {
    file.state = 'failed';
    file.error = error;
    this.#draw();
  }

  #moved(bytes: number): void {
    const at = Date.now();
    this.#sent = [...this.#sent.filter((part) => at - part.at < RATE_WINDOW_MS), { at, bytes }];
  }

  #draw(now = false): void {
    const due = Date.now() - this.#drawn >= REDRAW_MS;
    if (now || due) {
      this.#drawn = Date.now();
      this.#tick += 1;
      return;
    }
    if (this.#drawing !== null) return;
    this.#drawing = setTimeout(() => {
      this.#drawing = null;
      this.#draw(true);
    }, REDRAW_MS);
  }
}
