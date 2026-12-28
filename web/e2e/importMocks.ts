import type { BrowserContext, Page, Route } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import type { ExternalLibrary } from '../src/lib/api/libraries';
import type { Destination, LayoutFolder, LayoutGroup } from '../src/lib/api/imports';
import { json } from './helpers';

export interface CardPhoto {
  path: string;
  taken: string;
  hue?: number;
  width?: number;
  height?: number;
  rating?: number;
  orientation?: number;
}

interface MockFile {
  position: number;
  shot: number;
  path: string;
  size: number;
  received: number;
  state: string;
  asset_id: string | null;
  added: boolean;
  modified_at: string | null;
  captured_at: string | null;
}

interface MockImport {
  id: string;
  name: string;
  options: unknown;
  created_at: string;
  finished_at: string | null;
  job_id: string | null;
  paused: boolean;
  files: MockFile[];
}

export interface ImportMockOptions {
  known?: Record<string, { asset_id: string; trashed: boolean }>;
  extensions?: string[];
  room?: number | null;
  cloudflare?: boolean;
  past?: MockImport[];
  libraries?: ExternalLibrary[];
  folders?: string[];
  excludes?: string;
}

const NOW = '2026-12-22T14:00:00Z';

function exif(taken: string, rating: number, orientation: number): Buffer {
  const date = Buffer.from(`${taken.replaceAll('-', ':').replace('T', ' ')}\0`, 'ascii');
  const model = Buffer.from('Canon EOS R5\0', 'ascii');
  const entry = (tag: number, type: number, count: number, value: number): Buffer => {
    const row = Buffer.alloc(12);
    row.writeUInt16BE(tag, 0);
    row.writeUInt16BE(type, 2);
    row.writeUInt32BE(count, 4);
    if (type === 3) row.writeUInt16BE(value, 8);
    else row.writeUInt32BE(value, 8);
    return row;
  };
  const u16 = (value: number): Buffer => Buffer.from([value >> 8, value & 255]);
  const none = Buffer.alloc(4);
  const root = 8 + 2 + 4 * 12 + 4;
  const sub = root + model.length + 1;
  const dateAt = sub + 2 + 12 + 4;
  const tiff = Buffer.concat([
    Buffer.from('MM\0*\0\0\0\b', 'latin1'),
    u16(4),
    entry(0x110, 2, model.length, root),
    entry(0x112, 3, 1, orientation),
    entry(0x4746, 3, 1, rating),
    entry(0x8769, 4, 1, sub),
    none,
    model,
    Buffer.alloc(1),
    u16(1),
    entry(0x9003, 2, date.length, dateAt),
    none,
    date
  ]);
  const body = Buffer.concat([Buffer.from('Exif\0\0', 'latin1'), tiff]);
  return Buffer.concat([Buffer.from([0xff, 0xe1]), u16(body.length + 2), body]);
}

export async function makeCard(page: Page, root: string, photos: CardPhoto[]): Promise<void> {
  const images = await page.evaluate(
    (wanted) =>
      Promise.all(
        wanted.map(async ({ hue = 210, width = 1200, height = 800 }) => {
          const canvas = new OffscreenCanvas(width, height);
          const context = canvas.getContext('2d')!;
          const sky = context.createLinearGradient(0, 0, 0, height);
          sky.addColorStop(0, `hsl(${hue} 60% 65%)`);
          sky.addColorStop(1, `hsl(${(hue + 40) % 360} 45% 25%)`);
          context.fillStyle = sky;
          context.fillRect(0, 0, width, height);
          for (let i = 0; i < 6; i += 1) {
            context.fillStyle = `hsl(${(hue + i * 50) % 360} 55% 45%)`;
            context.fillRect((i * width) / 6 + 8, height * 0.4, width / 6 - 16, height * 0.3);
          }
          const blob = await canvas.convertToBlob({ type: 'image/jpeg', quality: 0.8 });
          return [...new Uint8Array(await blob.arrayBuffer())];
        })
      ),
    photos
  );
  await Promise.all(
    photos.map(async ({ path, taken, rating = 0, orientation = 1 }, index) => {
      const image = Buffer.from(images[index]!);
      const file = join(root, path);
      await mkdir(dirname(file), { recursive: true });
      await writeFile(
        file,
        Buffer.concat([image.subarray(0, 2), exif(taken, rating, orientation), image.subarray(2)])
      );
    })
  );
}

