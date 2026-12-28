<script lang="ts">
  import { Icon } from '@immich/ui';
  import {
    mdiAlertCircleOutline,
    mdiAlertOutline,
    mdiCheckCircleOutline,
    mdiInformationOutline
  } from '@mdi/js';
  import type { Snippet } from 'svelte';

  type Tone = 'danger' | 'warning' | 'info' | 'success';

  let {
    color = 'danger',
    title,
    message,
    class: className,
    children
  }: {
    color?: Tone;
    title?: string;
    message?: string | readonly string[];
    class?: string;
    children?: Snippet;
  } = $props();

  const icons: Record<Tone, string> = {
    danger: mdiAlertCircleOutline,
    warning: mdiAlertOutline,
    info: mdiInformationOutline,
    success: mdiCheckCircleOutline
  };

  const tones: Record<Tone, string> = {
    danger: 'border-danger-500/25 bg-danger-500/10 text-danger-800',
    warning: 'border-warning-500/25 bg-warning-500/10 text-warning-800',
    info: 'border-info-500/25 bg-info-500/10 text-info-800',
    success: 'border-success-500/25 bg-success-500/10 text-success-800'
  };

  const paragraphs = $derived(typeof message === 'string' ? [message] : (message ?? []));
</script>

<div
  role={color === 'danger' ? 'alert' : 'status'}
  class="flex items-start gap-2 rounded-lg border px-2.5 py-1.5 text-caption leading-snug {tones[
    color
  ]} {className ?? ''}"
>
  <Icon icon={icons[color]} size="14px" class="mt-px flex-none" aria-hidden />
  <div class="flex-1 space-y-1.5 wrap-anywhere">
    {#if title}
      <p class="font-semibold">{title}</p>
    {/if}
    {#each paragraphs as paragraph (paragraph)}
      <p>{paragraph}</p>
    {/each}
    {#if title}
      {@render children?.()}
    {/if}
  </div>
  {#if !title}
    {@render children?.()}
  {/if}
</div>
