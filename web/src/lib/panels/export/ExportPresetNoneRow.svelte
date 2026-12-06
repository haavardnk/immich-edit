<script lang="ts">
  import { appear } from '#lib/motion/reveal.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiCheck } from '@mdi/js';

  let { current, onapply }: { current: boolean; onapply: () => void } = $props();

  const uid = $props.id();
</script>

<div
  class="flex min-h-11 items-center gap-2.5 ps-3 pe-1 transition-colors duration-fast touch:min-h-15 touch:gap-3 touch:ps-4 {current
    ? 'bg-primary/10'
    : 'hover:bg-light-950/5'}"
>
  <span class="flex w-4 shrink-0 justify-center text-primary touch:w-5" aria-hidden="true">
    {#if current}
      <span in:appear class="flex"><Icon icon={mdiCheck} size="16px" /></span>
    {/if}
  </span>
  <Button
    type="button"
    size="tiny"
    variant="ghost"
    color="secondary"
    class="h-auto min-w-0 flex-1 flex-col items-stretch gap-0 rounded-none px-0 py-1.5 text-start font-normal hover:bg-transparent touch:py-2"
    aria-current={current ? 'true' : undefined}
    aria-describedby="{uid}-summary"
    onclick={onapply}
  >
    <span class="block truncate text-xs text-dark touch:text-body">No preset</span>
    <span
      id="{uid}-summary"
      aria-hidden="true"
      class="block truncate text-micro text-dark/65 touch:text-xs"
    >
      App default settings
    </span>
  </Button>
</div>
