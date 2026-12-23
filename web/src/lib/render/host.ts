import type { Edits } from '#lib/types/edits.ts';
import { WorkerHost, type Port } from '#lib/utils/workerHost.ts';
import type {
  Call,
  GpuLimits,
  RenderInputs,
  RenderView,
  RenderedFrame,
  SourceInfo,
  Started,
  TickSample
} from './protocol';

function spawnWorker(): Port<Call> {
  return new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
}

export class RenderHost extends WorkerHost<Call> {
  private started: Started = {
    adapter: '',
    limits: { max_texture_dimension_2d: 0, max_buffer_size: 0 }
  };

  private constructor(port: Port<Call>) {
    super(port, 'renderer');
  }

  get adapter(): string {
    return this.started.adapter;
  }

  get limits(): GpuLimits {
    return this.started.limits;
  }

  static async start(spawn: () => Port<Call> = spawnWorker): Promise<RenderHost> {
    const host = new RenderHost(spawn());
    try {
      host.started = await host.call<Started>({ op: 'init' });
      return host;
    } catch (err) {
      host.dispose();
      throw err;
    }
  }

  inputs(edits: Edits, maxEdge: number): Promise<RenderInputs> {
    return this.call({ op: 'inputs', edits, maxEdge });
  }

  setSource(bytes: ArrayBuffer): Promise<SourceInfo> {
    return this.call({ op: 'setSource', bytes }, [bytes]);
  }

  setTile(bytes: ArrayBuffer): Promise<SourceInfo> {
    return this.call({ op: 'setTile', bytes }, [bytes]);
  }

  dropTile(): Promise<void> {
    return this.call({ op: 'dropTile' });
  }

  setRaster(id: string, width: number, height: number, bytes: ArrayBuffer): Promise<void> {
    return this.call({ op: 'setRaster', id, width, height, bytes }, [bytes]);
  }

  dropRaster(id: string): Promise<void> {
    return this.call({ op: 'dropRaster', id });
  }

  setLut(id: string, bytes: ArrayBuffer): Promise<void> {
    return this.call({ op: 'setLut', id, bytes }, [bytes]);
  }

  dropLut(id: string): Promise<void> {
    return this.call({ op: 'dropLut', id });
  }

  setDcp(bytes: ArrayBuffer | null): Promise<void> {
    return this.call({ op: 'setDcp', bytes }, bytes ? [bytes] : []);
  }

  render(edits: Edits, view: RenderView): Promise<RenderedFrame> {
    return this.call({ op: 'render', edits, view });
  }

  benchmark(edge: number): Promise<TickSample> {
    return this.call({ op: 'benchmark', edge });
  }
}
