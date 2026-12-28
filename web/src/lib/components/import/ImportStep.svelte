<script lang="ts">
  import { Icon } from '@immich/ui';

  let {
    icon,
    title,
    done,
    total,
    text
  }: { icon: string; title: string; done: number; total: number; text: string } = $props();
</script>

<div class="border-b border-hairline pb-3">
  <div class="flex items-center gap-2">
    <Icon {icon} size="16px" class="shrink-0 text-primary" aria-hidden="true" />
    <h2 class="min-w-0 flex-1 truncate text-label font-semibold text-light-950">{title}</h2>
    <span class="text-caption text-dark/65 tabular-nums">{done} of {total}</span>
  </div>
  <div
    role="progressbar"
    aria-label={title}
    aria-valuemin={0}
    aria-valuemax={total}
    aria-valuenow={done}
    class="mt-2 h-0.5 overflow-hidden rounded-full bg-light-200"
  >
    <div
      class="h-full rounded-full bg-primary transition-[width] duration-base"
      style:width="{total > 0 ? (done / total) * 100 : 0}%"
    ></div>
  </div>
  <p class="mt-2 text-caption text-dark/65 tabular-nums">{text}</p>
</div>
