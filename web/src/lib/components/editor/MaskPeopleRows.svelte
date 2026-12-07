<script lang="ts">
  import { lockedAria } from '#lib/actions/lockedAria.ts';
  import type { AssetFace } from '#lib/api/faces.ts';
  import MenuFlyout from '#lib/components/MenuFlyout.svelte';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import TruncationTooltip from '#lib/components/TruncationTooltip.svelte';
  import MaskPersonAvatar from '#lib/components/editor/MaskPersonAvatar.svelte';
  import MaskPersonParts from '#lib/components/editor/MaskPersonParts.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { appear, reveal } from '#lib/motion/reveal.ts';
  import {
    everyoneCaption,
    everyoneName,
    faceName,
    peoplePick,
    pickableFaces,
    UNNAMED_CAPTION
  } from '#lib/panels/maskPeople.ts';
  import { PARTS_OFFER, type ToolPick } from '#lib/panels/maskToolCatalog.ts';
  import type { PartsGroup } from '#lib/types/masks.ts';
  import { Icon } from '@immich/ui';
  import { mdiChevronRight, mdiDownloadOutline } from '@mdi/js';
  import { mergeProps } from 'bits-ui';

  let {
    assetId,
    faces,
    busy,
    peopleMasks,
    parts = [],
    offerParts = false,
    onpick,
    onopen,
    ondismiss
  }: {
    assetId: string | null;
    faces: AssetFace[];
    busy: boolean;
    peopleMasks: boolean;
    parts?: PartsGroup[];
    offerParts?: boolean;
    onpick: (pick: ToolPick) => void;
    onopen?: (face: AssetFace | null) => void;
    ondismiss?: () => void;
  } = $props();

  const EVERYONE = 'everyone';

  const caption = 'hidden truncate text-label text-dark/75 touch:block';

  let openRow = $state<string | null>(null);

  const people = $derived(pickableFaces(faces));
  const drills = $derived(parts.length > 0);
  const flyouts = $derived(drills && layout.mode !== 'touch');

  function keyOf(face: AssetFace | null): string {
    return face?.face_id ?? EVERYONE;
  }

  function rowChange(face: AssetFace | null): (next: boolean) => void {
    const key = keyOf(face);
    return (next) => {
      if (next) openRow = key;
      else if (openRow === key) openRow = null;
    };
  }

  function choose(face: AssetFace | null): void {
    if (drills) onopen?.(face);
    else onpick(peoplePick(face ?? undefined));
  }
</script>

{#snippet everyoneBody()}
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
{/snippet}

{#snippet faceBody(face: AssetFace)}
  <MaskPersonAvatar {assetId} {face} />
  <span class="flex min-w-0 flex-auto flex-col">
    <span data-truncate class="truncate">{face.label}</span>
    {#if !face.named}
      <span class={caption}>{UNNAMED_CAPTION}</span>
    {/if}
  </span>
{/snippet}

{#snippet body(face: AssetFace | null)}
  {#if face}
    {@render faceBody(face)}
  {:else}
    {@render everyoneBody()}
  {/if}
{/snippet}

{#snippet drillChevron()}
  {#if drills}
    <Icon icon={mdiChevronRight} size="20px" class="shrink-0 opacity-70" aria-hidden="true" />
  {/if}
{/snippet}

{#snippet entry(face: AssetFace | null, name: string)}
  {#if flyouts}
    <MenuFlyout
      open={openRow === keyOf(face)}
      onOpenChange={rowChange(face)}
      onDismiss={ondismiss}
      label={name}
      truncationTooltip={face?.label}
      disabled={busy}
      anchor="left"
      contentClass="flex w-48 flex-col py-1"
    >
      {#snippet rowContent()}
        {@render body(face)}
      {/snippet}
      <div class="flex max-h-[28rem] flex-col overflow-y-auto" data-parts-list>
        <MaskPersonParts {assetId} {face} {peopleMasks} {parts} {busy} {onpick} />
      </div>
    </MenuFlyout>
  {:else if face}
    <TruncationTooltip text={face.label}>
      {#snippet child({ props })}
        <MenuRow
          {...mergeProps(props, { onclick: () => choose(face) })}
          aria-label={name}
          class="touch:h-15"
          disabled={busy}
          data-menu-stay={drills ? '' : undefined}
        >
          {@render faceBody(face)}
          {@render drillChevron()}
        </MenuRow>
      {/snippet}
    </TruncationTooltip>
  {:else}
    <MenuRow
      aria-label={name}
      class="touch:h-15"
      disabled={busy}
      data-menu-stay={drills ? '' : undefined}
      onclick={() => choose(null)}
    >
      {@render everyoneBody()}
      {@render drillChevron()}
    </MenuRow>
  {/if}
{/snippet}

{@render entry(null, everyoneName(people.length))}
{#if people.length > 0}
  <div
    class="flex flex-col touch:not-last:[&>[data-menu-row]:last-child]:border-b"
    transition:reveal
  >
    <div class="my-1 border-t border-hairline touch:hidden"></div>
    {#each people as face (face.face_id)}
      {@render entry(face, faceName(face))}
    {/each}
  </div>
{/if}
{#if offerParts}
  <div class="flex flex-col" transition:reveal>
    <div class="my-1 border-t border-hairline touch:hidden"></div>
    <MenuRow
      aria-label={PARTS_OFFER.name}
      class="h-auto py-1 touch:h-15"
      {@attach lockedAria(true)}
      onclick={() => onpick(PARTS_OFFER.pick)}
    >
      <MaskPersonAvatar {assetId} face={null} icon={PARTS_OFFER.icon} muted />
      <span class="flex min-w-0 flex-auto flex-col">
        <span class="truncate text-dark/65">{PARTS_OFFER.label}</span>
        <span class="truncate text-micro text-dark/65 touch:text-label touch:text-warning">
          {PARTS_OFFER.hint}
        </span>
      </span>
      <Icon
        icon={mdiDownloadOutline}
        size="14px"
        class="shrink-0 opacity-70 touch:size-5"
        aria-hidden="true"
      />
    </MenuRow>
  </div>
{/if}
