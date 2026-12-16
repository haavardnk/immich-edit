import { ApiError, NetworkError } from '#lib/api/client.ts';
import { previewModeIsNone, type ProofOptions } from '#lib/api/preview.ts';
import type { ClientRenderer } from '#lib/render/clientRenderer.ts';
import { frameMeta } from '#lib/render/frameMeta.ts';
import type { RenderView, RenderedFrame, SourceInfo } from '#lib/render/protocol.ts';
import { renderer } from '#lib/stores/renderer.svelte.ts';
import { scopes } from '#lib/stores/scopes.svelte.ts';
import type { Edits } from '#lib/types/edits.ts';
import { makeObjectUrl, revoke } from '#lib/utils/objectUrl.ts';
import type { RenderRequest } from '#lib/utils/viewGeometry.ts';
import { BASE_SLOT, ClientLane, TILE_SLOT, type ClientJob, type SourceSlot } from './clientLane';
import type { BaseArgs, PreviewCtx, PreviewFrame } from './preview.svelte';

export interface ClientPreviewHooks {
  proof(): ProofOptions;
  baseEdge(): number;
  onBaseIdle(): void;
  onSourceLong(long: number): void;
  onTile(request: RenderRequest, w: number, h: number): void;
  onFallback(): void;
  refreshLeft(): void;
}

export class ClientPreview {
  private readonly ctx: PreviewCtx;
  private readonly hooks: ClientPreviewHooks;
  private client: ClientRenderer | null = null;
  private bound: ClientRenderer | null | undefined = undefined;
  private base: ClientLane | null = null;
  private tile: ClientLane | null = null;
  private tileRequest: RenderRequest | null = null;

  constructor(ctx: PreviewCtx, hooks: ClientPreviewHooks) {
    this.ctx = ctx;
    this.hooks = hooks;
  }

  get busy(): boolean {
    return !!this.base?.busy;
  }

  get unbound(): boolean {
    return this.bound === undefined;
  }

  bind(client: ClientRenderer | null): void {
    this.bound = client;
  }

  submitBase(args: BaseArgs): boolean {
    const lane = this.lanes()?.base;
    if (!lane) return false;
    this.ctx.pending = true;
    lane.submit(this.baseJob(args));
    return true;
  }

  submitTile(request: RenderRequest, edits: Edits): boolean {
    const lane = this.lanes()?.tile;
    if (!lane) return false;
    this.tileRequest = request;
    lane.submit(this.tileJob(request, edits));
    return true;
  }

  refreshTile(edits: Edits): boolean {
    if (!this.tileRequest || !this.ctx.viewFrame) return false;
    return this.submitTile(this.tileRequest, edits);
  }

  cancelTile(): void {
    this.tile?.cancel();
    this.tileRequest = null;
    this.ctx.viewFrame?.bitmap.close();
    this.ctx.viewFrame = null;
  }

  dropBase(): void {
    this.ctx.previewFrame?.bitmap.close();
    this.ctx.previewFrame = null;
    this.ctx.clientEdge = 0;
  }

  reset(): void {
    this.base?.reset();
    this.tile?.reset();
    this.bound = undefined;
    this.cancelTile();
    this.dropBase();
  }

  private lanes(): { base: ClientLane; tile: ClientLane } | null {
    const client = this.bound && this.bound === renderer.current ? this.bound : null;
    if (client !== this.client) {
      this.base?.reset();
      this.tile?.reset();
      this.client = client;
      this.base =
        client &&
        this.lane(client, BASE_SLOT, (job, frame, source, ms) =>
          this.onBase(job, frame, source, ms)
        );
      this.tile = client && this.lane(client, TILE_SLOT, (job, frame) => this.onTile(job, frame));
    }
    return this.base && this.tile ? { base: this.base, tile: this.tile } : null;
  }

