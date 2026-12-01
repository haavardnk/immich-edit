<script lang="ts">
  import Chip from '#lib/components/chips/Chip.svelte';
  import ChipChoice from '#lib/components/chips/ChipChoice.svelte';
  import FilterRow from '#lib/components/browse/filters/FilterRow.svelte';
  import {
    browseControls,
    type FilterKey,
    type MediaFilter,
    type RejectedFilter,
    type Visibility
  } from '#lib/stores/browseControls.svelte.ts';
  import { reveal } from '#lib/motion/reveal.ts';
  import { mdiHeart, mdiHeartOutline } from '@mdi/js';

  let {
    favoriteLocked = false,
    supports
  }: { favoriteLocked?: boolean; supports: (key: FilterKey) => boolean } = $props();

  const visibilityOptions: { value: Visibility; label: string }[] = [
    { value: 'timeline', label: 'Timeline' },
    { value: 'archive', label: 'Archived' },
    { value: 'hidden', label: 'Hidden' }
  ];

  const mediaOptions: { value: MediaFilter; label: string }[] = [
    { value: 'all', label: 'All' },
    { value: 'photos', label: 'Photos' },
    { value: 'videos', label: 'Videos' }
  ];

  const rejectedOptions: { value: RejectedFilter; label: string }[] = [
    { value: 'any', label: 'Show' },
    { value: 'hide', label: 'Hide' },
    { value: 'only', label: 'Only' }
  ];

  const favoriteOnly = $derived(browseControls.filters.favoriteOnly);
  const mediaShown = $derived(supports('media') && browseControls.filters.visibility !== 'hidden');

  function showVisibility(value: Visibility): void {
    browseControls.filters.visibility = value;
    if (value === 'hidden') browseControls.filters.media = 'all';
  }
</script>

{#if supports('visibility')}
  <FilterRow label="Show">
    <ChipChoice
      options={visibilityOptions}
      value={browseControls.filters.visibility}
      label="Show"
      onChange={showVisibility}
    />
  </FilterRow>
{/if}
{#if mediaShown}
  <div class="-mt-2 pt-2 touch:-mt-2.5 touch:pt-2.5" transition:reveal>
    <FilterRow label="Media">
      <ChipChoice
        options={mediaOptions}
        value={browseControls.filters.media}
        label="Media"
        onChange={(value) => (browseControls.filters.media = value)}
      />
    </FilterRow>
  </div>
{/if}
<FilterRow label="Rejected">
  <ChipChoice
    options={rejectedOptions}
    value={browseControls.filters.rejected}
    label="Rejected"
    onChange={(value) => (browseControls.filters.rejected = value)}
  />
</FilterRow>
{#if !favoriteLocked}
  <FilterRow>
    <Chip
      pressed={favoriteOnly}
      onPressedChange={(pressed) => (browseControls.filters.favoriteOnly = pressed)}
      icon={favoriteOnly ? mdiHeart : mdiHeartOutline}
    >
      Favorites only
    </Chip>
  </FilterRow>
{/if}
