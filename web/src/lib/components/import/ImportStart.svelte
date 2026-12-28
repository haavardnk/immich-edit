<script lang="ts">
  import ImportPast from '#lib/components/import/ImportPast.svelte';
  import { canPickFolder } from '#lib/import/card.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { chooseFiles, chooseFolder } from '#lib/import/pick.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiFolderOutline, mdiImageOutline, mdiSd } from '@mdi/js';

  let { over }: { over: boolean } = $props();
</script>

<div in:appear class="h-full overflow-y-auto">
  <div class="mx-auto flex w-full max-w-lg flex-col gap-6 px-4 py-8">
    <div
      class="flex flex-col items-center gap-2 rounded-xl border border-dashed px-6 py-11 text-center transition-colors duration-base {over
        ? 'border-primary bg-primary/10'
        : 'border-light-950/25'}"
    >
      <Icon icon={mdiSd} size="40px" class="text-primary" aria-hidden="true" />
      <h2 class="text-body font-semibold text-light-950">Import photos and videos</h2>
      <p class="text-xs text-dark/65">Drop files or folders here, or choose where they are.</p>
      <div class="mt-2 flex flex-wrap justify-center gap-2">
        <Button
          size="small"
          leadingIcon={mdiFolderOutline}
          loading={importModule.opening}
          onclick={() => void importModule.open(chooseFolder())}
        >
          Choose folder
        </Button>
        <Button
          size="small"
          variant="ghost"
          color="secondary"
          class="bg-light-200"
          leadingIcon={mdiImageOutline}
          disabled={importModule.opening}
          onclick={() => void importModule.open(chooseFiles())}
        >
          Choose files
        </Button>
      </div>
      {#if !canPickFolder()}
        <p class="text-caption text-dark/65">
          This browser asks for the folder each time. On a camera, choose DCIM.
        </p>
      {/if}
    </div>
    <ImportPast />
  </div>
</div>
