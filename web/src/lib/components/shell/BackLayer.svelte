<script lang="ts">
  import { closeOnBack } from '#lib/utils/backLayer.svelte.ts';

  let { onBack }: { onBack: () => void } = $props();

  closeOnBack(() => onBack());
</script>
