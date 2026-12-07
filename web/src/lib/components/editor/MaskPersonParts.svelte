<script lang="ts">
  import { lockedAria } from '#lib/actions/lockedAria.ts';
  import type { AssetFace } from '#lib/api/faces.ts';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import MaskPersonAvatar from '#lib/components/editor/MaskPersonAvatar.svelte';
  import { partPick, silhouetteCaption, WHOLE_PERSON } from '#lib/panels/maskParts.ts';
  import { peoplePick } from '#lib/panels/maskPeople.ts';
  import { PEOPLE_LOCKED, PEOPLE_MODEL, type ToolPick } from '#lib/panels/maskToolCatalog.ts';
  import type { PartsGroup } from '#lib/types/masks.ts';
  import { Icon } from '@immich/ui';
  import { mdiAccountOutline } from '@mdi/js';

  let {
    assetId,
    face,
    peopleMasks,
    parts,
    busy,
    onpick
  }: {
    assetId: string | null;
    face: AssetFace | null;
    peopleMasks: boolean;
    parts: PartsGroup[];
    busy: boolean;
    onpick: (pick: ToolPick) => void;
  } = $props();

  const uid = $props.id();

  const locked = $derived(!peopleMasks);

  function cellClass(index: number, count: number): string {
    const lastRow = index >= count - (count % 2 || 2);
    return [
      'touch:h-11 touch:text-body',
      index % 2 === 0 ? 'touch:border-r' : '',
      lastRow ? 'touch:border-b-0' : ''
    ].join(' ');
  }
</script>

<MenuRow
  class="touch:h-15 touch:border-b-0"
  aria-label={locked ? `${WHOLE_PERSON} ${PEOPLE_MODEL}` : undefined}
  disabled={busy && !locked}
  {@attach lockedAria(locked)}
  onclick={() => onpick(locked ? PEOPLE_LOCKED : peoplePick(face ?? undefined))}
>
  <Icon
    icon={mdiAccountOutline}
    size="14px"
    class="shrink-0 opacity-70 touch:hidden"
    aria-hidden="true"
  />
  <span class="hidden touch:contents">
    <MaskPersonAvatar {assetId} {face} />
  </span>
  <span class="flex min-w-0 flex-auto flex-col">
    <span class="truncate {locked ? 'text-dark/65' : ''}">{WHOLE_PERSON}</span>
    <span class="hidden truncate text-label text-dark/75 touch:block">
      {locked ? PEOPLE_MODEL : silhouetteCaption(face)}
    </span>
  </span>
  {#if locked}
    <span class="shrink-0 text-micro text-dark/75 touch:hidden">{PEOPLE_MODEL}</span>
  {/if}
</MenuRow>
<div class="my-1 border-t border-hairline touch:hidden"></div>
{#each parts as group (group.id)}
  <div class="flex flex-col" role="group" aria-labelledby="{uid}-{group.id}">
    <span
      id="{uid}-{group.id}"
      class="section-label px-3 pt-1.5 pb-1 text-dark/65 touch:border-y touch:border-hairline touch:px-4 touch:pt-3 touch:pb-1.5"
    >
      {group.name}
    </span>
    <div class="flex flex-col touch:grid touch:grid-cols-2">
      {#each group.parts as part, index (part.id)}
        <MenuRow
          label={part.name}
          class={cellClass(index, group.parts.length)}
          disabled={busy}
          onclick={() => onpick(partPick(part.id, face))}
        />
      {/each}
    </div>
  </div>
{/each}
