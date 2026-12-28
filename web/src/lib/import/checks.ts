import type { DestinationChoice } from '#lib/import/destination.svelte.ts';
import type { CardScan } from '#lib/import/scan.svelte.ts';
import { fmtSize } from '#lib/utils/exif.ts';
import { countOf } from '#lib/utils/plural.ts';

const CLOUDFLARE_LIMIT = 100_000_000;

export interface ImportCheck {
  id: 'room' | 'excluded' | 'cloudflare' | 'unchecked';
  color: 'danger' | 'warning';
  title: string;
  message: string;
}

export function importChecks(
  scan: CardScan,
  library: { choice: DestinationChoice; excludedBy: string | null } | null = null
): ImportCheck[] {
  const checks: ImportCheck[] = [];
  const { room, cloudflare } = scan.server;
  if (library && scan.chosenSize > library.choice.free) {
    checks.push({
      id: 'room',
      color: 'danger',
      title: `Not enough room in ${library.choice.name}.`,
      message: `${fmtSize(scan.chosenSize)} chosen, ${fmtSize(library.choice.free) ?? 'nothing'} free on its disk, after 2 GB kept in reserve.`
    });
  }
  if (library?.excludedBy) {
    checks.push({
      id: 'excluded',
      color: 'danger',
      title: 'Immich would leave these photos out.',
      message: `This library excludes ${library.excludedBy}. Choose another folder.`
    });
  }
  if (!library && room !== null && scan.chosenSize > room) {
    checks.push({
      id: 'room',
      color: 'danger',
      title: 'Not enough room in your Immich account.',
      message: `${fmtSize(scan.chosenSize)} chosen, ${fmtSize(room) ?? 'nothing'} left. Choose fewer photos or ask your admin.`
    });
  }
  const large = scan.chosen.filter((item) =>
    item.files.some(({ file }) => file.size > CLOUDFLARE_LIMIT)
  );
  if (!library && cloudflare && large.length > 0) {
    checks.push({
      id: 'cloudflare',
      color: 'warning',
      title: `${countOf(large.length, 'file')} may be too large for Cloudflare.`,
      message: 'immich-edit reaches Immich through it, and most plans refuse uploads over 100 MB.'
    });
  }
  if (scan.unchecked) {
    checks.push({
      id: 'unchecked',
      color: 'warning',
      title: 'Some photos could not be compared with Immich.',
      message: 'They count as new. Copies are still found when they are added.'
    });
  }
  return checks;
}
