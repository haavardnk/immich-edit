<script lang="ts">
  import type { ExportPreset } from '#lib/api/exportPresets.ts';
  import MenuItem from '#lib/components/MenuItem.svelte';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import { appear } from '#lib/motion/reveal.ts';
  import { IconButton } from '@immich/ui';
  import {
    mdiCheck,
    mdiClose,
    mdiDeleteOutline,
    mdiDotsHorizontal,
    mdiPencilOutline
  } from '@mdi/js';
  import { tick } from 'svelte';

  let {
    preset,
    hidden = false,
    onrename,
    ondelete
  }: {
    preset: ExportPreset;
    hidden?: boolean;
    onrename: () => void;
    ondelete: () => void;
  } = $props();

  let open = $state(false);
  let confirming = $state(false);
  let menu = $state<HTMLElement | null>(null);
  let pending: (() => void) | null = null;

  function onOpenChange(next: boolean): void {
    open = next;
    if (!next) confirming = false;
  }

  function after(action: () => void): void {
    pending = action;
    onOpenChange(false);
  }

  async function confirm(next: boolean): Promise<void> {
    confirming = next;
    await tick();
    menu?.querySelector<HTMLElement>(next ? '[data-confirm-delete]' : '[data-delete]')?.focus();
  }

  function closeFocus(event: Event): void {
    if (pending) event.preventDefault();
  }

  function exited(): void {
    const action = pending;
    pending = null;
    action?.();
  }
</script>

<Popover
  {open}
  {onOpenChange}
  align="end"
  contentClass="w-48 py-1"
  title={preset.name}
  tooltip="Actions for {preset.name}"
  onCloseAutoFocus={closeFocus}
  onExited={exited}
>
  {#snippet trigger(props)}
    <IconButton
      {...props}
      size="tiny"
      variant="ghost"
      color="secondary"
      shape="round"
      class="shrink-0 text-dark/65 touch:size-11 {hidden ? 'invisible' : ''}"
      icon={mdiDotsHorizontal}
      title=""
      aria-label="Actions for {preset.name}"
      data-preset-actions
      aria-hidden={hidden || undefined}
      tabindex={hidden ? -1 : undefined}
    />
  {/snippet}
  <div bind:this={menu} class="flex flex-col">
    <MenuItem icon={mdiPencilOutline} label="Rename" onclick={() => after(onrename)} />
    {#if confirming}
      <div in:appear class="flex flex-col">
        <MenuRow
          icon={mdiCheck}
          label="Confirm delete"
          aria-label="Confirm delete {preset.name}"
          danger
          data-confirm-delete
          onclick={() => after(ondelete)}
        />
        <MenuItem
          icon={mdiClose}
          label="Cancel"
          data-menu-stay
          onclick={() => void confirm(false)}
        />
      </div>
    {:else}
      <div in:appear class="flex flex-col">
        <MenuItem
          icon={mdiDeleteOutline}
          label="Delete"
          data-menu-stay
          data-delete
          onclick={() => void confirm(true)}
        />
      </div>
    {/if}
  </div>
</Popover>
