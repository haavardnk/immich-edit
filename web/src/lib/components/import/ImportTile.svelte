<script lang="ts">
  import { TILE_ICONS } from '#lib/import/tileIcons.ts';
  import type { ShotProgress } from '#lib/import/run.svelte.ts';
  import { shotLabel, type ImportItem } from '#lib/import/shots.ts';
  import { tilePicture } from '#lib/import/tilePicture.svelte.ts';
  import TileCheck from '#lib/components/browse/tile/TileCheck.svelte';
  import TileVideoBadge from '#lib/components/browse/tile/TileVideoBadge.svelte';
  import { pickByCheck, pickByModifier } from '#lib/browse/tileClick.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { Icon } from '@immich/ui';
  import { mdiCheck, mdiClose, mdiImageOutline } from '@mdi/js';

  let {
    item,
    checked = false,
    preview = null,
    current = false,
    progress = null,
    onCheck,
    onActivate,
    onOpen,
    onHover
  }: {
    item: ImportItem;
    checked?: boolean;
    preview?: boolean | null;
    current?: boolean;
    progress?: ShotProgress | null;
    onCheck?: (extend: boolean) => void;
    onActivate?: () => void;
    onOpen?: () => void;
    onHover?: (over: boolean) => void;
  } = $props();

  const picture = tilePicture(() => item);
  const label = $derived(shotLabel(item));
  const marked = $derived(preview ?? checked);
  const dimmed = $derived(
    progress ? progress.state === 'waiting' || progress.state === 'failed' : !marked
  );
  const known = $derived(
    item.known === 'known' ? 'In Immich' : item.known === 'trashed' ? 'In trash' : null
  );
  const badge =
    'flex h-5 max-w-full items-center gap-1 rounded-full bg-black/55 px-1.5 text-micro font-medium text-white';

  const pick = { onRange: () => onCheck?.(true), onToggle: () => onCheck?.(false) };

  function onclick(event: MouseEvent): void {
    if (pickByModifier(event, pick)) return;
    if (event.detail === 0 || layout.mode === 'touch') onOpen?.();
    else onActivate?.();
  }
</script>

<div
  role="group"
  aria-label={label}
  data-import-tile={item.id}
  data-state={progress?.state}
  data-range-preview={marked !== checked || undefined}
  onpointerenter={() => onHover?.(true)}
  onpointerleave={() => onHover?.(false)}
  class="no-callout group relative h-full w-full overflow-hidden bg-light-100"
>
  {#snippet face()}
    {#if picture.src}
      <img
        in:appear
        src={picture.src}
        alt=""
        draggable="false"
        class="h-full w-full object-cover transition-opacity duration-base {dimmed
          ? 'opacity-35'
          : ''}"
      />
    {:else if picture.missing}
      <span
        class="flex h-full w-full flex-col items-center justify-center gap-1 px-2 text-dark/65"
        class:opacity-50={dimmed}
      >
        <Icon icon={mdiImageOutline} size="20px" aria-hidden="true" />
        <span class="max-w-full truncate text-caption">{item.name}</span>
      </span>
    {/if}
  {/snippet}
  {#if progress}
    {@render face()}
  {:else}
    <button
      type="button"
      aria-label={label}
      aria-current={current || undefined}
      class="block h-full w-full outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-inset"
      {onclick}
      ondblclick={onOpen}
    >
      {@render face()}
    </button>
  {/if}
  {#if current && !progress}
    <div
      transition:appear
      class="pointer-events-none absolute inset-0 ring-2 ring-primary ring-inset"
      aria-hidden="true"
    ></div>
  {/if}
  {#if progress}
    {#if progress.state === 'copied' || progress.state === 'failed'}
      <span
        in:appear
        role="img"
        aria-label={progress.state === 'copied' ? 'Copied' : 'Failed'}
        class="pointer-events-none absolute top-2 left-2 flex size-5 items-center justify-center rounded-full text-black {progress.state ===
        'copied'
          ? 'bg-success'
          : 'bg-danger'}"
      >
        <Icon
          icon={progress.state === 'copied' ? mdiCheck : mdiClose}
          size="14px"
          aria-hidden="true"
        />
      </span>
    {:else if progress.state === 'copying'}
      <div
        transition:appear
        class="absolute inset-x-2 bottom-2 h-1 overflow-hidden rounded-full bg-white/35"
      >
        <div
          class="h-full rounded-full bg-primary transition-[width] duration-base"
          style:width="{progress.progress * 100}%"
        ></div>
      </div>
    {/if}
  {:else}
    <TileCheck
      {marked}
      pressed={checked}
      label="{checked ? 'Leave out' : 'Select'} {label}"
      class="touch:before:absolute touch:before:-inset-3"
      onclick={(event) => pickByCheck(event, pick)}
    />
  {/if}
  {#if item.video}
    <div class="pointer-events-none absolute top-2 right-2 text-white">
      <TileVideoBadge duration={item.seconds === null ? null : item.seconds * 1000} />
    </div>
  {/if}
  <div
    class="pointer-events-none absolute inset-x-2 flex flex-col items-end gap-1 transition-[bottom] duration-base {progress?.state ===
    'copying'
      ? 'bottom-4'
      : 'bottom-2'}"
  >
    {#if item.pair}
      <span class={badge}><span class="truncate">RAW + JPEG</span></span>
    {/if}
    {#if known && !progress}
      <span class={badge}>
        <Icon icon={TILE_ICONS[item.known]} size="12px" aria-hidden="true" /><span class="truncate">
          {known}
        </span>
      </span>
    {/if}
  </div>
</div>
