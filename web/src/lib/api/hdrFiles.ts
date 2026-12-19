import { getJson } from './client';

export interface HdrFileList {
  ids: string[];
  scanning: boolean;
}

export function listHdrFiles(): Promise<HdrFileList> {
  return getJson('/api/hdr-files', undefined, { silent: true });
}
