import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  ApiError,
  ConflictError,
  NetworkError,
  isBackendDown,
  request,
  sendJson,
  url
} from './client';
import { toasts } from '#lib/stores/toasts.svelte.ts';

describe('isBackendDown', () => {
  it.each([0, 500, 502, 503, 504])('treats status %i as down', (status) => {
    expect(isBackendDown(new ApiError(status, 'unknown', 'Bad Gateway'))).toBe(true);
  });

  it.each([400, 401, 404, 409, 429])('treats status %i as up', (status) => {
    expect(isBackendDown(new ApiError(status, 'unknown', 'nope'))).toBe(false);
  });

  it.each([
    [502, 'upstream_unavailable'],
    [502, 'upstream_redirect'],
    [502, 'upstream_auth'],
    [504, 'upstream_timeout'],
    [500, 'internal']
  ])('treats status %i with code %s as up', (status, code) => {
    expect(isBackendDown(new ApiError(status, code, 'from backend'))).toBe(false);
  });

  it('treats a rejected fetch as down', () => {
    expect(isBackendDown(new NetworkError('failed to fetch'))).toBe(true);
  });

  it('ignores unrelated errors', () => {
    expect(isBackendDown(new ConflictError('conflict'))).toBe(false);
    expect(isBackendDown(new Error('boom'))).toBe(false);
    expect(isBackendDown(null)).toBe(false);
  });
});

describe('server error reporting', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    toasts.items = [];
  });

  it('never renders the server message and quotes the request id', async () => {
    vi.stubGlobal('fetch', async () =>
      Response.json(
        {
          code: 'internal',
          message: '/var/lib/immich-edit/data.db: no such column: foo',
          request_id: 'abc-123'
        },
        { status: 500 }
      )
    );

    await expect(request('/api/edits')).rejects.toBeInstanceOf(ApiError);

    const message = toasts.items.at(-1)?.message ?? '';
    expect(message).not.toContain('no such column');
    expect(message).toContain('abc-123');
  });

  it.each([
    ['upstream_unavailable', 'Immich server unavailable'],
    ['upstream_redirect', 'Cloudflare Access']
  ])('explains %s', async (code, expected) => {
    vi.stubGlobal('fetch', async () =>
      Response.json({ code, message: 'upstream' }, { status: 502 })
    );

    await expect(request('/api/edits')).rejects.toBeInstanceOf(ApiError);

    expect(toasts.items.at(-1)?.message).toContain(expected);
  });
});

describe('error messages', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  async function failure(response: Response): Promise<ApiError> {
    vi.stubGlobal('fetch', async () => response);
    const err: unknown = await request('/api/admin/models/ormbg', undefined, {
      silent: true
    }).catch((e: unknown) => e);
    if (!(err instanceof ApiError)) throw new Error('expected an ApiError');
    return err;
  }

  it('keeps the backend message', async () => {
    const err = await failure(
      Response.json({ code: 'bad_request', message: 'this model needs a GPU' }, { status: 400 })
    );
    expect(err.message).toBe('this model needs a GPU');
    expect(err.code).toBe('bad_request');
  });

  it('quotes a plain text rejection', async () => {
    const err = await failure(
      new Response('Failed to parse the request body as JSON', {
        status: 400,
        headers: { 'content-type': 'text/plain; charset=utf-8' }
      })
    );
    expect(err.message).toBe('Failed to parse the request body as JSON');
    expect(err.code).toBe('unknown');
  });

  it.each([
    [
      new Response('<html>proxy</html>', {
        status: 413,
        statusText: 'Payload Too Large',
        headers: { 'content-type': 'text/html' }
      })
    ],
    [new Response(null, { status: 413, statusText: 'Payload Too Large' })]
  ])('names the status when the body has no reason', async (response) => {
    expect((await failure(response)).message).toBe('HTTP 413 Payload Too Large');
  });

  it('names the bare status over HTTP/2', async () => {
    expect((await failure(new Response(null, { status: 400 }))).message).toBe('HTTP 400');
  });
});

describe('sendJson', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  async function sentRequest(body: unknown): Promise<Request> {
    const fetch = vi.fn(async (..._args: Parameters<typeof globalThis.fetch>) =>
      Response.json({ ok: true }, { status: 202 })
    );
    vi.stubGlobal('fetch', fetch);
    await sendJson('POST', '/api/admin/models/ormbg', body);
    const [input, init] = fetch.mock.calls[0] ?? [''];
    return new Request(new URL(String(input), 'http://localhost'), init);
  }

  it('sends no content type without a body', async () => {
    const sent = await sentRequest(undefined);

    expect(sent.headers.get('content-type')).toBeNull();
    expect(await sent.text()).toBe('');
  });

  it('sends a json body with its content type', async () => {
    const sent = await sentRequest({ accept_licence: true });

    expect(sent.headers.get('content-type')).toBe('application/json');
    expect(await sent.json()).toEqual({ accept_licence: true });
  });
});

describe('url', () => {
  it.each([
    ['../../etc/passwd', '/api/assets/..%2F..%2Fetc%2Fpasswd/edits'],
    ['a?b=c#d', '/api/assets/a%3Fb%3Dc%23d/edits'],
    ['spaced id', '/api/assets/spaced%20id/edits'],
    ['smør&ost', '/api/assets/sm%C3%B8r%26ost/edits'],
    [
      '0f0d4ae1-1111-4222-8333-444455556666',
      '/api/assets/0f0d4ae1-1111-4222-8333-444455556666/edits'
    ]
  ])('encodes %s into a single path segment', (id, expected) => {
    expect(url`/api/assets/${id}/edits`).toBe(expected);
  });

  it('leaves literal separators alone and encodes query values', () => {
    expect(url`/api/assets/${'a b'}/thumb?size=${'x&y'}`).toBe(
      '/api/assets/a%20b/thumb?size=x%26y'
    );
  });
});
