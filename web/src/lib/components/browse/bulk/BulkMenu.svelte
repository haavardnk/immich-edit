<script lang="ts">
  import { bulkMenubar } from '#lib/browse/bulk/bulkMenubar.svelte.ts';
  import Popover from '#lib/components/Popover.svelte';
  import { Button, Icon } from '@immich/ui';
  import { mdiChevronDown } from '@mdi/js';
  import { mergeProps } from 'bits-ui';
  import { onDestroy, type Snippet } from 'svelte';
  import { on } from 'svelte/events';

  let {
    label,
    icon,
    disabled = false,
    canOpen = () => true,
    contentClass = 'w-72 py-1',
    children
  }: {
    label: string;
    icon: string;
    disabled?: boolean;
    canOpen?: () => boolean;
    contentClass?: string;
    children: Snippet;
  } = $props();

  let content = $state<HTMLElement | null>(null);
  let switched = false;

  const open = $derived(bulkMenubar.menu === label);

  const clickGuard = {
    onclick: (event: MouseEvent) => {
      if (switched && open) event.preventDefault();
      switched = false;
    }
  };

  const triggerProps = $derived({
    'data-bulk-menu': label,
    onpointerenter: (event: PointerEvent) => {
      if (event.pointerType !== 'mouse' || disabled || open || !canOpen()) return;
      bulkMenubar.hover(label);
      switched = bulkMenubar.menu === label;
    },
    onpointerleave: () => (switched = false)
  });

  function setOpen(next: boolean): void {
    if (next && !canOpen()) return;
    bulkMenubar.setMenu(label, next);
  }

  function step(event: KeyboardEvent): void {
    if (event.defaultPrevented) return;
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return;
    event.preventDefault();
    bulkMenubar.step(label, event.key === 'ArrowRight' ? 1 : -1);
  }

  function closeFocus(event: Event): void {
    if (bulkMenubar.menu !== null) event.preventDefault();
  }

  $effect(() => {
    if (content) return on(content, 'keydown', step);
  });

  onDestroy(() => bulkMenubar.setMenu(label, false));
</script>

<Popover
  {open}
  anchor="bottom"
  align="start"
  onOpenChange={setOpen}
  title={label}
  {contentClass}
  bind:content
  onCloseAutoFocus={closeFocus}
>
  {#snippet trigger(props)}
    <Button
      {...mergeProps(clickGuard, props, triggerProps)}
      size="small"
      variant="ghost"
      color={open ? 'primary' : 'secondary'}
      class="shrink-0 gap-1.5 px-2.5 {open ? 'bg-primary/10' : ''}"
      aria-label={label}
      {disabled}
    >
      <Icon {icon} size="16px" class="shrink-0" aria-hidden="true" />
      <span>{label}</span>
      <Icon icon={mdiChevronDown} size="14px" class="shrink-0 opacity-60" aria-hidden="true" />
    </Button>
  {/snippet}
  {@render children()}
</Popover>
