<script lang="ts">
  import TruncationTooltip from '#lib/components/TruncationTooltip.svelte';
  import { appear } from '#lib/motion/reveal.ts';
  import { Badge, Button, Icon } from '@immich/ui';
  import { mdiCheck } from '@mdi/js';
  import { mergeProps } from 'bits-ui';
  import type { Snippet } from 'svelte';

  let {
    name,
    details,
    current,
    isDefault = false,
    element = $bindable(null),
    summary = plain,
    heading,
    badge,
    actions,
    onapply
  }: {
    name: string;
    details: string;
    current: boolean;
    isDefault?: boolean;
    element?: HTMLElement | null;
    summary?: Snippet;
    heading?: Snippet;
    badge?: Snippet;
    actions?: Snippet;
    onapply: () => void;
  } = $props();

  const uid = $props.id();
</script>

{#snippet plain()}{details}{/snippet}

<div
  bind:this={element}
  class="flex min-h-11 items-center gap-2.5 ps-3 pe-1 transition-colors duration-fast touch:min-h-15 touch:gap-3 touch:ps-4 {current
    ? 'bg-primary/10'
    : 'hover:bg-light-950/5'}"
>
  <span class="flex w-4 shrink-0 justify-center text-primary touch:w-5" aria-hidden="true">
    {#if current}
      <span in:appear class="flex"><Icon icon={mdiCheck} size="16px" /></span>
    {/if}
  </span>
  {#if heading}
    <div class="flex min-w-0 flex-1 py-1.5">{@render heading()}</div>
  {:else}
    <div in:appear class="flex min-w-0 flex-1 items-center gap-2.5 touch:gap-3">
      <TruncationTooltip text="{name}: {details}">
        {#snippet child({ props })}
          <Button
            {...mergeProps(props, {
              onclick: onapply,
              'aria-describedby': isDefault ? `${uid}-summary ${uid}-default` : `${uid}-summary`
            })}
            type="button"
            size="tiny"
            variant="ghost"
            color="secondary"
            class="h-auto min-w-0 flex-1 flex-col items-stretch gap-0 rounded-none px-0 py-1.5 text-start font-normal hover:bg-transparent touch:py-2"
            aria-current={current ? 'true' : undefined}
          >
            <span data-truncate class="block truncate text-xs text-dark touch:text-body">
              {name}
            </span>
            <span
              id="{uid}-summary"
              data-truncate
              aria-hidden="true"
              class="block truncate text-micro text-dark/65 touch:text-xs"
            >
              {@render summary()}
            </span>
          </Button>
        {/snippet}
      </TruncationTooltip>
      {#if isDefault}
        <span id="{uid}-default" transition:appear class="flex shrink-0">
          <Badge size="tiny" color="primary">Default</Badge>
        </span>
      {/if}
      {@render badge?.()}
    </div>
  {/if}
  {@render actions?.()}
</div>
