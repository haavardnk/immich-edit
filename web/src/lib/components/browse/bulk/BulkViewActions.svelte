<script lang="ts">
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import { chipFill } from '#lib/components/chips/chipStyles.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { SPLIT, WIDE_TEXT } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkOrganise, type BulkMultiAction } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { editorHref } from '#lib/editor/navigation.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { compare } from '#lib/stores/compare.svelte.ts';
  import { twMerge } from '#lib/theme/tailwindMerge.ts';
  import { currentPath } from '#lib/utils/route.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiImageEditOutline } from '@mdi/js';

  let { chip = false }: { chip?: boolean } = $props();

  const scope = bulkScope;
  const iconSize = $derived(layout.mode === 'touch' ? '20px' : '16px');
  const editor = $derived(editorHref(scope.single?.id ?? '', currentPath()));
  const chipOnly = twMerge(chipFill, SPLIT.only);
  const buttonClass = $derived(
    `shrink-0 gap-1.5 px-2 touch:h-11 touch:px-2.5 ${chip ? SPLIT.hidden : ''}`
  );
</script>

{#snippet multi(action: BulkMultiAction)}
  {#if chip}
    <button
      type="button"
      class={chipOnly}
      aria-label="{action.label} selected"
      disabled={scope.selectingAll}
      onclick={action.run}
    >
      {action.label}
    </button>
  {/if}
  <Button
    size="small"
    variant="ghost"
    color="secondary"
    class={buttonClass}
    title={hint(
      action.detail ? `${action.label} the ${action.detail}` : `${action.label} selected`,
      action.bind
    )}
    aria-label="{action.label} selected"
    disabled={scope.selectingAll}
    onclick={action.run}
  >
    <Icon icon={action.icon} size={iconSize} class="shrink-0" aria-hidden="true" />
    <span class={WIDE_TEXT}>{action.label}</span>
  </Button>
{/snippet}

{#if scope.single}
  {#if chip}
    <a class={chipOnly} aria-label="Open in editor" href={editor}>Open</a>
  {/if}
  <ElementTooltip text={hint('Open in editor', 'openEditor')}>
    {#snippet child({ props })}
      <Button
        {...props}
        size="small"
        variant="ghost"
        color="secondary"
        class={buttonClass}
        aria-label="Open in editor"
        href={editor}
      >
        <Icon icon={mdiImageEditOutline} size={iconSize} class="shrink-0" aria-hidden="true" />
        <span class={WIDE_TEXT}>Open in editor</span>
      </Button>
    {/snippet}
  </ElementTooltip>
{:else}
  {@render multi(bulkOrganise.compare)}
  {#if compare.surveyAvailable}
    {@render multi(bulkOrganise.survey)}
  {/if}
{/if}
