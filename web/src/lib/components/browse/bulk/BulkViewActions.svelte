<script lang="ts">
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import { WIDE_TEXT } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkOrganise, type BulkMultiAction } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { editorHref } from '#lib/editor/navigation.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { currentPath } from '#lib/utils/route.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiImageEditOutline } from '@mdi/js';

  const scope = bulkScope;
</script>

{#snippet multi(action: BulkMultiAction)}
  <Button
    size="small"
    variant="ghost"
    color="secondary"
    class="shrink-0 gap-1.5 px-2"
    title={hint(
      action.detail ? `${action.label} the ${action.detail}` : `${action.label} selected`,
      action.bind
    )}
    aria-label="{action.label} selected"
    disabled={scope.selectingAll}
    onclick={action.run}
  >
    <Icon icon={action.icon} size="16px" class="shrink-0" aria-hidden="true" />
    <span class={WIDE_TEXT}>{action.label}</span>
  </Button>
{/snippet}

{#if scope.single}
  <ElementTooltip text={hint('Open in editor', 'openEditor')}>
    {#snippet child({ props })}
      <Button
        {...props}
        size="small"
        variant="ghost"
        color="secondary"
        class="shrink-0 gap-1.5 px-2"
        aria-label="Open in editor"
        href={editorHref(scope.single?.id ?? '', currentPath())}
      >
        <Icon icon={mdiImageEditOutline} size="16px" class="shrink-0" aria-hidden="true" />
        <span class={WIDE_TEXT}>Open in editor</span>
      </Button>
    {/snippet}
  </ElementTooltip>
{:else}
  {@render multi(bulkOrganise.compare)}
  {@render multi(bulkOrganise.survey)}
{/if}
