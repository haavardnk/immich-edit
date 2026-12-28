import type { ImportSummary } from '#lib/api/imports.ts';
import { isJobActive, type Job } from '#lib/api/jobs.ts';
import { dayText, momentText } from '#lib/import/when.ts';
import { countOf } from '#lib/utils/plural.ts';

export type PastKind = 'copy' | 'send' | 'sending';

export interface UnfinishedImport {
  summary: ImportSummary;
  kind: PastKind;
  text: string;
}

function copied({ staged, sent }: ImportSummary): number {
  return staged + sent;
}

export function unfinishedImports(
  past: readonly ImportSummary[],
  jobs: readonly Job[],
  copying: ReadonlySet<string>
): UnfinishedImport[] {
  return past.flatMap((summary): UnfinishedImport[] => {
    if (copying.has(summary.id)) return [];
    if (!summary.finished_at) {
      const count = `${copied(summary)} of ${countOf(summary.total, 'file')} copied`;
      const text = `${count} · started ${momentText(summary.created_at)}`;
      return [{ summary, kind: 'copy', text }];
    }
    const running = jobs.some((job) => job.id === summary.job_id && isJobActive(job.status));
    if (summary.staged === 0) return [];
    const files = countOf(summary.staged, 'file');
    const place = summary.library_root ?? 'Immich';
    return running && !summary.paused
      ? [{ summary, kind: 'sending', text: `${files} on the way to ${place}` }]
      : [{ summary, kind: 'send', text: `${files} not in ${place} yet` }];
  });
}

export function recentImports(past: readonly ImportSummary[]): ImportSummary[] {
  return past.filter(({ finished_at, sent, staged }) => finished_at && sent > 0 && staged === 0);
}

export function recentText({ sent, created_at, library_root, waiting }: ImportSummary): string {
  const text = `${countOf(sent, 'file')} imported to ${library_root ?? 'Immich'} · ${dayText(created_at)}`;
  return waiting > 0 ? `${text} · Immich has yet to find ${waiting}` : text;
}
