<script lang="ts">
  import { lockedAria } from '#lib/actions/lockedAria.ts';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import { parentFlyout, provideFlyoutHold } from '#lib/components/menuFlyoutHold.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { firstFocusable } from '#lib/utils/focusable.ts';
  import { isTruncated } from '#lib/utils/truncation.ts';
  import { Icon } from '@immich/ui';
  import { mdiChevronRight } from '@mdi/js';
  import { mergeProps } from 'bits-ui';
  import type { Snippet } from 'svelte';
  import { createAttachmentKey } from 'svelte/attachments';
  import { on } from 'svelte/events';

  let {
    open,
    onOpenChange,
    icon,
    label,
    title,
    subtitle,
    disabled = false,
    locked = false,
    onLocked,
    onDismiss,
    appearance = 'menu',
    anchor = 'right',
    contentClass,
    customAnchor,
    rowContent,
    truncationTooltip,
    children
  }: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    icon?: string;
    label: string;
    title?: string;
    subtitle?: string;
    disabled?: boolean;
    locked?: boolean;
    onLocked?: () => void;
    onDismiss?: () => void;
    appearance?: 'menu' | 'panel';
    anchor?: 'right' | 'left';
    contentClass: string;
    customAnchor?: HTMLElement | null;
    rowContent?: Snippet;
    truncationTooltip?: string;
    children: Snippet;
  } = $props();

  let row = $state<HTMLElement | null>(null);
  let content = $state<HTMLElement | null>(null);
  let truncated = $state(false);
  let held = 0;

  const parent = parentFlyout();

  provideFlyoutHold({
    hold: () => {
      held += 1;
      return () => {
        held -= 1;
        if (held === 0 && open && !engaged()) onOpenChange(false);
      };
    }
  });

  function engaged(): boolean {
    return [row, content].some(
      (node) => !!node && (node.matches(':hover') || node.contains(document.activeElement))
    );
  }

  function change(next: boolean): void {
    if (next || held === 0) onOpenChange(next);
  }

  function measure(event: Event): void {
    if (event.currentTarget instanceof Element) truncated = isTruncated(event.currentTarget);
  }

  const measuring = { onpointerenter: measure, onfocus: measure };

  const rowProps = {
    onclick: () => requestAnimationFrame(() => open && focusInside()),
    onkeydown: rowKeydown,
    [createAttachmentKey()]: (node: HTMLElement) => void (row = node)
  };

  function focusInside(): void {
    if (!content || content.contains(document.activeElement)) return;
    (content.querySelector<HTMLElement>('input') ?? firstFocusable(content))?.focus();
  }

  function rowKeydown(event: KeyboardEvent): void {
    if (event.key !== 'ArrowRight') return;
    event.preventDefault();
    if (open) focusInside();
    else onOpenChange(true);
  }

  function caretMoves(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement)) {
      return false;
    }
    return target.selectionStart !== 0 || target.selectionEnd !== 0;
  }

  function back(event: KeyboardEvent): void {
    if (event.key !== 'ArrowLeft' || event.defaultPrevented || caretMoves(event.target)) return;
    event.preventDefault();
    onOpenChange(false);
  }

  function outside(event: PointerEvent): void {
    const target = event.target instanceof Element ? event.target : null;
    if (!target?.closest('[data-popover-content]')) onDismiss?.();
  }

  function closeFocus(event: Event): void {
    event.preventDefault();
    const active = document.activeElement;
    const lost = !active || active === document.body;
    if (lost || content?.contains(active)) row?.focus();
  }

  $effect(() => {
    if (content) return on(content, 'keydown', back);
  });

  $effect(() => {
    if (open && parent) return parent.hold();
  });
</script>

{#snippet chevron()}
  <Icon icon={mdiChevronRight} size="14px" class="shrink-0 opacity-70" aria-hidden="true" />
{/snippet}

{#if locked}
  <MenuRow
    {icon}
    {label}
    aria-label={label}
    class="opacity-50"
    {@attach lockedAria(true)}
    {disabled}
    onclick={() => onLocked?.()}
  >
    {@render chevron()}
  </MenuRow>
{:else if layout.mode === 'touch'}
  <MenuRow {icon} {label} aria-label={label} {disabled} onclick={() => onOpenChange(true)}>
    {@render chevron()}
  </MenuRow>
{:else}
  <Popover
    {open}
    onOpenChange={change}
    {anchor}
    align="start"
    {appearance}
    {contentClass}
    {customAnchor}
    hover={!disabled}
    tooltip={truncationTooltip}
    tooltipDisabled={!truncated}
    bind:content
    onCloseAutoFocus={closeFocus}
    onInteractOutside={outside}
  >
    {#snippet trigger(props)}
      <MenuRow
        {...mergeProps(measuring, props, rowProps)}
        icon={rowContent ? undefined : icon}
        label={rowContent ? undefined : label}
        aria-label={label}
        pressed={open}
        {disabled}
      >
        {@render rowContent?.()}
        {@render chevron()}
      </MenuRow>
    {/snippet}
    {#if title}
      <div class="flex items-baseline gap-2 border-b border-hairline px-3 py-2">
        <span class="text-xs font-medium text-dark">{title}</span>
        {#if subtitle}
          <span class="text-caption text-dark/65">{subtitle}</span>
        {/if}
      </div>
      <div class="max-h-[28rem] overflow-y-auto">
        {@render children()}
      </div>
    {:else}
      {@render children()}
    {/if}
  </Popover>
{/if}
