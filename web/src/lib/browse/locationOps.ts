import {
  removeAssetLocation,
  reverseGeocode,
  setAssetLocations,
  type PlaceName
} from '#lib/api/map.ts';
import { withExif } from '#lib/browse/assetMeta.ts';
import { allows } from '#lib/browse/capabilities.ts';
import { resolveAssets } from '#lib/browse/assetLookup.ts';
import { sourceId } from '#lib/browse/assetKey.ts';
import { mediaCount, nounOf, type MediaNoun } from '#lib/browse/mediaNoun.ts';
import {
  keptTimes,
  keptWithoutPlace,
  withKeptTime,
  type KeptTime
} from '#lib/metadata/locationTime.ts';
import { browsing } from '#lib/stores/browsing.svelte.ts';
import { libraryChanged } from '#lib/stores/libraryChange.ts';
import { locationsMoved, locationsRemoved } from '#lib/map/locationChanges.ts';
import { metadataConsent } from '#lib/stores/metadataConsent.svelte.ts';
import { places } from '#lib/stores/places.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import type { AssetSummary } from '#lib/types/album.ts';
import type { ExifInfo } from '#lib/types/asset.ts';
import { countOf } from '#lib/utils/plural.ts';

export interface GeoLocation {
  lat: number;
  lon: number;
  place: PlaceName | null;
}

interface Previous {
  id: string;
  type: AssetSummary['type'];
  exif: ExifInfo | null;
}

export interface LocationPlan {
  owned: AssetSummary[];
  refused: number;
}

export function planLocation(assets: readonly AssetSummary[]): LocationPlan {
  const owned = assets.filter((asset) => allows(asset, 'metadata'));
  return { owned, refused: assets.length - owned.length };
}

export function locationOf(exif: ExifInfo | null): GeoLocation | null {
  const lat = exif?.latitude;
  const lon = exif?.longitude;
  if (typeof lat !== 'number' || typeof lon !== 'number') return null;
  return {
    lat,
    lon,
    place: { city: exif?.city ?? null, state: exif?.state ?? null, country: exif?.country ?? null }
  };
}

function located(exif: ExifInfo | null, to: GeoLocation): ExifInfo {
  return withExif(exif, {
    latitude: to.lat,
    longitude: to.lon,
    city: to.place?.city ?? null,
    state: to.place?.state ?? null,
    country: to.place?.country ?? null
  });
}

function unlocated(exif: ExifInfo | null): ExifInfo {
  return withExif(exif, {
    latitude: null,
    longitude: null,
    city: null,
    state: null,
    country: null
  });
}

function previousOf(asset: AssetSummary): Previous {
  return { id: asset.id, type: asset.type, exif: asset.exifInfo };
}

function restore(previous: readonly Pick<Previous, 'id' | 'exif'>[]): void {
  for (const { id, exif } of previous) browsing.patch(id, { exifInfo: exif });
}

function uniqueSources(ids: readonly string[]): string[] {
  return [...new Set(ids.map(sourceId))];
}

async function erase(ids: readonly string[]): Promise<void> {
  const sources = uniqueSources(ids);
  await removeAssetLocation(sources);
  locationsRemoved(sources);
}

export interface Placement {
  id: string;
  to: GeoLocation;
  kept?: KeptTime;
}

async function writeEach(placements: readonly Placement[]): Promise<Set<string>> {
  const bySource = new Map(placements.map((placement) => [sourceId(placement.id), placement]));
  const { failed } = await setAssetLocations(
    [...bySource].map(([id, { to, kept }]) => ({
      id,
      latitude: to.lat,
      longitude: to.lon,
      ...(kept ? { minutes: kept.minutes, timeZone: kept.timeZone } : {})
    }))
  );
  const refused = new Set(failed);
  locationsMoved(
    [...bySource]
      .filter(([id]) => !refused.has(id))
      .map(([id, { to }]) => ({ id, lat: to.lat, lon: to.lon, place: to.place }))
  );
  return refused;
}

async function undo(previous: readonly Previous[]): Promise<void> {
  const back = previous.flatMap((item) => {
    const before = locationOf(item.exif);
    return before ? [{ ...item, to: before }] : [];
  });
  const placed = new Set(back.map(({ id }) => id));
  const unplaced = previous.filter(({ id }) => !placed.has(id));
  let changed = false;
  try {
    if (back.length > 0) {
      const refused = await writeEach(back);
      const accepted = back.filter(({ id }) => !refused.has(sourceId(id)));
      restore(accepted);
      changed = accepted.length > 0;
      const kept = back.length - accepted.length;
      if (kept > 0) toasts.push('warn', `${countOf(kept, nounOf(back))} could not be put back`);
    }
    if (unplaced.length > 0) {
      await erase(unplaced.map(({ id }) => id));
      restore(unplaced);
      changed = true;
    }
  } catch (error) {
    toasts.fail('Undo location', error);
  }
  if (changed) libraryChanged();
}

async function ownedWithConsent(assets: readonly AssetSummary[]): Promise<LocationPlan | null> {
  const plan = planLocation(assets);
  if (plan.owned.length === 0) {
    toasts.push('warn', `Another Immich user owns these ${nounOf(assets)}s`);
    return null;
  }
  return (await metadataConsent.gate()) ? plan : null;
}

