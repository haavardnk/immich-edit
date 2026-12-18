import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError, sendJson } from '#lib/api/client.ts';
import { writeTag } from './tagBatch';

vi.mock('#lib/api/client.ts', async (importOriginal) => ({
  ...(await importOriginal<typeof import('#lib/api/client.ts')>()),
  sendJson: vi.fn()
}));

const send = vi.mocked(sendJson);

function answer(results: { id: string; success: boolean; error?: string }[]): void {
  send.mockResolvedValueOnce(results);
}

beforeEach(() => {
  send.mockReset();
});

describe('tag writes', () => {
  it('sends one request per tag for writes made together', async () => {
    answer([
      { id: 'a', success: true },
      { id: 'b', success: true }
    ]);
    answer([{ id: 'a', success: true }]);

    await Promise.all([
      writeTag('t1', 'a', true),
      writeTag('t1', 'b', true),
      writeTag('t2', 'a', false)
    ]);

    expect(send.mock.calls).toEqual([
      ['PUT', '/api/tags/t1/assets', { ids: ['a', 'b'] }],
      ['DELETE', '/api/tags/t2/assets', { ids: ['a'] }]
    ]);
  });

  it('fails only the photos Immich refused', async () => {
    answer([
      { id: 'a', success: true },
      { id: 'b', success: false, error: 'no permission' }
    ]);

    const [kept, refused] = await Promise.allSettled([
      writeTag('t1', 'a', true),
      writeTag('t1', 'b', true)
    ]);

    expect(kept.status).toBe('fulfilled');
    if (refused.status !== 'rejected') throw new Error('b should fail');
    expect(refused.reason).toBeInstanceOf(ApiError);
    expect((refused.reason as ApiError).message).toBe('Immich refused the request: no permission');
  });

  it('fails every photo in the request when it fails', async () => {
    send.mockRejectedValueOnce(new Error('offline'));

    const results = await Promise.allSettled([
      writeTag('t1', 'a', true),
      writeTag('t1', 'b', true)
    ]);

    expect(results.map((result) => result.status)).toEqual(['rejected', 'rejected']);
  });

  it('starts a new request for writes after the last one was sent', async () => {
    answer([{ id: 'a', success: true }]);
    answer([{ id: 'b', success: true }]);

    await writeTag('t1', 'a', true);
    await writeTag('t1', 'b', true);

    expect(send).toHaveBeenCalledTimes(2);
  });

  it('sends a large selection in turn, at most 1000 photos a request', async () => {
    let inFlight = 0;
    let most = 0;
    send.mockImplementation(async (_method, _path, body) => {
      inFlight += 1;
      most = Math.max(most, inFlight);
      await Promise.resolve();
      inFlight -= 1;
      return (body as { ids: string[] }).ids.map((id) => ({ id, success: true }));
    });
    const ids = Array.from({ length: 2500 }, (_, index) => `p${index}`);

    await Promise.all(ids.map((id) => writeTag('t1', id, true)));

    expect(send.mock.calls.map(([, , body]) => (body as { ids: string[] }).ids.length)).toEqual([
      1000, 1000, 500
    ]);
    expect(most).toBe(1);
  });

  it('settles every photo when the answer is not a list', async () => {
    send.mockResolvedValueOnce({ error: 'proxy' });

    const results = await Promise.allSettled([writeTag('t1', 'a', true)]);

    expect(results.map((result) => result.status)).toEqual(['rejected']);
  });
});
