import { isJobActive, type JobItem } from '#lib/api/jobs.ts';
import { jobItemName } from '#lib/components/jobs/jobFormat.ts';
import type { ImportRun } from '#lib/import/run.svelte.ts';
import { fileName } from '#lib/import/shots.ts';

export interface ImportFailure {
  id: string;
  name: string;
  reason: string;
}

export interface ImportResults {
  imported: number;
  already: number;
  waiting: number;
  failures: ImportFailure[];
  warnings: ImportFailure[];
}

export function importResults(run: ImportRun, items: readonly JobItem[]): ImportResults {
  const { job } = run;
  const done = items.filter((item) => item.status === 'completed');
  const imported = run.sentShots.filter((shot) => shot.some(({ added }) => added)).length;
  const refused = job ? items.filter((item) => item.status === 'failed') : [];
  return {
    imported,
    already: run.sentShots.length - imported,
    waiting:
      job && isJobActive(job.status) ? 0 : Math.max(0, run.unsentShots.length - refused.length),
    failures: [
      ...run.failed.map(({ path, error }) => ({
        id: path,
        name: fileName(path),
        reason: error ?? 'Could not be copied.'
      })),
      ...refused.map((item) => ({
        id: item.id,
        name: job ? jobItemName(job, item) : item.asset_id,
        reason: item.error ?? 'Could not be added to Immich.'
      }))
    ],
    warnings: done.flatMap((item) =>
      (item.result?.warnings ?? []).map((reason, index) => ({
        id: `${item.id}:${index}`,
        name: job ? jobItemName(job, item) : item.asset_id,
        reason
      }))
    )
  };
}
