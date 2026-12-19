<script lang="ts">
  import { coverageOf, rejectMark } from '#lib/browse/bulk/bulkMarks.ts';
  import HdrTag from '#lib/components/HdrTag.svelte';
  import { Icon } from '@immich/ui';

  const rejectedMark = rejectMark(coverageOf(true));

  let {
    badge,
    caption,
    rejected = false,
    focused = false,
    hdr = false
  }: {
    badge?: string;
    caption?: string;
    rejected?: boolean;
    focused?: boolean;
    hdr?: boolean;
  } = $props();
</script>

{#if badge !== undefined || rejected}
  <div class="pointer-events-none absolute top-2 left-2 z-10 flex items-center gap-1">
    {#if badge !== undefined}
      <span
        class="min-w-6 rounded-full border px-1.5 text-center text-caption leading-5 font-semibold shadow-md backdrop-blur-sm {focused
          ? 'border-primary bg-primary text-neutral-950'
          : 'border-white/20 bg-neutral-950/85 text-white/90'}"
      >
        {badge}
      </span>
    {/if}
    {#if caption}
      <span
        class="rounded-md border border-white/20 bg-neutral-950/85 px-1.5 text-caption leading-5 font-semibold text-white/90 shadow-md backdrop-blur-sm"
      >
        {caption}
      </span>
    {/if}
    {#if hdr}
      <HdrTag class="shadow-md" />
    {/if}
    {#if rejected}
      <span
        role="img"
        aria-label="Rejected"
        class="grid size-[22px] place-items-center rounded-full border border-white/20 bg-neutral-950/85 shadow-md {rejectedMark.tone}"
      >
        <Icon icon={rejectedMark.icon} size="16px" aria-hidden="true" />
      </span>
    {/if}
  </div>
{/if}
