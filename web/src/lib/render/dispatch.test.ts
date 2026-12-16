import { describe, expect, it, vi } from 'vitest';
import { createDispatcher, type Renderer, type Wasm } from './dispatch';
import type { PixelFrame } from './framePixels';

const bitmap = { close: () => {} } as unknown as ImageBitmap;
const pixels = new Uint8Array(4 * 2 * 4);
const made: PixelFrame[] = [];
const makeBitmap = async (frame: PixelFrame): Promise<ImageBitmap> => {
  made.push(frame);
  return bitmap;
};

function fakeRenderer(): Renderer & { calls: string[] } {
  const calls: string[] = [];
  return {
    calls,
    adapter: () => 'fake adapter',
    limits: () => ({ max_texture_dimension_2d: 8192, max_buffer_size: 1 << 30 }),
    set_synthetic_source: (edge) => void calls.push(`synthetic:${edge}`),
    drop_source: () => void calls.push('drop-source'),
    set_source: (bytes) => {
      calls.push(`source:${bytes.length}`);
      return { width: 4, height: 2 };
    },
    set_tile: (bytes) => {
      calls.push(`tile:${bytes.length}`);
      return { width: 2, height: 1 };
    },
    drop_tile: () => void calls.push('drop-tile'),
    set_raster: (id, width, height, bytes) =>
      void calls.push(`raster:${id}:${width}x${height}:${bytes.length}`),
    drop_raster: (id) => void calls.push(`drop-raster:${id}`),
    set_lut: (id, bytes) => void calls.push(`lut:${id}:${bytes.length}`),
    drop_lut: (id) => void calls.push(`drop-lut:${id}`),
    set_dcp: (bytes) => void calls.push(`dcp:${bytes ? bytes.length : 'none'}`),
    render: async (edits, view) => {
      calls.push(`render-start:${view}`);
      await new Promise((resolve) => setTimeout(resolve, 5));
      calls.push(`render-end:${edits}`);
      return { pixels, color_space: 'display-p3', width: 4, height: 2 };
    }
  };
}

function wasmOf(renderer: Renderer): Wasm {
  return { renderer, inputs: (edits, maxEdge) => `${edits}@${maxEdge}` };
}

describe('render dispatcher', () => {
  it('refuses calls before the renderer exists', async () => {
    const dispatch = createDispatcher(async () => wasmOf(fakeRenderer()), makeBitmap);
    await expect(dispatch({ op: 'dropLut', id: 'x' })).rejects.toThrow('not been initialised');
  });

  it('maps every call onto the wasm renderer', async () => {
    const renderer = fakeRenderer();
    const load = vi.fn(async () => wasmOf(renderer));
    const dispatch = createDispatcher(load, makeBitmap);

    expect(await dispatch({ op: 'init' })).toEqual({
      value: {
        adapter: 'fake adapter',
        limits: { max_texture_dimension_2d: 8192, max_buffer_size: 1 << 30 }
      },
      transfer: []
    });
    expect(load).toHaveBeenCalledOnce();
    expect((await dispatch({ op: 'setSource', bytes: new ArrayBuffer(6) })).value).toEqual({
      width: 4,
      height: 2
    });
    await dispatch({ op: 'setRaster', id: 'r', width: 2, height: 1, bytes: new ArrayBuffer(2) });
    await dispatch({ op: 'setTile', bytes: new ArrayBuffer(4) });
    await dispatch({ op: 'dropTile' });
    await dispatch({ op: 'dropRaster', id: 'r' });
    await dispatch({ op: 'setLut', id: 'l', bytes: new ArrayBuffer(3) });
    await dispatch({ op: 'dropLut', id: 'l' });
    await dispatch({ op: 'setDcp', bytes: new ArrayBuffer(5) });
    await dispatch({ op: 'setDcp', bytes: null });
    const bench = await dispatch({ op: 'benchmark', edge: 1600 });

    expect(bench).toEqual({ value: { ms: expect.any(Number), pixels: 8 }, transfer: [] });
    expect(renderer.calls.filter((c) => !c.startsWith('render-'))).toEqual([
      'source:6',
      'raster:r:2x1:2',
      'tile:4',
      'drop-tile',
      'drop-raster:r',
      'lut:l:3',
      'drop-lut:l',
      'dcp:5',
      'dcp:none',
      'synthetic:1600',
      'drop-source'
    ]);
  });

  it('runs calls one at a time so a render never overlaps another', async () => {
    const renderer = fakeRenderer();
    const dispatch = createDispatcher(async () => wasmOf(renderer), makeBitmap);
    await dispatch({ op: 'init' });
    made.length = 0;

    const view = { max_edge: 64 };
    const [first] = await Promise.all([
      dispatch({ op: 'render', edits: {} as never, view }),
      dispatch({ op: 'setSource', bytes: new ArrayBuffer(1) }),
      dispatch({ op: 'render', edits: {} as never, view })
    ]);

    expect(first.transfer).toEqual([bitmap]);
    expect(first.value).toEqual({ bitmap, width: 4, height: 2 });
    expect(made[0]).toEqual({ pixels, color_space: 'display-p3', width: 4, height: 2 });
    expect(renderer.calls).toEqual([
      'render-start:{"max_edge":64}',
      'render-end:{}',
      'source:1',
      'render-start:{"max_edge":64}',
      'render-end:{}'
    ]);
  });

  it('answers input queries without waiting behind a render', async () => {
    const renderer = fakeRenderer();
    const dispatch = createDispatcher(async () => wasmOf(renderer), makeBitmap);
    await dispatch({ op: 'init' });

    const render = dispatch({ op: 'render', edits: {} as never, view: { max_edge: 64 } });
    const key = await dispatch({ op: 'inputs', edits: {} as never, maxEdge: 64 });

    expect(key.value).toBe('{}@64');
    expect(renderer.calls).toEqual(['render-start:{"max_edge":64}']);
    await render;
  });

  it('keeps serving after a call fails', async () => {
    const renderer = fakeRenderer();
    renderer.set_lut = () => {
      throw new Error('bad cube');
    };
    const dispatch = createDispatcher(async () => wasmOf(renderer), makeBitmap);
    await dispatch({ op: 'init' });

    await expect(dispatch({ op: 'setLut', id: 'l', bytes: new ArrayBuffer(1) })).rejects.toThrow(
      'bad cube'
    );
    await dispatch({ op: 'dropLut', id: 'l' });
    expect(renderer.calls).toEqual(['drop-lut:l']);
  });

  it('hands an hdr frame over as a jpeg blob without a bitmap', async () => {
    const renderer = fakeRenderer();
    const jpeg = new Uint8Array([0xff, 0xd8, 0xff, 0xd9]);
    renderer.render = async () => ({ jpeg, color_space: 'srgb', width: 4, height: 2 });
    const dispatch = createDispatcher(async () => wasmOf(renderer), makeBitmap);
    await dispatch({ op: 'init' });
    made.length = 0;

    const out = await dispatch({ op: 'render', edits: {} as never, view: { max_edge: 64 } });
    const value = out.value as { jpeg: Blob; bitmap?: ImageBitmap; width: number };

    expect(made).toEqual([]);
    expect(out.transfer).toEqual([]);
    expect(value.bitmap).toBeUndefined();
    expect(value.width).toBe(4);
    expect(value.jpeg.type).toBe('image/jpeg');
    expect(new Uint8Array(await value.jpeg.arrayBuffer())).toEqual(jpeg);
  });
});
