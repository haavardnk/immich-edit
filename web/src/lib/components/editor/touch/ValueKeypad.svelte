<script lang="ts">
  import TextInput from '#lib/components/TextInput.svelte';
  import { entryValue } from '#lib/components/editor/controls/sliderExpression.ts';
  import { entryText, nudgeValue } from '#lib/components/editor/controls/sliderStep.ts';
  import { isPinnable } from '#lib/editor/quickSettings.ts';
  import { preferences } from '#lib/stores/preferences.svelte.ts';
  import { valueEntry, type ValueEntryTarget } from '#lib/stores/valueEntry.svelte.ts';
  import { revealWithin, scrollParent } from '#lib/utils/scrollReveal.ts';
  import { IconButton } from '@immich/ui';
  import {
    mdiBackspaceOutline,
    mdiMinus,
    mdiPinOffOutline,
    mdiPinOutline,
    mdiPlus,
    mdiPlusMinus
  } from '@mdi/js';
  import { tick, untrack } from 'svelte';
  import KeyGrid from './KeyGrid.svelte';
  import { KEYPAD_PANEL, keepFocus, keypadDismiss } from './keypadPanel';
  import { pressKey, type KeypadKey, type KeypadText } from './keypadText';

  const REVEAL_MARGIN = 8;

  let { target }: { target: ValueEntryTarget } = $props();

  let entry = $state<KeypadText>(
    untrack(() => ({ text: entryText(target.start, target.range), fresh: true }))
  );
  let hardware = $state(false);
  let field = $state<HTMLInputElement | null>(null);
  let shown = untrack(() => target.start);
  const { label, range } = $derived(target);
  const setting = $derived(target.setting && isPinnable(target.setting) ? target.setting : null);
  const pinned = $derived(setting !== null && preferences.isPinned(setting));
  const hint = $derived(`${range.format(range.min)} … ${range.format(range.max)}`);

  $effect(() => {
    if (field) untrack(place);
  });

  $effect(() => {
    const owner = target.owner;
    const scroller = scrollParent(owner);
    if (!scroller) return;
    const observer = new ResizeObserver(() => revealWithin(owner, scroller, REVEAL_MARGIN));
    observer.observe(scroller);
    return () => observer.disconnect();
  });

  function place(): void {
    if (!field) return;
    field.focus({ preventScroll: true });
    if (entry.fresh) field.select();
    else field.setSelectionRange(field.value.length, field.value.length);
  }

  function render(text: string): void {
    const value = entryValue(text, target.start, range);
    if (value === null || value === shown) return;
    shown = value;
    target.live(value);
  }

  function show(next: KeypadText): void {
    entry = next;
    render(next.text);
    void tick().then(place);
  }

  function press(key: KeypadKey): void {
    show(pressKey(entry, key));
  }

  function reset(): void {
    show({ text: entryText(target.resetValue, range), fresh: true });
  }

  function nudge(steps: number): void {
    const next = nudgeValue(shown, range, steps, 'fine');
    show({ text: entryText(next, range), fresh: true });
  }

  function onFieldInput(e: Event): void {
    const text = (e.currentTarget as HTMLInputElement).value;
    entry = { text, fresh: false };
    render(text);
  }

  function onFieldKey(e: KeyboardEvent): void {
    if (e.key === 'Enter') {
      e.preventDefault();
      valueEntry.close(true);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      valueEntry.close(false);
    } else {
      hardware = true;
    }
  }
  function inEntry(node: Node): boolean {
    return (
      target.owner.contains(node) ||
      (node instanceof Element && node.closest('[data-tray-handle]') !== null)
    );
  }
</script>

<section
  aria-label="{label} keypad"
  class={KEYPAD_PANEL}
  {@attach keypadDismiss(valueEntry.close, inEntry)}
>
  <div class="flex items-center gap-2 pb-2">
    {#if setting}
      {@const id = setting}
      <IconButton
        size="large"
        variant="ghost"
        color={pinned ? 'primary' : 'secondary'}
        class="size-10 shrink-0 rounded-xl {pinned ? 'bg-primary/15' : 'bg-light-200'}"
        icon={pinned ? mdiPinOffOutline : mdiPinOutline}
        title={pinned ? `Unpin ${label}` : `Pin ${label} to Quick`}
        aria-label={pinned ? `Unpin ${label}` : `Pin ${label} to Quick`}
        onpointerdown={keepFocus}
        onclick={() => void preferences.togglePin(id)}
      />
    {/if}
    <IconButton
      size="large"
      variant="ghost"
      color="secondary"
      class="size-10 shrink-0 rounded-xl bg-light-200"
      icon={mdiMinus}
      title="Decrease {label}"
      aria-label="Decrease {label}"
      onpointerdown={keepFocus}
      onclick={() => nudge(-1)}
    />
    <TextInput
      bind:ref={field}
      inputmode="none"
      autocomplete="off"
      spellcheck="false"
      class="h-10 flex-1 rounded-xl bg-light-100! outline-2 outline-primary [&_input]:px-3 [&_input]:selection:bg-primary/30 [&_input]:font-mono [&_input]:text-base [&_input]:tabular-nums"
      aria-label="{label} value"
      value={entry.text}
      oninput={onFieldInput}
      onkeydown={onFieldKey}
    />
    <IconButton
      size="large"
      variant="ghost"
      color="secondary"
      class="size-10 shrink-0 rounded-xl bg-light-200"
      icon={mdiPlus}
      title="Increase {label}"
      aria-label="Increase {label}"
      onpointerdown={keepFocus}
      onclick={() => nudge(1)}
    />
  </div>
  {#if !hardware}
    <KeyGrid
      class="pb-2"
      side={[
        { label: 'Delete', icon: mdiBackspaceOutline, press: () => press('back') },
        { label: 'Toggle sign', icon: mdiPlusMinus, press: () => press('sign') },
        { label: '.', name: 'Decimal point', press: () => press('.') }
      ]}
      first={{ label: 'Reset', small: true, press: reset }}
      tail={{ hint }}
      digit={press}
      done={() => valueEntry.close(true)}
    />
  {/if}
</section>
