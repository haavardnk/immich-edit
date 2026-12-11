<script lang="ts">
  import { Tooltip } from '@immich/ui';
  import { Popover as Bits, mergeProps } from 'bits-ui';
  import type { Snippet } from 'svelte';
  import { on } from 'svelte/events';
  import ActionSheet from '#lib/components/sheet/ActionSheet.svelte';
  import BottomSheet from '#lib/components/sheet/BottomSheet.svelte';
  import { HOVER_CLOSE_MS, HOVER_OPEN_MS } from '#lib/components/popoverTiming.ts';
  import { providePickerHost } from '#lib/components/sheet/pickerHost.ts';
  import { presence } from '#lib/components/sheet/presence.svelte.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { isTypingTarget } from '#lib/shortcuts/targets.ts';
  import { holdEscape } from '#lib/stores/overlays.ts';
  import { canFocus, focusables } from '#lib/utils/focusable.ts';
  import { rowStep } from '#lib/utils/menuRows.ts';
  import { yieldPointerKeys } from '#lib/utils/pointerFocus.ts';

  type Anchor = 'top' | 'bottom' | 'right' | 'left';
  type Align = 'start' | 'end' | 'center';
  type Appearance = 'menu' | 'panel' | 'control';

  const NAVIGATION_KEYS = new Set([
    'ArrowUp',
    'ArrowDown',
    'ArrowLeft',
    'ArrowRight',
    'Home',
    'End',
    'PageUp',
    'PageDown',
    'Tab'
  ]);

  let {
    open,
    anchor = 'bottom',
    align = 'start',
    onOpenChange,
    trigger,
    children,
    appearance = 'menu',
    contentClass = '',
    sheetClass = '',
    sheetPicker = false,
    sheetClose = 'done',
    title,
    subtitle,
    tooltip,
    tooltipDisabled,
    customAnchor,
    hover = false,
    content = $bindable(null),
    onCloseAutoFocus,
    onInteractOutside,
    onExited
  }: {
    open: boolean;
    anchor?: Anchor;
    align?: Align;
    onOpenChange: (open: boolean) => void;
    trigger?: Snippet<[Record<string, unknown>]>;
    children: Snippet;
    appearance?: Appearance;
    contentClass?: string;
    sheetClass?: string;
    sheetPicker?: boolean;
    sheetClose?: 'done' | 'icon';
    title?: string;
    subtitle?: string;
    tooltip?: string;
    tooltipDisabled?: boolean;
    customAnchor?: HTMLElement | null;
    hover?: boolean;
    content?: HTMLElement | null;
    onCloseAutoFocus?: (event: Event) => void;
    onInteractOutside?: (event: PointerEvent) => void;
    onExited?: () => void;
  } = $props();

  const appearanceClass = $derived(
    appearance === 'control'
      ? 'flex h-10 items-center gap-1 overflow-visible rounded-lg border border-hairline bg-light-100 px-1 text-dark shadow-popover'
      : 'max-h-(--bits-popover-content-available-height) overflow-y-auto rounded-md border border-hairline bg-light-100 text-dark shadow-popover dark:ring-1 dark:ring-black/20'
  );

  let tooltipOpen = $state(false);
  const sheet = presence(() => open);

  const sheetTriggerProps = $derived({
    'aria-haspopup': 'dialog',
    'aria-expanded': open,
    onclick: () => onOpenChange(!open)
  });

  providePickerHost({
    get inline() {
      return sheetPicker;
    }
  });

  $effect(() => {
    if (open) tooltipOpen = false;
  });

  $effect(() => {
    if (open && layout.mode !== 'touch') return holdEscape();
  });

  function exited(): void {
    sheet.exited();
    onExited?.();
  }

  function closeAutoFocus(event: Event): void {
    onCloseAutoFocus?.(event);
    onExited?.();
  }

  function keepNavigation(event: KeyboardEvent): void {
    if (!NAVIGATION_KEYS.has(event.key)) return;
    event.stopPropagation();
    if (appearance === 'menu') stepRows(event);
  }

  function stepRows(event: KeyboardEvent): void {
    if (!content || event.defaultPrevented || isTypingTarget(event)) return;
    const rows = focusables(content).filter((row) => canFocus(row) && row.checkVisibility());
    const at = rows.findIndex((row) => row === document.activeElement);
    const next = rowStep(event.key, at, rows.length);
    if (next === null) return;
    event.preventDefault();
    rows[next]?.focus();
  }

  $effect(() => {
    if (content) return on(content, 'keydown', keepNavigation);
  });
</script>

{#snippet tooltipTrigger(props: Record<string, unknown>)}
  <Tooltip
    text={tooltip}
    disabled={tooltipDisabled}
    bind:open={() => tooltipOpen && !open, (next) => (tooltipOpen = next && !open)}
  >
    {#snippet child({ props: tooltipProps })}
      {@render trigger?.(mergeProps(tooltipProps, props))}
    {/snippet}
  </Tooltip>
{/snippet}

{#if layout.mode === 'touch'}
  {@render tooltipTrigger(sheetTriggerProps)}
  {#if sheet.mounted && appearance === 'menu'}
    <ActionSheet
      {open}
      {onOpenChange}
      onExited={exited}
      title={title ?? 'Menu'}
      caption={title !== undefined}
      {subtitle}
      data-popover-content
    >
      {@render children()}
    </ActionSheet>
  {:else if sheet.mounted && appearance === 'panel'}
    <BottomSheet
      {open}
      {onOpenChange}
      onExited={exited}
      title={title ?? 'Options'}
      {subtitle}
      titleHidden={title === undefined}
      close={sheetClose}
      closeLabel="Close"
      detents={sheetPicker ? [{ fraction: 1 }] : undefined}
      bodyClass={sheetClass || 'px-4 py-3'}
      data-popover-content
    >
      {@render children()}
    </BottomSheet>
  {:else if sheet.mounted}
    <BottomSheet
      {open}
      {onOpenChange}
      onExited={exited}
      title={title ?? 'Options'}
      titleHidden={title === undefined}
      close="icon"
      closeLabel="Close"
      scrim="light"
      bodyClass="flex flex-wrap items-center justify-center gap-1 px-4 py-3 {sheetClass}"
      data-popover-content
    >
      {@render children()}
    </BottomSheet>
  {/if}
{:else}
  <Bits.Root bind:open={() => open, onOpenChange}>
    {#if trigger}
      <Bits.Trigger openOnHover={hover} openDelay={HOVER_OPEN_MS} closeDelay={HOVER_CLOSE_MS}>
        {#snippet child({ props })}
          {@render tooltipTrigger(yieldPointerKeys(props))}
        {/snippet}
      </Bits.Trigger>
    {/if}
    <Bits.Portal>
      <Bits.Content
        bind:ref={content}
        data-popover-content
        side={anchor}
        {customAnchor}
        {align}
        sideOffset={4}
        collisionPadding={8}
        onCloseAutoFocus={closeAutoFocus}
        {onInteractOutside}
        class="z-50 {appearanceClass} {contentClass}"
      >
        {@render children()}
      </Bits.Content>
    </Bits.Portal>
  </Bits.Root>
{/if}
