import { getJson, url } from './client';

export interface FaceBox {
  source_w: number;
  source_h: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface AssetFace extends FaceBox {
  face_id: string;
  person_id: string | null;
  label: string;
  named: boolean;
  hidden: boolean;
}

export function getFaces(assetId: string): Promise<AssetFace[]> {
  return getJson(url`/api/assets/${assetId}/faces`);
}
