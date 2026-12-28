<script lang="ts">
  import { hint } from '#lib/shortcuts/labels.ts';
  import { nextRatingFromKey } from '#lib/browse/ratingShortcuts.ts';
  import { countOf } from '#lib/utils/plural.ts';
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import { Icon } from '@immich/ui';
  import { mergeProps } from 'bits-ui';
  import { mdiStar, mdiStarOutline } from '@mdi/js';

  interface Props {
    rating: number;
    onchange: (rating: number | null) => void;
    size?: number;
    mixed?: boolean;
    disabled?: boolean;
    starClass?: string;
    label?: string;
  }

  let {
    rating,
    onchange,
    size = 15,
    mixed = false,
    disabled = false,
    starClass = 'p-0.5',
    label
  }: Props = $props();

  let hover = $state<number>(0);

  const tooltip = $derived(
    label ??
      hint(
        hover === 0 ? 'Rating' : hover === rating ? 'Clear rating' : countOf(hover, 'star'),
        'rate'
      )
  );

  function onStarClick(n: number, e: MouseEvent): void {
    e.preventDefault();
    onchange(n === rating ? null : n);
  }

  function onGroupContext(e: MouseEvent): void {
    e.preventDefault();
    onchange(null);
  }

  function onGroupKey(e: KeyboardEvent): void {
    if (e.key === 'ArrowRight') {
      e.preventDefault();
      onchange(Math.min(5, rating + 1));
      return;
    }
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      onchange(Math.max(0, rating - 1) || null);
      return;
    }
    const next = nextRatingFromKey(e.key, rating);
    if (next !== undefined) {
      e.preventDefault();
      onchange(next);
    }
  }
</script>

<ElementTooltip text={tooltip}>
  {#snippet child({ props })}
    <div
      {...mergeProps(props, {
        role: 'radiogroup',
        'aria-label': label ?? (mixed ? 'Rating, mixed' : 'Rating'),
        tabindex: disabled ? -1 : 0,
        class:
          'flex items-center px-1 rounded outline-none focus-visible:ring-1 focus-visible:ring-light-950/20',
        oncontextmenu: disabled ? undefined : onGroupContext,
        onkeydown: disabled ? undefined : onGroupKey,
        onpointerleave: () => (hover = 0)
      })}
    >
      {#each [1, 2, 3, 4, 5] as n (n)}
        {@const active = hover > 0 ? n <= hover : n <= rating}
        {@const preview = hover > 0 && n <= hover && n > rating}
        <button
          type="button"
          role="radio"
          aria-checked={n === rating}
          tabindex="-1"
          class="{starClass} leading-none transition-colors disabled:opacity-50 {active || disabled
            ? 'text-dark'
            : 'text-dark/45 hover:text-dark/65'} {preview ? 'opacity-70' : ''}"
          aria-label={countOf(n, 'star')}
          {disabled}
          onpointerenter={disabled
            ? undefined
            : (e: PointerEvent) => {
                if (e.pointerType === 'mouse') hover = n;
              }}
          onclick={(e) => onStarClick(n, e)}
        >
          <Icon icon={active ? mdiStar : mdiStarOutline} size={`${size}px`} aria-hidden="true" />
        </button>
      {/each}
    </div>
  {/snippet}
</ElementTooltip>
