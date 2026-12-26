export interface Source {
  size: number;
  read(offset: number, length: number): Promise<DataView>;
}

const WINDOW = 64 * 1024;
const READ_LIMIT = 4 * 1024 * 1024;
const READ_COST = 256;

export function blobSource(blob: Blob): Source {
  return {
    size: blob.size,
    read: async (offset, length) =>
      new DataView(await blob.slice(offset, offset + length).arrayBuffer())
  };
}

export function windowed(file: Source): Source {
  const windows: { offset: number; view: DataView }[] = [];
  let left = READ_LIMIT;
  return {
    size: file.size,
    async read(offset, length) {
      const seen = windows.find(
        (w) => offset >= w.offset && offset + length <= w.offset + w.view.byteLength
      );
      const span = seen
        ? length + READ_COST
        : Math.min(Math.max(length, WINDOW), file.size - offset);
      if (offset < 0 || length > span || span > left) throw new RangeError('unreadable range');
      left -= span;
      if (seen) return part(seen.view, offset - seen.offset, length);
      const view = await file.read(offset, span);
      windows.push({ offset, view });
      return part(view, 0, length);
    }
  };
}

export function part(view: DataView, offset: number, length: number): DataView {
  return new DataView(view.buffer, view.byteOffset + offset, length);
}

export function text(view: DataView): string {
  return new TextDecoder('latin1').decode(view).replace(/\0.*$/s, '');
}

export async function lenient<T>(work: Promise<T>): Promise<T | undefined> {
  try {
    return await work;
  } catch (err) {
    if (err instanceof RangeError) return undefined;
    throw err;
  }
}
