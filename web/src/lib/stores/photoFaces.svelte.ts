import { getFaces, type AssetFace } from '#lib/api/faces.ts';
import { sourceId } from '#lib/browse/assetKey.ts';
import { untrack } from 'svelte';

const MAX_ASSETS = 50;

class PhotoFacesState {
  #byAsset = $state(new Map<string, AssetFace[]>());
  #pending = new Map<string, Promise<AssetFace[] | null>>();

  of(assetId: string | null): AssetFace[] | null {
    if (!assetId) return null;
    return this.#byAsset.get(sourceId(assetId)) ?? null;
  }

  load = (assetId: string): Promise<AssetFace[] | null> => {
    const key = sourceId(assetId);
    const known = untrack(() => this.#byAsset.get(key));
    if (known) return Promise.resolve(known);
    const pending = this.#pending.get(key);
    if (pending) return pending;
    const request: Promise<AssetFace[] | null> = getFaces(key)
      .catch(() => null)
      .then((faces) => {
        if (this.#pending.get(key) !== request) return faces;
        this.#pending.delete(key);
        if (faces) this.#remember(key, faces);
        return faces;
      });
    this.#pending.set(key, request);
    return request;
  };

  forget = (assetId: string): void => {
    const key = sourceId(assetId);
    this.#pending.delete(key);
    if (!untrack(() => this.#byAsset.has(key))) return;
    const next = new Map(this.#byAsset);
    next.delete(key);
    this.#byAsset = next;
  };

  #remember(key: string, faces: AssetFace[]): void {
    const next = new Map(this.#byAsset);
    next.delete(key);
    next.set(key, faces);
    for (const oldest of next.keys()) {
      if (next.size <= MAX_ASSETS) break;
      next.delete(oldest);
    }
    this.#byAsset = next;
  }
}

export const photoFaces = new PhotoFacesState();
