<script lang="ts">
  import { Button, IconButton } from '@immich/ui';
  import type { Digit, PadKey } from './keyGrid';
  import { keepFocus } from './keypadPanel';

  const DIGIT_ROWS: readonly (readonly Digit[])[] = [
    ['1', '2', '3'],
    ['4', '5', '6'],
    ['7', '8', '9']
  ];

  let {
    side,
    first,
    tail,
    digit,
    done,
    class: className = ''
  }: {
    side: readonly [PadKey, PadKey, PadKey];
    first: PadKey;
    tail?: PadKey;
    digit: (digit: Digit) => void;
    done: () => void;
    class?: string;
  } = $props();
</script>

{#snippet number(value: Digit)}
  <Button
    size="large"
    variant="ghost"
    color="secondary"
    class="h-11 rounded-lg bg-light-200 text-xl font-normal text-light-950 hover:bg-light-300"
    onpointerdown={keepFocus}
    onclick={() => digit(value)}
  >
    {value}
  </Button>
{/snippet}

{#snippet pad(key: PadKey)}
  {#if 'hint' in key}
    <span
      class="flex items-center justify-center text-center text-caption leading-tight text-dark/65 tabular-nums"
    >
      {key.hint}
    </span>
  {:else if key.icon}
    <IconButton
      size="large"
      variant="ghost"
      color="secondary"
      class="h-11 w-full rounded-lg"
      icon={key.icon}
      title={key.name ?? key.label}
      aria-label={key.name ?? key.label}
      onpointerdown={keepFocus}
      onclick={key.press}
    />
  {:else}
    <Button
      size="large"
      variant="ghost"
      color="secondary"
      class="h-11 rounded-lg {key.small ? 'text-sm font-medium' : 'text-xl font-normal'}"
      aria-label={key.name}
      onpointerdown={keepFocus}
      onclick={key.press}
    >
      {key.label}
    </Button>
  {/if}
{/snippet}

<div class="grid grid-cols-4 gap-1.5 {className}">
  {#each DIGIT_ROWS as digits, index (index)}
    {#each digits as value (value)}
      {@render number(value)}
    {/each}
    {@render pad(side[index] ?? { hint: '' })}
  {/each}
  {@render pad(first)}
  {@render number('0')}
  {#if tail}
    {@render pad(tail)}
  {/if}
  <Button
    size="large"
    color="primary"
    class="h-11 rounded-lg text-sm font-medium {tail ? '' : 'col-span-2'}"
    onpointerdown={keepFocus}
    onclick={done}
  >
    Done
  </Button>
</div>