function destinationOf(options: unknown): Destination | null {
  return (options as { destination?: Destination | null } | null)?.destination ?? null;
}

function layout(
  { folder, organize }: Destination,
  groups: LayoutGroup[],
  known: string[]
): LayoutFolder[] {
  const counts = new Map([[folder, 0]]);
  for (const { folder: from, date, count } of groups) {
    const below = { date: `${date.slice(0, 4)}/${date}`, card: from, flat: '' }[organize];
    const parts = [folder, below].filter(Boolean).join('/').split('/');
    parts.forEach((_, at) => {
      const path = parts.slice(0, at + 1).join('/');
      if (path.length >= folder.length) counts.set(path, counts.get(path) ?? 0);
    });
    counts.set(parts.join('/'), (counts.get(parts.join('/')) ?? 0) + count);
  }
  return [...counts]
    .sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([path, count]) => ({
      path,
      count,
      new: path !== '' && !known.some((entry) => `${entry}/`.startsWith(`${path}/`))
    }));
}

function shotKey(path: string): string {
  return path.replace(/\.[^./]+$/, '').toLowerCase();
}

export class ImportMock {
  readonly imports: MockImport[];
  readonly bodies: { name: string; options: Record<string, unknown>; files: unknown[] }[] = [];
  chunks = 0;
  reads = 0;
  stuck: 'running' | 'cancelled' | null = null;
  found = true;
  layoutFails = false;
  libraries: ExternalLibrary[];
  answer: ((route: Route, position: number) => Promise<boolean>) | null = null;
  #opts: ImportMockOptions;

  constructor(opts: ImportMockOptions = {}) {
    this.#opts = opts;
    this.imports = [...(opts.past ?? [])];
    this.libraries = opts.libraries ?? [];
  }

