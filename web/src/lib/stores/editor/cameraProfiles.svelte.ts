import { listDcps, matchDcp, type DcpMeta } from '#lib/api/dcp.ts';

export interface CameraProfilesCtx {
  readonly asset: { exifInfo?: { make?: string | null; model?: string | null } | null } | null;
}

function cameraKey(make: string | null, model: string | null): string | null {
  return model ? `${make ?? ''}|${model}` : null;
}

export class CameraProfiles {
  list = $state.raw<DcpMeta[]>([]);
  loaded = $state(false);
  autoMatch = $state.raw<DcpMeta | null>(null);
  private listing: Promise<void> | null = null;
  private matching: Promise<void> | null = null;
  private matchedFor: string | null = null;
  private ctx: CameraProfilesCtx;

  constructor(ctx: CameraProfilesCtx) {
    this.ctx = ctx;
  }

  ensureList = (): Promise<void> => {
    this.listing ??= listDcps()
      .catch(() => [])
      .then((list) => {
        this.list = list;
        this.loaded = true;
      });
    return this.listing;
  };

  reload = (): Promise<void> => {
    this.listing = null;
    return this.ensureList();
  };

  ensureMatch = (): Promise<void> => {
    const make = this.ctx.asset?.exifInfo?.make ?? null;
    const model = this.ctx.asset?.exifInfo?.model ?? null;
    const key = cameraKey(make, model);
    if (key === this.matchedFor && this.matching) return this.matching;
    this.matchedFor = key;
    this.autoMatch = null;
    if (!model) {
      this.matching = Promise.resolve();
      return this.matching;
    }
    const request = matchDcp(model, make)
      .catch(() => null)
      .then((match) => {
        if (this.matchedFor === key) this.autoMatch = match;
      });
    this.matching = request;
    return request;
  };

  ready = async (): Promise<void> => {
    await Promise.all([this.ensureList(), this.ensureMatch()]);
  };

  profile(id: string): DcpMeta | null {
    return this.list.find((profile) => profile.id === id) ?? null;
  }

  fits(id: string): boolean {
    const profile = this.profile(id);
    if (!profile) return false;
    if (!profile.camera_model) return true;
    const camera = this.autoMatch?.camera_model;
    return !!camera && camera.toLowerCase() === profile.camera_model.toLowerCase();
  }
}