  private lane(
    client: ClientRenderer,
    slot: SourceSlot,
    onFrame: (job: ClientJob, frame: RenderedFrame, source: SourceInfo, ms: number) => void
  ): ClientLane {
    return new ClientLane(client, slot, {
      assetId: () => this.ctx.assetId,
      sourceRevision: () => this.ctx.sourceRevision,
      onFrame,
      onError: (err) => this.onError(err),
      onIdle: () => {
        if (slot === BASE_SLOT) this.hooks.onBaseIdle();
      }
    });
  }

  private view(): Omit<RenderView, 'max_edge'> {
    const proof = this.hooks.proof();
    return {
      output_color_space: proof.colorSpace,
      proof_color_space: proof.proofSpace,
      gamut_warn: proof.gamutWarn,
      clip_warn: proof.clipWarn,
      hdr: proof.hdr,
      hdr_range: proof.hdrRange
    };
  }

  private baseJob(args: BaseArgs): ClientJob {
    const plain = previewModeIsNone(args.previewMode);
    return {
      edits: args.edits,
      purpose: args.purpose,
      view: {
        ...this.view(),
        max_edge: this.hooks.baseEdge(),
        preview_mode: args.previewMode,
        histogram: plain,
        scopes: plain && scopes.wants
      }
    };
  }

  private tileJob(request: RenderRequest, edits: Edits): ClientJob {
    return {
      edits,
      request,
      view: { ...this.view(), max_edge: request.maxEdge, roi: request.roi }
    };
  }

  private onBase(job: ClientJob, frame: RenderedFrame, source: SourceInfo, ms: number): void {
    const prev = this.ctx.previewFrame;
    const prevUrl = this.ctx.previewUrl;
    this.ctx.previewFrame = surface(job, frame);
    this.ctx.previewUrl = frame.jpeg ? makeObjectUrl(frame.jpeg) : null;
    this.ctx.clientEdge = Math.max(frame.width, frame.height);
    prev?.bitmap.close();
    if (prevUrl?.startsWith('blob:')) revoke(prevUrl);
    this.ctx.pending = false;
    renderer.recordRender({ ms, pixels: frame.width * frame.height });
    if (job.purpose === 'range-picker' && this.ctx.rangePicker) {
      this.ctx.rangePicker = { ...this.ctx.rangePicker, ready: true };
    }
    if (!job.view.histogram || !this.ctx.assetId) return;
    this.ctx.meta = frameMeta(this.ctx.assetId, frame, source, 'browser');
    const long = Math.max(frame.source_w, frame.source_h);
    if (long > 0) this.hooks.onSourceLong(long);
    scopes.onGrids(frame.scopes ?? null);
    this.hooks.refreshLeft();
  }

  private onTile(job: ClientJob, frame: RenderedFrame): void {
    if (!job.request || !job.view.roi || job.request !== this.tileRequest) {
      frame.bitmap?.close();
      return;
    }
    const prev = this.ctx.viewFrame;
    const prevUrl = this.ctx.viewUrl;
    this.ctx.viewFrame = surface(job, frame);
    this.ctx.viewUrl = frame.jpeg ? makeObjectUrl(frame.jpeg) : null;
    prev?.bitmap.close();
    if (prevUrl?.startsWith('blob:')) revoke(prevUrl);
    this.ctx.viewRoi = job.view.roi;
    this.ctx.viewNat = { w: frame.width, h: frame.height };
    this.hooks.onTile(job.request, frame.width, frame.height);
  }

  private onError(err: unknown): void {
    if (err instanceof ApiError && err.code === 'superseded') return;
    if (err instanceof ApiError && err.code === 'unsupported_format') {
      this.cancelTile();
      this.ctx.pending = false;
      this.ctx.unsupported = err.message;
      return;
    }
    const recreate =
      !(err instanceof ApiError || err instanceof NetworkError) && renderer.fail(err);
    this.bound = recreate ? undefined : null;
    this.lanes();
    this.cancelTile();
    this.ctx.pending = false;
    this.hooks.onFallback();
  }
}

function surface(job: ClientJob, frame: RenderedFrame): PreviewFrame | null {
  if (!frame.bitmap) return null;
  return {
    bitmap: frame.bitmap,
    colorSpace: job.view.output_color_space === 'displayp3' ? 'display-p3' : 'srgb'
  };
}
