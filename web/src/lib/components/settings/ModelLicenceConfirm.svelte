<script lang="ts">
  import type { Model } from '#lib/api/models.ts';
  import ConfirmDialog from '#lib/components/ConfirmDialog.svelte';
  import ActionSheet from '#lib/components/sheet/ActionSheet.svelte';
  import { layout } from '#lib/device/layout.svelte.ts';
  import { licenceSummary, licenceTitle } from '#lib/utils/models.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiChevronRight, mdiInformationOutline } from '@mdi/js';

  let {
    model,
    onaccept,
    oncancel
  }: {
    model: Model | null;
    onaccept: (model: Model) => void;
    oncancel: () => void;
  } = $props();

  let shown = $state<Model | null>(null);

  $effect.pre(() => {
    if (model) shown = model;
  });

  const READ = 'Read the licence';
  const ACCEPT = 'Accept and download';
</script>

{#if layout.mode === 'touch'}
  <ActionSheet
    open={model !== null}
    onOpenChange={(next) => {
      if (!next) oncancel();
    }}
    title={shown ? licenceTitle(shown) : ''}
  >
    {#if shown}
      {@const current = shown}
      <div
        class="flex flex-col items-center gap-1.5 border-b border-hairline px-4 pt-3.5 pb-3 text-center"
      >
        <span class="text-body font-semibold" aria-hidden="true">{licenceTitle(current)}</span>
        {#if current.licence_terms}
          <p class="text-label text-dark/80">{current.licence_terms}</p>
        {/if}
        <p class="pt-1 text-label text-dark/65">{licenceSummary(current)}</p>
      </div>
      {#if current.licence_url}
        <Button
          href={current.licence_url}
          variant="ghost"
          color="secondary"
          class="h-13 w-full justify-between rounded-none border-b border-hairline px-4 text-base font-normal"
          data-menu-row
          data-menu-stay
        >
          {READ}
          <Icon icon={mdiChevronRight} size="20px" class="opacity-70" aria-hidden="true" />
        </Button>
      {/if}
      <Button
        variant="ghost"
        color="primary"
        class="h-13 w-full rounded-none text-base font-semibold"
        data-menu-row
        onclick={() => onaccept(current)}
      >
        {ACCEPT}
      </Button>
    {/if}
  </ActionSheet>
{:else if model}
  {@const current = model}
  <ConfirmDialog
    title={licenceTitle(current)}
    confirmLabel={ACCEPT}
    initialFocus="cancel"
    onConfirm={() => onaccept(current)}
    onCancel={oncancel}
  >
    {#snippet leading()}
      {#if current.licence_url}
        <Button href={current.licence_url} size="tiny" variant="ghost" color="secondary">
          {READ}
        </Button>
      {/if}
    {/snippet}
    {#if current.licence_terms}
      <p>{current.licence_terms}</p>
    {/if}
    <div class="flex gap-2.5 rounded-lg border border-hairline bg-light-100 px-3 py-2.5">
      <Icon
        icon={mdiInformationOutline}
        size="16px"
        class="shrink-0 text-dark/80"
        aria-hidden="true"
      />
      <span class="flex min-w-0 flex-col gap-0.5">
        <span class="font-medium text-dark">{licenceSummary(current)}</span>
        {#if current.notes}
          <span class="text-caption text-dark/75">{current.notes}</span>
        {/if}
      </span>
    </div>
  </ConfirmDialog>
{/if}
