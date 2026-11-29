<script lang="ts">
  import { ownerNames } from '#lib/stores/ownerNames.svelte.ts';
  import { Avatar, Icon } from '@immich/ui';
  import { mdiAccount } from '@mdi/js';
  import { untrack } from 'svelte';

  let { id, class: className = '' }: { id: string; class?: string } = $props();

  const owner = $derived(ownerNames.get(id));

  $effect(() => {
    const ownerId = id;
    untrack(() => ownerNames.ensure(ownerId));
  });
</script>

{#if owner?.name}
  <div role="img" aria-label="Shared by {owner.name}" class="shrink-0 {className}">
    <Avatar size="tiny" color={owner.color} name={owner.name} />
  </div>
{:else}
  <div
    role="img"
    aria-label="Shared by another Immich user"
    class="grid size-5 shrink-0 place-items-center rounded-full bg-black/55 {className}"
  >
    <Icon icon={mdiAccount} size="14px" aria-hidden="true" />
  </div>
{/if}
