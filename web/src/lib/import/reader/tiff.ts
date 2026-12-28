import type { Span } from './shot.ts';
import { text, type Source } from './source.ts';

interface Entry {
  type: number;
  count: number;
  at: number;
}

const TYPE_SIZES = [1, 1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8, 4];
const MAX_ENTRIES = 1024;

export class Tiff {
  readonly src: Source;
  readonly base: number;
  readonly little: boolean;

  constructor(src: Source, base: number, little: boolean) {
    this.src = src;
    this.base = base;
    this.little = little;
  }

  static async open(src: Source, base: number): Promise<{ tiff: Tiff; first: number }> {
    const head = await src.read(base, 8);
    const order = head.getUint16(0);
    if (order !== 0x4949 && order !== 0x4d4d) throw new RangeError('no TIFF header');
    const little = order === 0x4949;
    return { tiff: new Tiff(src, base, little), first: head.getUint32(4, little) };
  }

  async ifd(offset: number): Promise<Ifd> {
    const { src, base, little } = this;
    const count = (await src.read(base + offset, 2)).getUint16(0, little);
    if (!offset || count > MAX_ENTRIES) throw new RangeError('no image directory');
    const view = await src.read(base + offset + 2, count * 12 + 4);
    const entries = new Map<number, Entry>();
    for (let at = 0; at < count * 12; at += 12) {
      const type = view.getUint16(at + 2, little);
      const length = view.getUint32(at + 4, little);
      const inline = typeSize(type) * length <= 4;
      entries.set(view.getUint16(at, little), {
        type,
        count: length,
        at: inline ? offset + at + 10 : view.getUint32(at + 8, little)
      });
    }
    return new Ifd(this, entries, view.getUint32(count * 12, little));
  }
}

function typeSize(type: number): number {
  return TYPE_SIZES[type] ?? 1;
}

export class Ifd {
  readonly next: number;
  private readonly tiff: Tiff;
  private readonly entries: Map<number, Entry>;

  constructor(tiff: Tiff, entries: Map<number, Entry>, next: number) {
    this.tiff = tiff;
    this.entries = entries;
    this.next = next;
  }

  async numbers(tag: number, limit = Infinity): Promise<number[]> {
    const entry = this.entries.get(tag);
    if (!entry) return [];
    const size = typeSize(entry.type);
    const count = Math.min(entry.count, limit);
    const view = await this.raw(entry, size * count);
    return Array.from({ length: count }, (_, i) => {
      if (size === 2) return view.getUint16(i * 2, this.tiff.little);
      return size === 4 ? view.getUint32(i * 4, this.tiff.little) : view.getUint8(i * size);
    });
  }

  async number(tag: number): Promise<number> {
    return (await this.numbers(tag, 1))[0] ?? 0;
  }

  async rational(tag: number): Promise<number | null> {
    const entry = this.entries.get(tag);
    if (!entry || entry.type !== 5) return null;
    const view = await this.raw(entry, 8);
    const bottom = view.getUint32(4, this.tiff.little);
    return bottom ? view.getUint32(0, this.tiff.little) / bottom : null;
  }

  async text(tag: number): Promise<string> {
    const entry = this.entries.get(tag);
    return entry ? text(await this.raw(entry, entry.count)) : '';
  }

  async spans(offsetTag: number, lengthTag: number): Promise<Span[]> {
    const [offset, ...tiles] = await this.numbers(offsetTag);
    const length = await this.number(lengthTag);
    return offset && length && !tiles.length ? [{ offset: this.tiff.base + offset, length }] : [];
  }

  block(tag: number): Span[] {
    const entry = this.entries.get(tag);
    return entry ? [{ offset: this.tiff.base + entry.at, length: entry.count }] : [];
  }

  private raw(entry: Entry, length: number): Promise<DataView> {
    return this.tiff.src.read(this.tiff.base + entry.at, length);
  }
}
