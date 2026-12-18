<script lang="ts" generics="A extends string">
  import type { MenuActionInfo, MenuGroups } from '#lib/browse/menuActions.ts';
  import ContextMenuItem from '#lib/components/ContextMenuItem.svelte';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import MenuSeparator from '#lib/components/MenuSeparator.svelte';

  let {
    groups,
    actions,
    variant,
    onrun
  }: {
    groups: MenuGroups<A>;
    actions: Readonly<Record<A, MenuActionInfo>>;
    variant: 'context' | 'popover';
    onrun: (action: A) => void;
  } = $props();
</script>

{#snippet labelled(info: MenuActionInfo)}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate">{info.label}</span>
    <span class="truncate text-micro text-dark/65 touch:text-label">{info.note}</span>
  </span>
{/snippet}

{#each groups as group, index (group.join())}
  {#if index > 0}
    <MenuSeparator />
  {/if}
  {#each group as action (action)}
    {@const info = actions[action]}
    {#if variant === 'context'}
      <ContextMenuItem icon={info.icon} danger={info.danger} onSelect={() => onrun(action)}>
        {#if info.note}
          {@render labelled(info)}
        {:else}
          {info.label}
        {/if}
      </ContextMenuItem>
    {:else if info.note}
      <MenuRow
        icon={info.icon}
        danger={info.danger}
        class="h-auto py-1.5 touch:h-auto touch:py-2.5"
        onclick={() => onrun(action)}
      >
        {@render labelled(info)}
      </MenuRow>
    {:else}
      <MenuRow
        icon={info.icon}
        label={info.label}
        danger={info.danger}
        onclick={() => onrun(action)}
      />
    {/if}
  {/each}
{/each}
