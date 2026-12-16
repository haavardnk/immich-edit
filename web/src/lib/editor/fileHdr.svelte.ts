import { resolveHdr, type HdrEdits, type ResolvedHdr, type SourceHdr } from '#lib/types/edits.ts';

class FileHdr {
  current = $state<SourceHdr | null>(null);

  resolve(edits: HdrEdits): ResolvedHdr {
    return resolveHdr(edits, this.current);
  }
}

export const fileHdr = new FileHdr();
