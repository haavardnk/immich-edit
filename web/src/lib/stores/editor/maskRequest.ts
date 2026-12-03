import { errorMessage } from '#lib/utils/errors.ts';

export interface MaskRequestCtx {
  maskGenerating: boolean;
  maskError: string | null;
  maskRetry: (() => Promise<unknown>) | null;
}

export type Current = () => boolean;

const sessions = new WeakMap<MaskRequestCtx, object>();

export function currentSession(ctx: MaskRequestCtx): Current {
  let session = sessions.get(ctx);
  if (!session) {
    session = {};
    sessions.set(ctx, session);
  }
  const own = session;
  return () => sessions.get(ctx) === own;
}

export function endMaskSession(ctx: MaskRequestCtx): void {
  sessions.delete(ctx);
  ctx.maskGenerating = false;
  ctx.maskError = null;
  ctx.maskRetry = null;
}

export async function generate<T>(
  ctx: MaskRequestCtx,
  retry: () => Promise<unknown>,
  run: (current: Current) => Promise<T>
): Promise<T | null> {
  const current = currentSession(ctx);
  ctx.maskGenerating = true;
  ctx.maskError = null;
  try {
    return await run(current);
  } catch (e) {
    if (current()) {
      ctx.maskError = errorMessage(e);
      ctx.maskRetry = retry;
    }
    return null;
  } finally {
    if (current()) ctx.maskGenerating = false;
  }
}

export async function retryMask(ctx: MaskRequestCtx): Promise<void> {
  const retry = ctx.maskRetry;
  if (!retry) return;
  ctx.maskError = null;
  ctx.maskRetry = null;
  await retry();
}

export function dismissMaskError(ctx: MaskRequestCtx): void {
  ctx.maskError = null;
  ctx.maskRetry = null;
}
