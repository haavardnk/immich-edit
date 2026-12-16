import { fileHdr } from '#lib/editor/fileHdr.svelte.ts';
import { HDR_HEADROOM, NEUTRAL_HDR, defaultHeadroom } from '#lib/types/edits.ts';
import { param } from './define';
import type { ParamDef, SectionDef } from './types';

export const hdrHeadroom = param({
  id: 'hdr_headroom',
  label: 'HDR Limit',
  synonyms: ['hdr', 'high dynamic range', 'headroom', 'highlights', 'stops'],
  min: HDR_HEADROOM.min,
  max: HDR_HEADROOM.max,
  step: HDR_HEADROOM.step,
  fineStep: 0.05,
  format: (value) => `+${value.toFixed(1)}`,
  defaultValue: HDR_HEADROOM.default,
  fileDefault: () => defaultHeadroom(fileHdr.current),
  inactive: (edits) => !fileHdr.resolve(edits.hdr).enabled,
  get: (edits) => fileHdr.resolve(edits.hdr).headroom_stops,
  set: (edits, value) => {
    if (value === defaultHeadroom(fileHdr.current)) delete edits.hdr.headroom_stops;
    else edits.hdr.headroom_stops = value;
  }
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
