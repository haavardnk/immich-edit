import { getJson, url } from './client';

export interface ProfileLensEdits {
  k1: number;
  k2: number;
  k3: number;
  vk1: number;
  vk2: number;
  vk3: number;
  ca_red_scale_x10000: number;
  ca_blue_scale_x10000: number;
}

export interface LensProfileMatch {
  matched: boolean;
  picked: boolean;
  lens: string | null;
  focal_length: number | null;
  aperture: number | null;
  edits: ProfileLensEdits | null;
  auto: boolean;
}

export interface LensChoice {
  name: string;
  maker: string;
  adapted: boolean;
}

export function getLensProfile(assetId: string, lens?: string): Promise<LensProfileMatch> {
  const path = url`/api/assets/${assetId}/lens-profile`;
  return getJson(lens ? `${path}?${new URLSearchParams({ lens })}` : path);
}

export function getLensProfiles(assetId: string): Promise<LensChoice[]> {
  return getJson(url`/api/assets/${assetId}/lens-profiles`);
}
