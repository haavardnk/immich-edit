import type { ImportSummary } from '#lib/api/imports.ts';
import type { Job } from '#lib/api/jobs.ts';
import { recentImports, recentText, unfinishedImports } from '#lib/import/past.ts';
import { momentText } from '#lib/import/when.ts';
import { describe, expect, it } from 'vitest';

function summary(fields: Partial<ImportSummary>): ImportSummary {
  return {
    id: 'a',
    name: 'EOS_DIGITAL',
    created_at: '2026-12-19T10:00:00Z',
    finished_at: '2026-12-19T11:00:00Z',
    job_id: 'job',
    paused: false,
    total: 10,
    staged: 0,
    sent: 10,
    size: 100,
    received: 100,
    library_root: null,
    waiting: 0,
    ...fields
  };
}

const RUNNING: Job = {
  id: 'job',
  kind: 'import',
  status: 'running',
  target: null,
  params: null,
  total: 10,
  completed: 9,
  failed: 0,
  cancelled_at: null,
  created_at: '2026-12-19T10:00:00Z',
  updated_at: '2026-12-19T10:00:00Z'
};

const NONE: ReadonlySet<string> = new Set();

describe('unfinishedImports', () => {
  it('lists an import that stopped before every file was copied', () => {
    const stopped = summary({ finished_at: null, staged: 2, sent: 3 });
    const [entry] = unfinishedImports([stopped], [], NONE);
    expect(entry?.kind).toBe('copy');
    expect(entry?.text).toContain('5 of 10 files copied');
    expect(unfinishedImports([stopped], [], new Set(['a']))).toEqual([]);
  });

  it('tells files on their way from files Immich did not take', () => {
    const left = summary({ staged: 1, sent: 9 });
    expect(unfinishedImports([left], [RUNNING], NONE)).toMatchObject([
      { kind: 'sending', text: '1 file on the way to Immich' }
    ]);
    expect(unfinishedImports([left], [{ ...RUNNING, status: 'completed' }], NONE)).toMatchObject([
      { kind: 'send', text: '1 file not in Immich yet' }
    ]);
    expect(unfinishedImports([{ ...left, paused: true }], [RUNNING], NONE)).toHaveLength(1);
  });
});

it('lists finished imports as recent', () => {
  const past = [
    summary({}),
    summary({ id: 'b', sent: 0 }),
    summary({ id: 'c', finished_at: null }),
    summary({ id: 'd', staged: 1 })
  ];
  expect(recentImports(past).map(({ id }) => id)).toEqual(['a']);
  expect(recentText(summary({}))).toMatch(/^10 files imported to Immich · 19 December/);
});

it('names yesterday', () => {
  const now = new Date(2026, 11, 22, 9);
  expect(momentText(new Date(2026, 11, 21, 22, 14).toISOString(), now)).toBe('yesterday at 22:14');
  expect(momentText(new Date(2026, 11, 22, 8, 5).toISOString(), now)).toBe('today at 08:05');
});
