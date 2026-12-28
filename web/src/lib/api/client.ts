import { toasts } from '#lib/stores/toasts.svelte.ts';
import type { FrameHdr } from '#lib/types/preview.ts';
import { FRAME_HDR_HEADER, parseFrameHdr } from './frameHdr';
import { parseServerTiming, type ServerTiming } from './serverTiming';

export class ApiError extends Error {
  status: number;
  code: string;
  requestId?: string;
  body?: unknown;
  constructor(status: number, code: string, message: string, requestId?: string, body?: unknown) {
    super(message);
    this.status = status;
    this.code = code;
    this.requestId = requestId;
    this.body = body;
  }
}

export class ConflictError<T = unknown> extends Error {
  current?: T;
  constructor(message: string, current?: T) {
    super(message);
    this.current = current;
  }
}

export class NetworkError extends Error {
  constructor(message: string) {
    super(message);
  }
}

const GATEWAY_STATUSES = new Set([0, 500, 502, 503, 504]);

export function isBackendDown(err: unknown): boolean {
  if (err instanceof NetworkError) return true;
  return err instanceof ApiError && err.code === 'unknown' && GATEWAY_STATUSES.has(err.status);
}

const IMMICH_DOWN_CODES = new Set(['upstream_unavailable', 'upstream_timeout']);

export function isImmichDown(err: unknown): boolean {
  return err instanceof ApiError && IMMICH_DOWN_CODES.has(err.code);
}

let stay: () => boolean = () => false;

export function stayWhile(busy: () => boolean): void {
  stay = busy;
}

function redirectToLogin(): void {
  if (typeof window === 'undefined' || stay()) return;
  if (window.location.pathname === '/login') return;
  const next = encodeURIComponent(window.location.pathname + window.location.search);
  window.location.replace(`/login?next=${next}`);
}

const PLAIN_REASON_LIMIT = 300;

async function readErrorBody(resp: Response): Promise<{ json: unknown; text: string }> {
  const text = await resp.text().catch(() => '');
  try {
    return { json: JSON.parse(text) as unknown, text: '' };
  } catch {
    return { json: undefined, text };
  }
}

function plainReason(resp: Response, text: string): string | undefined {
  const isPlain = resp.headers.get('content-type')?.startsWith('text/plain') ?? false;
  const reason = text.trim();
  if (!isPlain || !reason || reason.length > PLAIN_REASON_LIMIT) return undefined;
  return reason;
}

function statusMessage(resp: Response): string {
  return resp.statusText ? `HTTP ${resp.status} ${resp.statusText}` : `HTTP ${resp.status}`;
}

async function parseError(resp: Response): Promise<ApiError> {
  const { json: body, text } = await readErrorBody(resp);
  const b = body as { code?: unknown; message?: unknown; request_id?: unknown } | null | undefined;
  const code = typeof b?.code === 'string' ? b.code : 'unknown';
  const message =
    typeof b?.message === 'string' ? b.message : (plainReason(resp, text) ?? statusMessage(resp));
  const requestId = typeof b?.request_id === 'string' ? b.request_id : undefined;
  return new ApiError(resp.status, code, message, requestId, body);
}

function reportError(err: unknown): void {
  if (err instanceof ApiError) {
    if (err.status === 401 && err.code === 'unauthorized') {
      redirectToLogin();
      return;
    }
    if (err.code === 'upstream_unavailable') {
      toasts.push(
        'error',
        'Immich server unavailable. Check the server URL and that Immich is running.'
      );
    } else if (err.code === 'upstream_redirect') {
      toasts.push(
        'error',
        'Immich redirected the request. An access proxy such as Cloudflare Access may need a service token.'
      );
    } else if (err.code === 'upstream_auth') {
      toasts.push('error', 'Immich rejected your session. Sign out and sign back in.');
    } else if (err.code === 'upstream_timeout') {
      toasts.push('warn', 'Immich request timed out.');
    } else if (err.status >= 500) {
      const reference = err.requestId ? ` Reference ${err.requestId}.` : '';
      toasts.push('error', `Server error. Check the immich-edit logs for details.${reference}`);
    }
    return;
  }
  if (err instanceof NetworkError) {
    toasts.push('error', 'Backend unreachable. Is immich-edit running?');
  }
}

async function safeFetch(
  input: RequestInfo,
  init?: RequestInit,
  silent = false
): Promise<Response> {
  try {
    return await fetch(input, { credentials: 'same-origin', ...init });
  } catch (err) {
    if (err instanceof DOMException && err.name === 'AbortError') throw err;
    const netErr = new NetworkError(err instanceof Error ? err.message : 'network error');
    if (!silent) reportError(netErr);
    throw netErr;
  }
}

export function url(strings: TemplateStringsArray, ...values: unknown[]): string {
  return strings.reduce(
    (acc, part, i) => acc + (i > 0 ? encodeURIComponent(String(values[i - 1])) : '') + part,
    ''
  );
}

export async function request(
  path: string,
  init?: RequestInit,
  opts?: { silent?: boolean }
): Promise<Response> {
  const resp = await safeFetch(path, init, opts?.silent);
  if (!resp.ok) {
    const err = await parseError(resp);
    if (!opts?.silent) reportError(err);
    throw err;
  }
  return resp;
}

export async function getJson<T>(
  path: string,
  init?: RequestInit,
  opts?: { silent?: boolean }
): Promise<T> {
  const resp = await request(path, init, opts);
  return (await resp.json()) as T;
}

export async function sendJson<T>(
  method: 'POST' | 'PUT' | 'PATCH' | 'DELETE',
  path: string,
  body: unknown,
  init?: RequestInit,
  opts?: { silent?: boolean }
): Promise<T> {
  const hasBody = body !== undefined;
  const resp = await request(
    path,
    {
      ...init,
      method,
      headers: {
        ...(hasBody ? { 'content-type': 'application/json' } : {}),
        ...(init?.headers ?? {})
      },
      body: hasBody ? JSON.stringify(body) : undefined
    },
    opts
  );
  if (resp.status === 204) return undefined as T;
  return (await resp.json()) as T;
}

export async function sendBytes<T>(path: string, bytes: Uint8Array): Promise<T> {
  const body = bytes.buffer.slice(
    bytes.byteOffset,
    bytes.byteOffset + bytes.byteLength
  ) as ArrayBuffer;
  const resp = await request(path, {
    method: 'POST',
    headers: { 'content-type': 'application/octet-stream' },
    body
  });
  return (await resp.json()) as T;
}

export type PreviewBlob = {
  blob: Blob;
  metaId: string | null;
  timing: ServerTiming | null;
  hdr: FrameHdr | null;
};

export async function postForBlob(
  path: string,
  body: unknown,
  signal?: AbortSignal
): Promise<PreviewBlob> {
  const resp = await request(path, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
    signal
  });
  const metaId = resp.headers.get('x-preview-meta-id');
  const started = performance.now();
  const blob = await resp.blob();
  const timing = parseServerTiming(resp.headers.get('server-timing'), performance.now() - started);
  const hdr = parseFrameHdr(resp.headers.get(FRAME_HDR_HEADER));
  return { blob, metaId, timing, hdr };
}
