<script lang="ts">
  import { lockedAria } from '#lib/actions/lockedAria.ts';
  import { commandLabel, pressHandlers } from '#lib/commands/command.ts';
  import { loupeOpenEditor } from '#lib/commands/loupe/navigation.ts';
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { toasts } from '#lib/stores/toasts.svelte.ts';
  import { Button, Tooltip } from '@immich/ui';

  let { compact = false }: { compact?: boolean } = $props();

  const reason = $derived(loupeOpenEditor.unavailable?.() ?? null);
  const press = $derived(
    reason ? { onclick: () => toasts.push('info', reason) } : pressHandlers(loupeOpenEditor)
  );
</script>

{#snippet pill(props: Record<string, unknown>)}
  <Button
    {...props}
    size={compact ? 'small' : 'medium'}
    shape="round"
    variant="filled"
    color="primary"
    class="shrink-0 font-semibold transition-opacity duration-fast {compact
      ? 'h-8 px-4'
      : 'h-11 px-5'} {reason && !compact ? 'opacity-50' : ''}"
    leadingIcon={loupeOpenEditor.icon}
    disabled={compact && !!reason}
    {@attach lockedAria(!compact && !!reason)}
    {...press}
  >
    {commandLabel(loupeOpenEditor)}
  </Button>
{/snippet}

{#if compact}
  <DisabledReason locked={!!reason} reason={reason ?? ''} class="flex shrink-0">
    <Tooltip text={hint('Open in editor', 'openEditor')}>
      {#snippet child({ props })}
        {@render pill(props)}
      {/snippet}
    </Tooltip>
  </DisabledReason>
{:else}
  {@render pill({})}
{/if}
