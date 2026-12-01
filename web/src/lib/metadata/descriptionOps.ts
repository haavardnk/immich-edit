import { browseTarget, setDescription } from '#lib/browse/assetMeta.ts';
import { listedCount } from '#lib/browse/listedMedia.ts';
import type { DescriptionChange } from '#lib/metadata/descriptions.ts';
import { metadataConsent } from '#lib/stores/metadataConsent.svelte.ts';
import { toasts } from '#lib/stores/toasts.svelte.ts';
import { countFailures } from '#lib/utils/pool.ts';

const CONCURRENCY = 6;

function counted(changes: readonly DescriptionChange[]): string {
  return listedCount(changes.map((change) => change.id));
}

function missing(
  changes: readonly DescriptionChange[],
  done: readonly DescriptionChange[]
): DescriptionChange[] {
  return changes.filter((change) => !done.includes(change));
}

async function write(
  changes: readonly DescriptionChange[],
  pick: (change: DescriptionChange) => string
): Promise<DescriptionChange[]> {
  const failed = new Set<string>();
  await countFailures(changes, CONCURRENCY, async (change) => {
    const outcome = await setDescription(
      browseTarget(change.id, () => {}),
      pick(change)
    );
    if (outcome !== 'saved') failed.add(change.id);
    return outcome === 'saved';
  });
  return changes.filter((change) => !failed.has(change.id));
}

async function undo(changes: readonly DescriptionChange[]): Promise<void> {
  const back = await write(changes, (change) => change.from);
  const failed = missing(changes, back);
  if (failed.length > 0) {
    toasts.push('warn', `Could not undo the description of ${counted(failed)}`);
  }
}

export async function setDescriptions(changes: readonly DescriptionChange[]): Promise<boolean> {
  if (changes.length === 0) return true;
  if (!(await metadataConsent.gate())) return false;
  const written = await write(changes, (change) => change.to);
  const failed = missing(changes, written);
  if (written.length === 0) {
    toasts.push('warn', `Could not change the description of ${counted(failed)}`);
    return false;
  }
  toasts.push(
    failed.length > 0 ? 'warn' : 'success',
    `Changed the description of ${counted(written)}`,
    {
      description: failed.length > 0 ? `${counted(failed)} could not be changed` : undefined,
      action: { label: 'Undo', run: () => void undo(written) }
    }
  );
  return true;
}