function refusedLine(refused: number, noun: MediaNoun): string | undefined {
  return refused > 0 ? `${countOf(refused, noun)} owned by someone else kept theirs` : undefined;
}

export interface FollowUp {
  note: string;
  undo: () => Promise<void>;
}

export interface TimeFollowUp {
  retimed: ReadonlySet<string>;
  run: (written: readonly string[]) => Promise<FollowUp | null>;
}

interface Placed {
  written: Previous[];
  refused: number;
}

async function placeOwned(
  plan: LocationPlan,
  targets: ReadonlyMap<string, GeoLocation>,
  retimed: ReadonlySet<string>,
  failure: string
): Promise<Placed | null> {
  const previous: Previous[] = plan.owned.map(previousOf);
  const targeted = plan.owned.flatMap((asset) => {
    const to = targets.get(asset.id);
    return to ? [{ asset, to }] : [];
  });
  let kept: Map<string, KeptTime>;
  try {
    kept = await keptTimes(
      targeted
        .filter(({ asset }) => !retimed.has(asset.id))
        .map(({ asset, to }) => ({ asset, lat: to.lat, lon: to.lon }))
    );
  } catch (error) {
    toasts.fail(failure, error);
    return null;
  }
  const placements = targeted.map(({ asset, to }) => {
    const time = kept.get(asset.id);
    browsing.patch(asset.id, { exifInfo: located(withKeptTime(asset.exifInfo, time), to) });
    return time ? { id: asset.id, to, kept: time } : { id: asset.id, to };
  });
  let failed: Set<string>;
  try {
    failed = await writeEach(placements);
  } catch (error) {
    restore(previous);
    toasts.fail(failure, error);
    return null;
  }
  restore(previous.filter(({ id }) => failed.has(sourceId(id))));
  const written = previous
    .filter(({ id }) => !failed.has(sourceId(id)))
    .map((item) => ({ ...item, exif: keptWithoutPlace(item.exif, kept.get(item.id)) }));
  libraryChanged();
  return { written, refused: plan.refused + previous.length - written.length };
}

export async function applyLocations(
  assets: readonly AssetSummary[],
  targets: ReadonlyMap<string, GeoLocation>,
  then?: TimeFollowUp
): Promise<boolean> {
  const plan = await ownedWithConsent(assets.filter((asset) => targets.has(asset.id)));
  if (!plan) return false;
  const outcome = await placeOwned(plan, targets, then?.retimed ?? new Set(), 'Set locations');
  if (!outcome) return false;
  const { written, refused } = outcome;
  const extra = then && written.length > 0 ? await then.run(written.map(({ id }) => id)) : null;
  const title = `Placed ${mediaCount(written)}`;
  toasts.push('success', extra ? `${title} ${extra.note}` : title, {
    description: refusedLine(refused, nounOf(assets)),
    action: {
      label: 'Undo',
      run: () => {
        void undo(written);
        void extra?.undo();
      }
    }
  });
  return written.length > 0;
}

export async function applyLocation(
  assets: readonly AssetSummary[],
  to: GeoLocation
): Promise<boolean> {
  const plan = await ownedWithConsent(assets);
  if (!plan) return false;
  const targets = new Map(plan.owned.map((asset) => [asset.id, to]));
  const outcome = await placeOwned(plan, targets, new Set(), 'Set location');
  if (!outcome) return false;
  const { written, refused } = outcome;
  places.noteUse(to);
  toasts.push(
    'success',
    written.length === 1 ? 'Location set' : `Location set for ${mediaCount(written)}`,
    {
      description: refusedLine(refused, nounOf(assets)),
      action: { label: 'Undo', run: () => void undo(written) }
    }
  );
  return true;
}

export async function removeLocation(assets: readonly AssetSummary[]): Promise<boolean> {
  const placed = assets.filter((asset) => locationOf(asset.exifInfo) !== null);
  if (placed.length === 0) return false;
  const plan = await ownedWithConsent(placed);
  if (!plan) return false;
  const { owned, refused } = plan;
  const previous: Previous[] = owned.map(previousOf);
  for (const asset of owned) browsing.patch(asset.id, { exifInfo: unlocated(asset.exifInfo) });
  try {
    await erase(owned.map((asset) => asset.id));
  } catch (error) {
    restore(previous);
    toasts.fail('Remove location', error);
    return false;
  }
  libraryChanged();
  toasts.push(
    'success',
    owned.length === 1 ? 'Location removed' : `Location removed from ${mediaCount(owned)}`,
    {
      description: refusedLine(refused, nounOf(placed)),
      action: { label: 'Undo', run: () => void undo(previous) }
    }
  );
  return true;
}

export async function placeAt(
  ids: readonly string[],
  lat: number,
  lon: number,
  named?: PlaceName | null
): Promise<boolean> {
  if (ids.length === 0) return false;
  let assets: AssetSummary[];
  try {
    assets = await resolveAssets(ids);
  } catch (error) {
    toasts.fail('Set location', error);
    return false;
  }
  const place = named !== undefined ? named : await reverseGeocode(lat, lon).catch(() => null);
  return applyLocation(assets, { lat, lon, place });
}
