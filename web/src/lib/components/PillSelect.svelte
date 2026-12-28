<script lang="ts" generics="T extends { id: string }">
  import ElementTooltip from '#lib/components/ElementTooltip.svelte';
  import SearchableSelect from '#lib/components/SearchableSelect.svelte';
  import { IconButton } from '@immich/ui';
  import { mdiClose } from '@mdi/js';

  let {
    label,
    placeholder,
    options,
    selected = $bindable(),
    getLabel,
    onCreate
  }: {
    label: string;
    placeholder: string;
    options: T[];
    selected: string[];
    getLabel: (item: T) => string;
    onCreate?: (name: string) => void | Promise<void>;
  } = $props();

  const picked = $derived(options.filter((item) => selected.includes(item.id)));
</script>

<div class="panel-row min-h-7 items-start">
  <span class="editor-compact-label flex h-7 items-center select-none touch:h-11">{label}</span>
  <div class="col-span-2 col-start-2 min-w-0">
    <SearchableSelect
      compact
      color="neutral"
      {options}
      bind:selected
      getId={(item) => item.id}
      {getLabel}
      {placeholder}
      {onCreate}
    />
    {#if picked.length > 0}
      <div class="mt-1 flex flex-wrap gap-1">
        {#each picked as item (item.id)}
          <div class="group flex max-w-full min-w-0">
            <ElementTooltip text={getLabel(item)}>
              {#snippet child({ props })}
                <span
                  {...props}
                  class="block h-6 min-w-0 truncate rounded-s-full bg-primary ps-2.5 pe-1 text-caption leading-6 text-light dark:text-gray-800"
                >
                  {getLabel(item)}
                </span>
              {/snippet}
            </ElementTooltip>
            <IconButton
              size="tiny"
              variant="filled"
              color="primary"
              shape="rectangle"
              class="size-6 shrink-0 rounded-s-none rounded-e-full"
              icon={mdiClose}
              title="Remove {getLabel(item)}"
              aria-label="Remove {getLabel(item)}"
              onclick={() => (selected = selected.filter((id) => id !== item.id))}
            />
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
