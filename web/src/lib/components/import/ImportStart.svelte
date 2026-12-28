<script lang="ts">
  import DeviceCopy from '#lib/components/import/DeviceCopy.svelte';
  import ImportPast from '#lib/components/import/ImportPast.svelte';
  import { canChooseFolder, canPickFolder, copiesFirst } from '#lib/import/card.ts';
  import { importModule } from '#lib/import/module.svelte.ts';
  import { chooseFiles, chooseFolder } from '#lib/import/pick.ts';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { appear } from '#lib/motion/reveal.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiFolderOutline, mdiImageOutline, mdiSd } from '@mdi/js';

  const BUTTON = 'touch:h-12 touch:w-full touch:max-w-80 touch:rounded-full touch:text-base';

  const FOLDER = { label: 'Choose folder', icon: mdiFolderOutline, choose: chooseFolder };
  const FILES = { label: 'Choose files', icon: mdiImageOutline, choose: chooseFiles };

  let { over }: { over: boolean } = $props();

  let chosen = $state<string | null>(null);

  const copies = copiesFirst();
  const choices = !canChooseFolder() ? [FILES] : copies ? [FILES, FOLDER] : [FOLDER, FILES];
</script>

<div in:appear class="h-full overflow-y-auto">
  <div class="mx-auto flex w-full max-w-lg flex-col gap-6 px-4 py-8">
    <div
      class="flex flex-col items-center gap-2 rounded-xl border border-dashed px-6 py-11 text-center transition-colors touch:border-solid touch:bg-light-50 touch:py-8 duration-base {over
        ? 'border-primary bg-primary/10'
        : 'border-light-950/25'}"
    >
      <Icon icon={mdiSd} size="40px" class="text-primary" aria-hidden="true" />
      <h2 class="text-body font-semibold text-light-950 touch:text-title">
        Import photos and videos
      </h2>
      <p class="text-xs text-dark/65 touch:text-sm">
        {layout.mode === 'touch'
          ? 'From this device or a connected drive.'
          : 'Drop files or folders here, or choose where they are.'}
      </p>
      <div class="mt-2 flex w-full flex-wrap justify-center gap-2">
        {#each choices as { label, icon, choose }, index (label)}
          <Button
            size="small"
            variant={index === 0 ? 'filled' : 'ghost'}
            color={index === 0 ? 'primary' : 'secondary'}
            class="{index === 0 ? '' : 'bg-light-200'} {BUTTON}"
            leadingIcon={icon}
            loading={importModule.opening && chosen === label}
            disabled={importModule.opening}
            onclick={() => {
              chosen = label;
              void importModule.open(choose());
            }}
          >
            {label}
          </Button>
        {/each}
      </div>
      {#if copies}
        <DeviceCopy />
      {:else if canChooseFolder() && !canPickFolder()}
        <p class="text-caption text-dark/65">
          This browser asks for the folder each time. On a camera, choose DCIM.
        </p>
      {/if}
    </div>
    <ImportPast />
  </div>
</div>
