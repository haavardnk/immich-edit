<script lang="ts">
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import { mergeProps } from 'bits-ui';
  import { arrowStepValue } from './sliderKeys';

  let {
    value,
    min,
    max,
    step = 1,
    fineStep = step,
    coarseStep = step * 10,
    defaultValue,
    label,
    valueText,
    title,
    disabled = false,
    class: className = '',
    gradient,
    onpointerdown,
    oninput,
    onchange,
    ondblclick,
    onkeydown
  }: {
    value: number;
    min: number;
    max: number;
    step?: number;
    fineStep?: number;
    coarseStep?: number;
    defaultValue?: number;
    label: string;
    valueText?: string;
    title?: string;
    disabled?: boolean;
    class?: string;
    gradient?: string;
    onpointerdown?: (event: PointerEvent) => void;
    oninput?: (event: Event) => void;
    onchange?: (event: Event) => void;
    ondblclick?: (event: MouseEvent) => void;
    onkeydown?: (event: KeyboardEvent) => void;
  } = $props();

  let input = $state<HTMLInputElement | null>(null);

  const progress = $derived(((value - min) / (max - min)) * 100);
  const fill = $derived(
    gradient ??
      `linear-gradient(to right, var(--color-slider-fill) 0%, var(--color-slider-fill) ${progress}%, var(--color-slider-track) ${progress}%, var(--color-slider-track) 100%)`
  );
  const markerAt = $derived(
    defaultValue !== undefined && defaultValue > min && defaultValue < max
      ? ((defaultValue - min) / (max - min)) * 100
      : null
  );
  const background = $derived(
    markerAt === null
      ? fill
      : `linear-gradient(var(--color-slider-marker), var(--color-slider-marker)), ${fill}`
  );

  function onKeyDown(event: KeyboardEvent): void {
    onkeydown?.(event);
    if (event.defaultPrevented || disabled || !input) return;
    const next = arrowStepValue(event, { value, min, max, step, fineStep, coarseStep });
    if (next === null || next === value) return;
    event.preventDefault();
    input.value = String(next);
    input.dispatchEvent(new Event('input', { bubbles: true }));
    input.dispatchEvent(new Event('change', { bubbles: true }));
  }
</script>

<ElementTooltip text={title} disableCloseOnTriggerClick={false}>
  {#snippet child({ props })}
    <input
      {...mergeProps(props, { onpointerdown, ondblclick, onkeydown: onKeyDown })}
      bind:this={input}
      type="range"
      class="slider-range {className}"
      style:background-image={background}
      style:background-size={markerAt === null ? undefined : '1px 6px, 100% 2px'}
      style:background-position={markerAt === null
        ? undefined
        : `calc(${markerAt}% - 0.5px) center, center`}
      aria-label={label}
      aria-valuetext={valueText}
      {min}
      {max}
      step={fineStep}
      {disabled}
      {value}
      {oninput}
      {onchange}
    />
  {/snippet}
</ElementTooltip>
