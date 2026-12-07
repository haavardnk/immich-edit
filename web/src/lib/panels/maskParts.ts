import type { AssetFace } from '#lib/api/faces.ts';
import { personOf } from './maskPeople';
import type { ToolPick } from './maskToolCatalog';

export const WHOLE_PERSON = 'Whole person';

export function partPick(part: string, face: AssetFace | null): ToolPick {
  return face ? { kind: 'parts', part, person: personOf(face) } : { kind: 'parts', part };
}

export function scopeLabel(face: AssetFace | null): string {
  return face?.label ?? 'Everyone';
}

export function silhouetteCaption(face: AssetFace | null): string {
  if (!face) return 'Every person in this photo';
  const name = face.named ? (face.label.split(' ')[0] ?? face.label) : face.label;
  return `${name}'s silhouette`;
}
