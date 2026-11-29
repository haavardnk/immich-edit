import type { Request, Route } from '@playwright/test';
import type { MockAssetSummary } from './helpers';

type Fulfil = Parameters<Route['fulfill']>[0];

const JOB_ID = 'job-replace';
const STAMP = '2024-01-01T00:00:00Z';

function body(data: unknown): Fulfil {
  return { status: 200, contentType: 'application/json', body: JSON.stringify(data) };
}

export function replacementId(id: string): string {
  return `${id.slice(0, 24)}ffff${id.slice(28)}`;
}

export function replacementName(name: string): string {
  return name.replace(/\.[^.]+$/, '.jpg');
}

interface PostedJob {
  kind?: string;
  asset_ids?: string[];
  params?: Record<string, unknown>;
}

export class ReplacingUploads {
  readonly #assets: MockAssetSummary[];
  readonly #trashed: Set<string>;
  #job: Record<string, unknown> | null = null;
  #items: Record<string, unknown>[] = [];

  constructor(assets: MockAssetSummary[], trashed: Set<string>) {
    this.#assets = assets;
    this.#trashed = trashed;
  }

  #replace(id: string): Record<string, unknown> {
    const source = id.split('_')[0] ?? id;
    const at = this.#assets.findIndex((asset) => asset.id === source);
    const original = this.#assets[at];
    if (!original) throw new Error(`no mock asset ${source}`);
    const filename = replacementName(original.originalFileName);
    this.#assets.splice(at + 1, 0, {
      ...structuredClone(original),
      id: replacementId(source),
      originalFileName: filename,
      checksum: `${original.checksum}-replaced`
    });
    this.#trashed.add(source);
    return {
      asset_id: replacementId(source),
      filename,
      status: 'created',
      warnings: [],
      original_trashed: true
    };
  }

  #finished(): Record<string, unknown> {
    const total = this.#items.length;
    return { ...this.#job, status: 'completed', completed: total };
  }

  #startJob(posted: PostedJob): Record<string, unknown> {
    const ids = posted.asset_ids ?? [];
    this.#items = ids.map((id, position) => ({
      id: `item-${position}`,
      job_id: JOB_ID,
      asset_id: id,
      position,
      variant: 0,
      status: 'completed',
      error: null,
      result: this.#replace(id),
      idempotency_key: null,
      attempts: 1,
      created_at: STAMP,
      updated_at: STAMP
    }));
    this.#job = {
      id: JOB_ID,
      kind: posted.kind,
      status: 'pending',
      target: {},
      params: posted.params,
      total: ids.length,
      completed: 0,
      failed: 0,
      cancelled_at: null,
      created_at: STAMP,
      updated_at: STAMP
    };
    return this.#job;
  }

  async handle(route: Route, req: Request, path: string, method: string): Promise<boolean> {
    const upload = path.match(/^\/api\/assets\/([^/]+)\/export\/immich$/);
    if (upload && method === 'POST') {
      const posted = req.postDataJSON() as { replace_original?: boolean };
      if (!posted.replace_original) return false;
      await route.fulfill(body(this.#replace(upload[1] ?? '')));
      return true;
    }
    if (path === '/api/jobs' && method === 'POST') {
      const posted = req.postDataJSON() as PostedJob;
      if (posted.kind !== 'export_immich' || posted.params?.replace_original !== true) return false;
      await route.fulfill(body(this.#startJob(posted)));
      return true;
    }
    if (!this.#job) return false;
    if (path === `/api/jobs/${JOB_ID}/events`) {
      await route.fulfill({
        status: 200,
        contentType: 'text/event-stream',
        body: `event: job\ndata: ${JSON.stringify(this.#finished())}\n\n`
      });
      return true;
    }
    if (path === `/api/jobs/${JOB_ID}`) {
      await route.fulfill(body({ job: this.#finished(), items: this.#items }));
      return true;
    }
    if (path === '/api/jobs' && method === 'GET') {
      await route.fulfill(body([this.#finished()]));
      return true;
    }
    return false;
  }
}
