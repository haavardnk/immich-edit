<script lang="ts">
  import FavoriteButton from '#lib/components/FavoriteButton.svelte';
  import BulkDivider from '#lib/components/browse/bulk/BulkDivider.svelte';
  import LabelDots from '#lib/components/LabelDots.svelte';
  import LabelPicker from '#lib/components/LabelPicker.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import RatingSwatches from '#lib/components/RatingSwatches.svelte';
  import RejectButton from '#lib/components/RejectButton.svelte';
  import StarRating from '#lib/components/StarRating.svelte';
  import { bulkActions } from '#lib/browse/bulk/bulkActions.svelte.ts';
  import type { CullFold } from '#lib/browse/bulk/bulkBarFit.ts';
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import type { LabelColor } from '#lib/stores/labels.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiStar, mdiStarOutline } from '@mdi/js';

  let {
    stars,
    labels,
    locked,
    size = 'small'
  }: { stars: CullFold; labels: CullFold; locked: boolean; size?: 'small' | 'touch' } = $props();

  let rateOpen = $state(false);

  const scope = bulkScope;
  const actions = bulkActions;
  const touch = $derived(size === 'touch');
  const buttonSize = $derived(touch ? 'medium' : 'small');
  const target = $derived(touch ? 'size-11' : '');
  const rated = $derived(scope.rating === null ? '–' : scope.rating > 0 ? `${scope.rating}` : '');

  function writable(run: () => void): () => void {
    return () => {
      if (actions.explain('metadata')) run();
    };
  }

  function rate(value: number | null): void {
    rateOpen = false;
    if (actions.explain('metadata')) void actions.setRating(value);
  }

  function pickLabel(color: LabelColor): void {
    if (actions.explain('metadata')) void actions.setLabel(scope.label === color ? null : color);
  }
</script>

<FavoriteButton
  size={buttonSize}
  class={target}
  isFavorite={scope.favorite === 'all'}
  mixed={scope.favorite === 'some'}
  disabled={locked}
  ontoggle={writable(() => void actions.setFavorite(scope.favorite !== 'all'))}
/>
<BulkDivider />
<div class="{stars.inline} shrink-0 items-center">
  <StarRating
    size={touch ? 24 : 20}
    starClass={touch ? 'flex h-11 w-10 items-center justify-center' : undefined}
    rating={scope.rating ?? 0}
    mixed={scope.rating === null}
    disabled={locked}
    onchange={rate}
  />
</div>
<div class="{stars.folded} shrink-0">
  <Popover
    open={rateOpen}
    onOpenChange={(open) => (rateOpen = open && actions.explain('metadata'))}
    appearance="control"
    anchor="top"
    title="Rate"
    tooltip={hint('Rate', 'rate')}
  >
    {#snippet trigger(popoverProps)}
      <Button
        {...popoverProps}
        size="small"
        variant="ghost"
        color="secondary"
        class="gap-1 px-2.5 font-semibold"
        aria-label="Rate"
        aria-expanded={rateOpen}
        disabled={locked}
      >
        <Icon icon={scope.rating ? mdiStar : mdiStarOutline} size="20px" aria-hidden="true" />
        {#if rated}
          <span class="tabular-nums" aria-hidden="true">{rated}</span>
        {/if}
      </Button>
    {/snippet}
    <RatingSwatches rating={scope.rating} onpick={rate} />
  </Popover>
</div>
<BulkDivider />
<RejectButton
  size={buttonSize}
  class={target}
  isRejected={scope.rejected === 'all'}
  mixed={scope.rejected === 'some'}
  disabled={locked}
  ontoggle={writable(() => void actions.setRejected(scope.rejected !== 'all'))}
/>
<BulkDivider />
<div class="{labels.inline} shrink-0 items-center">
  <LabelDots
    label={scope.label}
    size={buttonSize}
    class={target}
    disabled={locked}
    onpick={pickLabel}
  />
</div>
<div class="{labels.folded} shrink-0">
  <LabelPicker
    size={buttonSize}
    class={target}
    label={scope.label}
    disabled={locked}
    canOpen={() => actions.explain('metadata')}
    onchange={(color) => void actions.setLabel(color)}
  />
</div>
