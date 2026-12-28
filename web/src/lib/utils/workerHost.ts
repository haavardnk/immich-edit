import { errorMessage } from './errors.ts';

export interface Request<C> {
  id: number;
  call: C;
}

export type Reply =
  { id: number; ok: true; value: unknown } | { id: number; ok: false; error: string };

export interface Outcome {
  value: unknown;
  transfer: Transferable[];
}

export interface PortEvents {
  message: MessageEvent<Reply>;
  error: ErrorEvent;
}

export interface Port<C> {
  postMessage(message: Request<C>, transfer: Transferable[]): void;
  addEventListener<K extends keyof PortEvents>(
    type: K,
    listener: (event: PortEvents[K]) => void
  ): void;
  terminate(): void;
}

export abstract class WorkerHost<C> {
  private readonly port: Port<C>;
  private readonly pending = new Map<
    number,
    { resolve: (v: unknown) => void; reject: (e: Error) => void }
  >();
  private readonly name: string;
  private nextId = 0;
  private failure: Error | null = null;

  constructor(port: Port<C>, name: string) {
    this.port = port;
    this.name = name;
    port.addEventListener('message', ({ data }) => this.settle(data));
    port.addEventListener('error', (event) =>
      this.fail(new Error(event.message || `the ${name} crashed`))
    );
  }

  get broken(): boolean {
    return this.failure !== null;
  }

  protected call<T>(call: C, transfer: Transferable[] = []): Promise<T> {
    if (this.failure) return Promise.reject(this.failure);
    const id = this.nextId++;
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve: resolve as (v: unknown) => void, reject });
      this.port.postMessage({ id, call }, transfer);
    });
  }

  dispose(): void {
    this.port.terminate();
    this.fail(new Error(`the ${this.name} was disposed`));
  }

  private fail(error: Error): void {
    this.failure = error;
    for (const { reject } of this.pending.values()) reject(error);
    this.pending.clear();
  }

  private settle(reply: Reply): void {
    const waiter = this.pending.get(reply.id);
    if (!waiter) return;
    this.pending.delete(reply.id);
    if (reply.ok) waiter.resolve(reply.value);
    else waiter.reject(new Error(reply.error));
  }
}

export function serveCalls<C>(run: (call: C) => Promise<Outcome>): void {
  self.onmessage = async ({ data }: MessageEvent<Request<C>>) => {
    try {
      const { value, transfer } = await run(data.call);
      self.postMessage({ id: data.id, ok: true, value } satisfies Reply, { transfer });
    } catch (err) {
      self.postMessage({ id: data.id, ok: false, error: errorMessage(err) } satisfies Reply);
    }
  };
}