  async install(page: Page | BrowserContext): Promise<void> {
    await page.addInitScript(() => Reflect.deleteProperty(window, 'showDirectoryPicker'));
    await page.route('**/api/imports**', (route) => this.#handle(route));
    await page.route('**/api/libraries/check', (route) =>
      route.fulfill(json({ listed: true, libraries: this.libraries }))
    );
    await page.route('**/api/folders/paths', (route) =>
      route.fulfill(json(this.#opts.folders ?? []))
    );
    await page.route('**/api/jobs', (route) => route.fulfill(json(this.#jobs())));
    await page.route('**/api/jobs/*', (route) => {
      const id = new URL(route.request().url()).pathname.split('/').at(-1);
      const job = this.#jobs().find((candidate) => candidate.id === id);
      return route.fulfill(job ? json({ job, items: this.#items(id!) }) : json({}, 404));
    });
  }

  #summary({ files, ...rest }: MockImport): Record<string, unknown> {
    const count = (state: string): number => files.filter((file) => file.state === state).length;
    return {
      ...rest,
      total: files.length,
      staged: count('staged'),
      sent: count('sent'),
      size: files.reduce((sum, file) => sum + file.size, 0),
      received: files.reduce((sum, file) => sum + file.received, 0),
      library_root: destinationOf(rest.options)?.root ?? null,
      waiting: destinationOf(rest.options) && !this.found ? count('sent') : 0
    };
  }

  #jobs() {
    return this.imports
      .filter((entry) => entry.job_id)
      .map((entry) => {
        const shots = new Set(entry.files.map((file) => file.shot));
        const open = new Set(
          entry.files.filter((file) => file.state === 'receiving').map((file) => file.shot)
        );
        return {
          id: entry.job_id,
          kind: 'import',
          status: this.stuck ?? (open.size === 0 ? 'completed' : 'running'),
          target: null,
          params: { import_id: entry.id },
          total: shots.size,
          completed: this.stuck ? 0 : shots.size - open.size,
          failed: 0,
          cancelled_at: null,
          created_at: NOW,
          updated_at: new Date().toISOString()
        };
      });
  }

  #items(job: string): unknown[] {
    const entry = this.imports.find((candidate) => candidate.job_id === job);
    const shots = new Map(entry?.files.map((file) => [file.shot, file]));
    return [...shots].map(([shot, file]) => ({
      id: `item-${shot}`,
      job_id: job,
      asset_id: String(shot),
      position: shot,
      variant: 0,
      status: file.state === 'sent' ? 'completed' : 'waiting',
      error: null,
      result:
        file.state === 'sent'
          ? { filename: file.path.split('/').at(-1), status: 'created', files: [], warnings: [] }
          : null
    }));
  }

  async #handle(route: Route): Promise<void> {
    const request = route.request();
    const url = new URL(request.url());
    const [id, action, position] = url.pathname.split('/').slice(3);
    const method = request.method();
    if (!id) {
      if (method === 'GET') {
        await route.fulfill(json(this.imports.map((entry) => this.#summary(entry))));
        return;
      }
      await route.fulfill(json(this.#create(request.postDataJSON()), 201));
      return;
    }
    if (id === 'server') {
      const { extensions = ['jpg', 'cr3', 'mp4'], room = null, cloudflare = false } = this.#opts;
      await route.fulfill(json({ extensions, room, cloudflare }));
      return;
    }
    if (id === 'layout') {
      if (this.layoutFails) {
        await route.fulfill(
          json({ code: 'upstream_timeout', message: 'Immich did not answer' }, 504)
        );
        return;
      }
      const { destination, groups } = request.postDataJSON() as {
        destination: Destination;
        groups: LayoutGroup[];
      };
      const known = (this.#opts.folders ?? []).map((path) =>
        path.slice(destination.root.length + 1)
      );
      const folders = layout(destination, groups, known);
      await route.fulfill(json({ folders, excluded_by: this.#opts.excludes ?? null }));
      return;
    }
    if (id === 'known') {
      const { files } = request.postDataJSON() as { files: { path: string }[] };
      const known = this.#opts.known ?? {};
      await route.fulfill(json(files.map(({ path }) => known[path.split('/').at(-1)!] ?? null)));
      return;
    }
    const entry = this.imports.find((candidate) => candidate.id === id);
    if (!entry) {
      await route.fulfill(json({ code: 'not_found', message: 'Not found' }, 404));
      return;
    }
    if (method === 'PUT') {
      this.chunks += 1;
      if (await this.answer?.(route, Number(position))) return;
      const file = entry.files[Number(position)]!;
      file.received += request.postDataBuffer()?.length ?? 0;
      if (file.received >= file.size) {
        if (this.stuck) file.state = 'staged';
        else this.#send(file);
      }
      await route.fulfill(json({ received: file.received }));
      return;
    }
    if (method === 'DELETE') {
      this.imports.splice(this.imports.indexOf(entry), 1);
      await route.fulfill({ status: 204, body: '' });
      return;
    }
    if (method === 'GET') this.reads += 1;
    if (action === 'resume' && !this.stuck) {
      entry.files.filter(({ state }) => state === 'staged').forEach((file) => this.#send(file));
    }
    if (action === 'finish') entry.finished_at = NOW;
    const files = entry.files.map((file) => ({
      ...file,
      asset_id: destinationOf(entry.options) && !this.found ? null : file.asset_id
    }));
    await route.fulfill(json({ ...this.#summary(entry), files }));
  }

  #send(file: MockFile): void {
    file.state = 'sent';
    file.added = true;
    file.asset_id = `asset-${file.position}`;
  }

  #create(body: {
    name: string;
    options: Record<string, unknown>;
    files: { path: string; size: number; modified_at: string; captured_at: string }[];
  }): unknown {
    this.bodies.push(body);
    const shots = [...new Set(body.files.map((file) => shotKey(file.path)))];
    const number = this.imports.length + 1;
    const entry: MockImport = {
      id: `import-${number}`,
      name: body.name,
      options: body.options,
      created_at: NOW,
      finished_at: null,
      job_id: `job-${number}`,
      paused: false,
      files: body.files.map((file, position) => ({
        position,
        shot: shots.indexOf(shotKey(file.path)) + 1,
        path: file.path,
        size: file.size,
        modified_at: file.modified_at,
        captured_at: file.captured_at,
        received: 0,
        state: 'receiving',
        asset_id: null,
        added: false
      }))
    };
    this.imports.push(entry);
    return { ...this.#summary(entry), files: entry.files };
  }
}

export async function chooseCard(page: Page, folder: string, button: string): Promise<void> {
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: button }).first().click();
  await (await chooser).setFiles(folder);
}
