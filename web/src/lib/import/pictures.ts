import { readers } from '#lib/import/readers.ts';
import type { Preview } from '#lib/import/reader/shot.ts';
import type { ImportItem } from '#lib/import/shots.ts';

const TILE_EDGE = 640;
const TILE_LIMIT = 600;
const DECODES = 6;
const FRAME_AT_SECONDS = 0.5;
const FRAME_WAIT_MS = 5000;

function sameShape(a: Preview, b: Preview): boolean {
  return Math.abs(a.width / a.height / (b.width / b.height) - 1) < 0.03;
}

export function previewFor(previews: readonly Preview[], edge: number): Preview | null {
  const largest = previews.at(-1);
  if (!largest) return null;
  const fits = previews.filter(
    (preview) => sameShape(preview, largest) && Math.max(preview.width, preview.height) >= edge
  );
  return fits[0] ?? largest;
}

function turned(
  source: CanvasImageSource,
  width: number,
  height: number,
  orientation: number,
  edge: number
): Promise<Blob> {
  const scale = Math.min(1, edge / Math.max(width, height));
  const w = Math.round(width * scale);
  const h = Math.round(height * scale);
  const sideways = orientation > 4;
  const canvas = new OffscreenCanvas(sideways ? h : w, sideways ? w : h);
  const context = canvas.getContext('2d');
  if (!context) throw new Error('no canvas');
  const turns: Record<number, [number, number, number, number, number, number]> = {
    2: [-1, 0, 0, 1, w, 0],
    3: [-1, 0, 0, -1, w, h],
    4: [1, 0, 0, -1, 0, h],
    5: [0, 1, 1, 0, 0, 0],
    6: [0, 1, -1, 0, h, 0],
    7: [0, -1, -1, 0, h, w],
    8: [0, -1, 1, 0, 0, w]
  };
  const turn = turns[orientation];
  if (turn) context.setTransform(...turn);
  context.drawImage(source, 0, 0, w, h);
  return canvas.convertToBlob({ type: 'image/jpeg', quality: 0.85 });
}

async function picture(item: ImportItem, edge: number): Promise<Blob> {
  if (item.video) return videoFrame(item.look.file, edge);
  const { file } = item.look;
  const read = item.previews ? item : await readers.shot(file);
  const preview = previewFor(read.previews ?? [], edge);
  if (!preview) {
    const bitmap = await createImageBitmap(file);
    return turned(bitmap, bitmap.width, bitmap.height, 1, edge).finally(() => bitmap.close());
  }
  const blob = file.slice(preview.offset, preview.offset + preview.length, 'image/jpeg');
  const orientation = preview.turned ? 1 : read.orientation;
  if (edge === Infinity && orientation === 1) return blob;
  const bitmap = await createImageBitmap(blob);
  return turned(bitmap, bitmap.width, bitmap.height, orientation, edge).finally(() =>
    bitmap.close()
  );
}

async function videoFrame(file: File, edge: number): Promise<Blob> {
  const video = document.createElement('video');
  const src = URL.createObjectURL(file);
  try {
    await new Promise<void>((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('no frame')), FRAME_WAIT_MS);
      video.onseeked = () => {
        clearTimeout(timer);
        resolve();
      };
      video.onerror = () => {
        clearTimeout(timer);
        reject(new Error('unsupported video'));
      };
      video.muted = true;
      video.preload = 'auto';
      video.src = src;
      video.currentTime = FRAME_AT_SECONDS;
    });
    return await turned(video, video.videoWidth, video.videoHeight, 1, edge);
  } finally {
    video.removeAttribute('src');
    video.load();
    URL.revokeObjectURL(src);
  }
}

interface Job {
  item: ImportItem;
  resolve: (src: string | null) => void;
  wanted: () => boolean;
}

class Pictures {
  #tiles = new Map<File, string>();
  #waiting: Job[] = [];
  #running = 0;

  held(item: ImportItem): string | null {
    return this.#tiles.get(item.look.file) ?? null;
  }

  tile(item: ImportItem, wanted: () => boolean): Promise<string | null> {
    const held = this.held(item);
    if (held) return Promise.resolve(held);
    return new Promise((resolve) => {
      this.#waiting.push({ item, resolve, wanted });
      this.#next();
    });
  }

  async large(item: ImportItem): Promise<string | null> {
    if (item.video) return URL.createObjectURL(item.look.file);
    return picture(item, Infinity).then(
      (blob) => URL.createObjectURL(blob),
      () => null
    );
  }

  clear(): void {
    for (const src of this.#tiles.values()) URL.revokeObjectURL(src);
    this.#tiles.clear();
  }

  #next(): void {
    while (this.#running < DECODES) {
      const job = this.#waiting.pop();
      if (!job) return;
      if (!job.wanted()) {
        job.resolve(null);
        continue;
      }
      this.#running += 1;
      void this.#make(job).finally(() => {
        this.#running -= 1;
        this.#next();
      });
    }
  }

  async #make({ item, resolve }: Job): Promise<void> {
    const src = await picture(item, TILE_EDGE).then(
      (blob) => URL.createObjectURL(blob),
      () => null
    );
    if (src) this.#keep(item.look.file, src);
    resolve(src);
  }

  #keep(file: File, src: string): void {
    const old = this.#tiles.get(file);
    if (old) URL.revokeObjectURL(old);
    this.#tiles.set(file, src);
    const [first] = this.#tiles;
    if (this.#tiles.size <= TILE_LIMIT || !first) return;
    URL.revokeObjectURL(first[1]);
    this.#tiles.delete(first[0]);
  }
}

export const pictures = new Pictures();
