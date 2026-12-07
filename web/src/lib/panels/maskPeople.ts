import { thumbUrl } from '#lib/api/assets.ts';
import type { AssetFace } from '#lib/api/faces.ts';
import { personThumbUrl } from '#lib/api/people.ts';
import { sourceId } from '#lib/browse/assetKey.ts';
import type { GeneratedPerson } from '#lib/types/edits.ts';
import { countOf } from '#lib/utils/plural.ts';
import type { ToolPick } from './maskToolCatalog';

const CROP_MARGIN = 1.6;

export const UNNAMED_CAPTION = 'Not named in Immich';

export type FaceAvatar =
  | { kind: 'person'; src: string }
  | { kind: 'crop'; src: string; left: string; top: string; width: string; height: string };

export function personOf(face: AssetFace): GeneratedPerson {
  return { face_id: face.face_id, person_id: face.person_id, label: face.label };
}

export function peoplePick(face?: AssetFace): ToolPick {
  return face ? { kind: 'people', person: personOf(face) } : { kind: 'people' };
}

export function pickableFaces(faces: readonly AssetFace[]): AssetFace[] {
  return faces.filter((face) => !face.hidden);
}

export function everyoneCaption(faces: number): string {
  return `${countOf(faces, 'person', 'people')} in this photo`;
}

export function everyoneName(faces: number): string {
  return faces > 0 ? `Everyone ${everyoneCaption(faces)}` : 'Everyone';
}

export function faceName(face: AssetFace): string {
  return face.named ? face.label : `${face.label} ${UNNAMED_CAPTION}`;
}

function percent(value: number): string {
  return `${Number((value * 100).toFixed(3))}%`;
}

function clamp(value: number, max: number): number {
  return Math.min(Math.max(value, 0), Math.max(max, 0));
}

export function faceCrop(face: AssetFace): {
  left: string;
  top: string;
  width: string;
  height: string;
} {
  const sourceW = Math.max(face.source_w, 1);
  const sourceH = Math.max(face.source_h, 1);
  const wanted = Math.max(face.w * sourceW, face.h * sourceH) * CROP_MARGIN;
  const side = Math.min(Math.max(wanted, 1), Math.min(sourceW, sourceH));
  const spanX = side / sourceW;
  const spanY = side / sourceH;
  const left = clamp(face.x + face.w / 2 - spanX / 2, 1 - spanX);
  const top = clamp(face.y + face.h / 2 - spanY / 2, 1 - spanY);
  return {
    left: percent(-left / spanX),
    top: percent(-top / spanY),
    width: percent(1 / spanX),
    height: percent(1 / spanY)
  };
}

export function faceAvatar(assetId: string, face: AssetFace): FaceAvatar {
  if (face.person_id) return { kind: 'person', src: personThumbUrl(face.person_id) };
  return { kind: 'crop', src: thumbUrl(sourceId(assetId), 'preview'), ...faceCrop(face) };
}
