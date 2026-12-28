import { WorkerHost, type Port } from '#lib/utils/workerHost.ts';
import type { ReadShot } from './shot.ts';

export interface ReaderCall {
  op: 'shot' | 'sha1';
  blob: Blob;
}

function spawnWorker(): Port<ReaderCall> {
  return new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
}

export class ReaderHost extends WorkerHost<ReaderCall> {
  constructor(port: Port<ReaderCall> = spawnWorker()) {
    super(port, 'reader');
  }

  shot(blob: Blob): Promise<ReadShot> {
    return this.call({ op: 'shot', blob });
  }

  sha1(blob: Blob): Promise<string> {
    return this.call({ op: 'sha1', blob });
  }
}
