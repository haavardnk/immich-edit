<script lang="ts">
  import type { AssetFace } from '#lib/api/faces.ts';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import TruncationTooltip from '#lib/components/TruncationTooltip.svelte';
  import MaskPersonAvatar from '#lib/components/editor/MaskPersonAvatar.svelte';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import {
    everyoneCaption,
    everyoneName,
    faceName,
    peoplePick,
    pickableFaces,
    UNNAMED_CAPTION
  } from '#lib/panels/maskPeople.ts';
  import type { ToolPick } from '#lib/panels/maskToolCatalog.ts';
  import { mergeProps } from 'bits-ui';

  let {
    assetId,
    faces,
    busy,
    onpick
  }: {
    assetId: string | null;
    faces: AssetFace[];
    busy: boolean;
    onpick: (pick: ToolPick) => void;
  } = $props();

  const caption = 'hidden truncate text-label text-dark/75 touch:block';

  const people = $derived(pickableFaces(faces));
</script>

<MenuRow
  aria-label={everyoneName(people.length)}
  class="touch:h-15"
  disabled={busy}
  onclick={() => onpick(peoplePick())}
>
  <MaskPersonAvatar {assetId} face={null} />
  <span class="flex min-w-0 flex-auto flex-col">
    <span class="truncate">Everyone</span>
    {#if people.length > 0}
      <span class={caption} transition:appear>{everyoneCaption(people.length)}</span>
    {/if}
  </span>
  {#if people.length > 0}
    <span class="shrink-0 text-micro text-dark/65 touch:hidden" transition:appear>
      {people.length}
    </span>
  {/if}
</MenuRow>
{#if people.length > 0}
  <div class="flex flex-col" transition:reveal>
    <div class="my-1 border-t border-hairline touch:hidden"></div>
    {#each people as face (face.face_id)}
      <TruncationTooltip text={face.label}>
        {#snippet child({ props })}
          <MenuRow
            {...mergeProps(props, { onclick: () => onpick(peoplePick(face)) })}
            aria-label={faceName(face)}
            class="touch:h-15"
            disabled={busy}
          >
            <MaskPersonAvatar {assetId} {face} />
            <span class="flex min-w-0 flex-auto flex-col">
              <span data-truncate class="truncate">{face.label}</span>
              {#if !face.named}
                <span class={caption}>{UNNAMED_CAPTION}</span>
              {/if}
            </span>
          </MenuRow>
        {/snippet}
      </TruncationTooltip>
    {/each}
  </div>
{/if}
