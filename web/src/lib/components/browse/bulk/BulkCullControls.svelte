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
  import { bulkScope } from '#lib/browse/bulk/bulkScope.svelte.ts';
  import { hint } from '#lib/shortcuts/labels.ts';
  import type { LabelColor } from '#lib/stores/labels.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiStar, mdiStarOutline } from '@mdi/js';

  let { inline, folded }: { inline: string; folded: string } = $props();

  let rateOpen = $state(false);

  const scope = bulkScope;
  const actions = bulkActions;
  const locked = $derived(actions.metaBusy || !scope.allOwned);
  const rated = $derived(scope.rating === null ? '–' : scope.rating > 0 ? `${scope.rating}` : '');

  function rate(value: number | null): void {
    rateOpen = false;
    void actions.setRating(value);
  }

  function pickLabel(color: LabelColor): void {
    void actions.setLabel(scope.label === color ? null : color);
  }
</script>

<FavoriteButton
  size="small"
  isFavorite={scope.favorite === 'all'}
  mixed={scope.favorite === 'some'}
  disabled={locked}
  ontoggle={() => void actions.setFavorite(scope.favorite !== 'all')}
/>
<BulkDivider />
<div class="{inline} shrink-0 items-center">
  <StarRating
    size={20}
    rating={scope.rating ?? 0}
    mixed={scope.rating === null}
    disabled={locked}
    onchange={(value) => void actions.setRating(value)}
  />
</div>
<div class="{folded} shrink-0">
  <Popover
    open={rateOpen}
    onOpenChange={(open) => (rateOpen = open)}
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
  size="small"
  isRejected={scope.rejected === 'all'}
  mixed={scope.rejected === 'some'}
  disabled={locked}
  ontoggle={() => void actions.setRejected(scope.rejected !== 'all')}
/>
<BulkDivider />
<div class="{inline} shrink-0 items-center">
  <LabelDots label={scope.label} size="small" disabled={locked} onpick={pickLabel} />
</div>
<div class="{folded} shrink-0">
  <LabelPicker
    size="small"
    label={scope.label}
    disabled={locked}
    onchange={(color) => void actions.setLabel(color)}
  />
</div>
