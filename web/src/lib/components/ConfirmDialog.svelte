<script lang="ts">
  import Dialog from '#lib/components/Dialog.svelte';
  import { Button } from '@immich/ui';
  import type { Snippet } from 'svelte';

  let {
    title,
    confirmLabel,
    color = 'primary',
    initialFocus = 'confirm',
    onConfirm,
    onCancel,
    leading,
    children
  }: {
    title: string;
    confirmLabel: string;
    color?: 'primary' | 'danger';
    initialFocus?: 'confirm' | 'cancel';
    onConfirm: () => void;
    onCancel: () => void;
    leading?: Snippet;
    children: Snippet;
  } = $props();

  let confirmButton = $state<HTMLElement | null>(null);
  let cancelButton = $state<HTMLElement | null>(null);

  $effect(() => (initialFocus === 'cancel' ? cancelButton : confirmButton)?.focus());
</script>

<Dialog {title} onClose={onCancel}>
  {#snippet footer()}
    <div class="flex w-full justify-end gap-2">
      {#if leading}
        <div class="mr-auto">{@render leading()}</div>
      {/if}
      <Button
        bind:ref={cancelButton}
        size="tiny"
        variant="ghost"
        color="secondary"
        onclick={onCancel}
      >
        Cancel
      </Button>
      <Button bind:ref={confirmButton} size="tiny" {color} onclick={onConfirm}>
        {confirmLabel}
      </Button>
    </div>
  {/snippet}

  <div class="flex flex-col gap-2 text-xs text-dark/80">
    {@render children()}
  </div>
</Dialog>
