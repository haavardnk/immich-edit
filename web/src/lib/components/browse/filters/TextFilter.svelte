<script lang="ts">
  import SearchField from '#lib/components/SearchField.svelte';
  import { browseControls } from '#lib/stores/browseControls.svelte.ts';
  import { untrack } from 'svelte';

  let {
    key,
    label,
    icon
  }: { key: 'filename' | 'filenameExcludes' | 'pathExcludes'; label: string; icon?: string } =
    $props();

  let local = $state(untrack(() => browseControls.filters[key]));
  let timer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    if (browseControls.filters[key] !== local && timer === null) {
      local = browseControls.filters[key];
    }
  });

  function oninput(value: string): void {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      browseControls.filters[key] = value;
      timer = null;
    }, 350);
  }
</script>

<SearchField bind:value={local} {label} {icon} {oninput} />
