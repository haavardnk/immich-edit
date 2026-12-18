<script lang="ts">
  import CompactLoupeBar from '#lib/components/browse/CompactLoupeBar.svelte';
  import ImmersiveChrome from '#lib/components/browse/ImmersiveChrome.svelte';
  import { playerHost } from '#lib/video/playerHost.svelte.ts';
  import { onMount, type Snippet } from 'svelte';

  let {
    filename,
    copyBadge,
    moreActive,
    hdr = false,
    concealed,
    onfoot,
    foot
  }: {
    filename: string;
    copyBadge: string | null;
    moreActive: boolean;
    hdr?: boolean;
    concealed: boolean;
    onfoot: (height: number) => void;
    foot: Snippet;
  } = $props();

  const hidden = $derived(concealed || playerHost.chromeHidden);

  function wake(): void {
    const session = playerHost.current;
    if (session && !session.paused) session.controls.wake();
  }

  onMount(() => {
    const session = playerHost.current;
    if (session && !session.paused) session.controls.sleep();
    return () => onfoot(0);
  });
</script>

<ImmersiveChrome edge="top" concealed={hidden} onwake={wake}>
  <CompactLoupeBar {filename} {copyBadge} {moreActive} {hdr} multi={false} overlay />
</ImmersiveChrome>
<ImmersiveChrome edge="bottom" concealed={hidden} onwake={wake} onheight={onfoot}>
  {@render foot()}
</ImmersiveChrome>
