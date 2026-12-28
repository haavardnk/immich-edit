<script lang="ts">
  import MenuItem from '#lib/components/MenuItem.svelte';
  import Popover from '#lib/components/Popover.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { canChooseFolder, type Card } from '#lib/import/card.ts';
  import { chooseFiles, chooseFolder } from '#lib/import/pick.ts';
  import { mdiFolderOutline, mdiImageOutline } from '@mdi/js';
  import type { Snippet } from 'svelte';

  let {
    onChoose,
    trigger
  }: {
    onChoose: (picked: Promise<Card | null>) => void;
    trigger: Snippet<[Record<string, unknown>]>;
  } = $props();

  let open = $state(false);

  function choose(pick: () => Promise<Card | null>): void {
    onChoose(pick());
    open = false;
  }
</script>

{#if layout.mode === 'touch' && canChooseFolder()}
  <Popover
    {open}
    onOpenChange={(next) => (open = next)}
    appearance="menu"
    title="Choose the same files again"
    {trigger}
  >
    <MenuItem icon={mdiFolderOutline} label="Choose folder" onclick={() => choose(chooseFolder)} />
    <MenuItem icon={mdiImageOutline} label="Choose files" onclick={() => choose(chooseFiles)} />
  </Popover>
{:else}
  {@render trigger({
    onclick: () => choose(canChooseFolder() ? chooseFolder : chooseFiles)
  })}
{/if}
