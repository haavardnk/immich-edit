<script lang="ts">
  import { appear } from '#lib/motion/reveal.ts';
  import { RATIO_SIDE_HINT, ratioEntry } from '#lib/panels/geometry/ratioEntry.svelte.ts';
  import { mdiBackspaceOutline } from '@mdi/js';
  import { untrack } from 'svelte';
  import KeyGrid from '../KeyGrid.svelte';
  import { KEYPAD_PANEL, keypadDismiss } from '../keypadPanel';

  let { mounted }: { mounted?: (delta: number) => void } = $props();

  $effect(() => {
    untrack(() => mounted?.(1));
    return () => untrack(() => mounted?.(-1));
  });

  function inEntry(node: Node): boolean {
    return (
      node instanceof Element && node.closest('[data-ratio-entry], [data-tray-handle]') !== null
    );
  }
</script>

<section
  aria-label="Ratio keypad"
  data-ratio-entry
  class={KEYPAD_PANEL}
  transition:appear
  {@attach keypadDismiss(ratioEntry.close, inEntry)}
>
  <KeyGrid
    class="pb-2"
    side={[
      { label: 'Delete', icon: mdiBackspaceOutline, press: ratioEntry.erase },
      { label: ':', name: 'Type height', press: () => (ratioEntry.side = 'height') },
      { hint: RATIO_SIDE_HINT }
    ]}
    first={{ label: 'Clear', small: true, press: ratioEntry.clear }}
    digit={ratioEntry.press}
    done={() => ratioEntry.close(true)}
  />
</section>
