<script lang="ts">
  import { lockedAria } from '#lib/actions/lockedAria.ts';
  import DisabledReason from '#lib/components/DisabledReason.svelte';
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import { chipFill, lockable } from '#lib/components/chips/chipStyles.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import { SPLIT, WIDE_TEXT } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkOrganise, type BulkMultiAction } from '#lib/browse/bulk/bulkOrganise.svelte.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { refusal } from '#lib/browse/capabilities.ts';
  import { editorHref } from '#lib/editor/navigation.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import { twMerge } from '#lib/theme/tailwindMerge.ts';
  import { currentPath } from '#lib/utils/route.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiPencilOutline } from '@mdi/js';

  let { chip = false }: { chip?: boolean } = $props();

  const scope = bulkScope;
  const iconSize = $derived(layout.mode === 'touch' ? '20px' : '16px');
  const editor = $derived(editorHref(scope.single?.id ?? '', currentPath()));
  const refused = $derived(scope.single ? refusal([scope.single], 'develop') : null);
  const touch = $derived(layout.mode === 'touch');
  const chipOnly = twMerge(chipFill, SPLIT.only);
  const chipEdit = twMerge(lockable(chipFill), 'w-full');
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

{#snippet edit(props: Record<string, unknown>)}
  <Button
    {...props}
    size="small"
    variant="ghost"
    color="secondary"
    class="{buttonClass} transition-opacity duration-fast {refused && touch ? 'opacity-50' : ''}"
    aria-label="Edit selected"
    {@attach lockedAria(!!refused && touch)}
    disabled={!!refused && !touch}
    href={refused ? undefined : editor}
    onclick={refused ? () => bulkActions.explain('develop') : undefined}
  >
    <Icon icon={mdiPencilOutline} size={iconSize} class="shrink-0" aria-hidden="true" />
    <span class={WIDE_TEXT}>Edit</span>
  </Button>
{/snippet}

{#if bulkOrganise.view}
  {@render multi(bulkOrganise.view)}
  {#if bulkOrganise.editShown}
    {#if chip}
      <DisabledReason
        locked={!!refused && !touch}
        reason={refused ?? ''}
        class="{SPLIT.only} {SPLIT.fill}"
      >
        <a
          class="{chipEdit} {refused ? 'opacity-50' : ''}"
          aria-label="Edit selected"
          href={refused ? undefined : editor}
          role={refused ? 'link' : undefined}
          aria-disabled={refused ? 'true' : undefined}
          onclick={refused ? () => bulkActions.explain('develop') : undefined}
        >
          Edit
        </a>
      </DisabledReason>
    {/if}
    {#if refused && !touch}
      <DisabledReason locked reason={refused} class="flex shrink-0 {chip ? SPLIT.hidden : ''}">
        {@render edit({})}
      </DisabledReason>
    {:else}
      <ElementTooltip text={hint('Edit selected', 'openEditor')}>
        {#snippet child({ props })}
          {@render edit(props)}
        {/snippet}
      </ElementTooltip>
    {/if}
  {/if}
{:else}
  {@render multi(bulkOrganise.multi)}
{/if}
