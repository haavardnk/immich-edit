import { ApiError, sendJson, url } from '#lib/api/client.ts';

const MAX_IDS = 1000;

interface TagAssetResult {
  id: string;
  success: boolean;
  error?: string;
}

interface Waiter {
  resolve: () => void;
  reject: (error: unknown) => void;
}

interface Batch {
  tagId: string;
  on: boolean;
  waiters: Map<string, Waiter[]>;
}

const open = new Map<string, Batch>();

export function writeTag(tagId: string, assetId: string, on: boolean): Promise<void> {
  const batch = openBatch(tagId, on);
  return new Promise((resolve, reject) => {
    batch.waiters.set(assetId, [...(batch.waiters.get(assetId) ?? []), { resolve, reject }]);
  });
}

function openBatch(tagId: string, on: boolean): Batch {
  const key = `${on}:${tagId}`;
  const current = open.get(key);
  if (current) return current;
  const batch: Batch = { tagId, on, waiters: new Map() };
  open.set(key, batch);
  setTimeout(() => {
    open.delete(key);
    void flush(batch);
  }, 0);
  return batch;
}

async function flush(batch: Batch): Promise<void> {
  const ids = [...batch.waiters.keys()];
  const chunks = Array.from({ length: Math.ceil(ids.length / MAX_IDS) }, (_, index) =>
    ids.slice(index * MAX_IDS, (index + 1) * MAX_IDS)
  );
  for (const chunk of chunks) await send(batch, chunk);
}

async function send(batch: Batch, ids: string[]): Promise<void> {
  let byId: Map<string, TagAssetResult>;
  try {
    const results = await sendJson<TagAssetResult[]>(
      batch.on ? 'PUT' : 'DELETE',
      url`/api/tags/${batch.tagId}/assets`,
      { ids }
    );
    byId = new Map(results.map((result) => [result.id, result]));
  } catch (error) {
    for (const id of ids) settle(batch, id, error);
    return;
  }
  for (const id of ids) {
    const result = byId.get(id);
    settle(batch, id, result?.success ? undefined : refusal(result?.error));
  }
}

function refusal(reason: string | undefined): ApiError {
  return new ApiError(
    422,
    'upstream_rejected',
    `Immich refused the request: ${reason ?? 'unknown'}`
  );
}

function settle(batch: Batch, id: string, error: unknown): void {
  for (const waiter of batch.waiters.get(id) ?? []) {
    if (error === undefined) waiter.resolve();
    else waiter.reject(error);
  }
}
