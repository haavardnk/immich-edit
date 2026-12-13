import { HDR_HEADROOM, NEUTRAL_HDR } from '#lib/types/edits.ts';
import { field, param } from './define';
import type { ParamDef, SectionDef } from './types';

export const hdrHeadroom = param({
  id: 'hdr_headroom',
  label: 'HDR Limit',
  synonyms: ['hdr', 'high dynamic range', 'headroom', 'highlights', 'stops'],
  min: HDR_HEADROOM.min,
  max: HDR_HEADROOM.max,
  step: 0.1,
  fineStep: 0.05,
  format: (value) => `+${value.toFixed(1)}`,
  defaultValue: HDR_HEADROOM.default,
  inactive: (edits) => !edits.hdr.enabled,
  ...field('hdr', 'headroom_stops')
});

export const HDR_PARAMS: readonly ParamDef[] = [hdrHeadroom];

export const HDR: SectionDef = {
  id: 'hdr',
  title: 'HDR',
  synonyms: ['high dynamic range', 'gain map'],
  rows: [[hdrHeadroom]],
  clear: (edits) => {
    edits.hdr = { ...NEUTRAL_HDR };
  }
};
