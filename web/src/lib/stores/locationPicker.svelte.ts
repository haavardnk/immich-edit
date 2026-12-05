import { resolveAssets } from '#lib/browse/assetLookup.ts';
import {
  applyLocation,
  locationOf,
  removeLocation,
  type GeoLocation
} from '#lib/browse/locationOps.ts';
import { locationClipboard } from '#lib/stores/locationClipboard.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';

export interface LocationRequest {
  assets: AssetSummary[];
  start: GeoLocation | null;
}

class LocationPickerStore {
  request = $state<LocationRequest | null>(null);
  pending = $state<'save' | 'remove' | null>(null);

  get saving(): boolean {
    return this.pending !== null;
  }

  open = (assets: readonly AssetSummary[]): void => {
    if (assets.length === 0) return;
    const start =
      assets.map((asset) => locationOf(asset.exifInfo)).find((at) => at !== null) ??
      locationClipboard.copied;
    this.request = { assets: [...assets], start };
  };

  openIds = async (ids: readonly string[]): Promise<void> => {
    try {
      this.open(await resolveAssets(ids));
    } catch (error) {
      toasts.fail('Set location', error);
    }
  };

  close = (): void => {
    if (!this.saving) this.request = null;
  };

  save = (to: GeoLocation): Promise<void> =>
    this.#commit('save', (assets) => applyLocation(assets, to));

  remove = (): Promise<void> => this.#commit('remove', removeLocation);

  async #commit(
    action: 'save' | 'remove',
    write: (assets: readonly AssetSummary[]) => Promise<boolean>
  ): Promise<void> {
    const request = this.request;
    if (!request || this.saving) return;
    this.pending = action;
    try {
      const done = await write(request.assets);
      if (done) this.request = null;
    } finally {
      this.pending = null;
    }
  }
}

export const locationPicker = new LocationPickerStore();
