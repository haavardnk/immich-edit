<script lang="ts">
  import RevealContent from '#lib/components/RevealContent.svelte';
  import { Icon, IconButton } from '@immich/ui';
  import { mdiChevronDown, mdiChevronRight, mdiPin, mdiPinOutline } from '@mdi/js';
  import { Collapsible } from 'bits-ui';
  import CollapsibleTrigger from '#lib/components/CollapsibleTrigger.svelte';
  import ScopesPanel from '../Scopes.svelte';
  import ScopeModeSelect from './ScopeModeSelect.svelte';
  import { scopes } from '#lib/stores/scopes.svelte.ts';

  let { open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void } = $props();
</script>

<Collapsible.Root bind:open={() => open, onOpenChange} class="border-t border-hairline">
  <div
    class="flex h-8 items-center gap-1 pr-1 transition-colors {open
      ? 'bg-light-950/4'
      : 'hover:bg-light-950/3'}"
  >
    {#if scopes.pinned}
      <div
        class="flex h-8 min-w-0 flex-1 items-center px-3 text-caption font-semibold text-dark select-none"
      >
        Scopes
      </div>
    {:else}
      <CollapsibleTrigger
        class="group flex h-8 min-w-0 flex-1 items-center gap-2 px-3 text-caption font-semibold transition-colors select-none {open
          ? 'text-dark'
          : 'text-dark/65 hover:text-dark'}"
      >
        <Icon
          icon={open ? mdiChevronDown : mdiChevronRight}
          size="14px"
          class="text-dark/45 transition-colors group-hover:text-dark/65"
          aria-hidden="true"
        />
        Scopes
      </CollapsibleTrigger>
    {/if}
    {#if open}
      <ScopeModeSelect />
      <IconButton
        size="tiny"
        variant="ghost"
        color={scopes.pinned ? 'primary' : 'secondary'}
        icon={scopes.pinned ? mdiPin : mdiPinOutline}
        title={scopes.pinned ? 'Unpin scopes' : 'Pin scopes above the panels'}
        aria-label="Pin scopes"
        aria-pressed={scopes.pinned}
        onclick={scopes.togglePinned}
      />
    {/if}
  </div>
  <RevealContent class="bg-recess p-1">
    <ScopesPanel />
  </RevealContent>
</Collapsible.Root>
