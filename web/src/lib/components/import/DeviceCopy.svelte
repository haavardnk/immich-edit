<script lang="ts">
  import Notice from '#lib/components/Notice.svelte';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { formatDuration } from '#lib/video/duration.ts';

  const GUIDE = [
    'The device first copies everything you choose to itself, and only then shows it here. It needs room for all of it.',
    'From a full card, choose some files at a time. A whole folder of RAW files can fill the device or close the browser.',
    'The copies are removed when you close this tab or the app.'
  ];

  let waited = $state(0);

  $effect(() => {
    if (!importModule.opening) return;
    const began = Date.now();
    waited = 0;
    const timer = setInterval(() => (waited = Date.now() - began), 1000);
    return () => clearInterval(timer);
  });
</script>

{#key importModule.opening}
  <div in:appear class="w-full text-start">
    {#if importModule.opening}
      <Notice
        color="info"
        title="Your device is copying what you chose."
        message="It does not say how far it has come, and many RAW files take minutes. Keep this page open."
      >
        <p class="font-semibold tabular-nums" aria-live="off">
          {formatDuration(waited)} since you opened the picker
        </p>
      </Notice>
    {:else}
      <Notice color="info" title="How it works on iPhone and iPad" message={GUIDE} />
    {/if}
  </div>
{/key}
