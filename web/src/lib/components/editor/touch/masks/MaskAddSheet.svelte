<script lang="ts">
  import MenuRow from '#lib/components/MenuRow.svelte';
  import ActionSheet from '#lib/components/sheet/ActionSheet.svelte';
  import { push, type PushDirection } from '#lib/motion/push.ts';
  import {
    aiTools,
    MANUAL_TOOLS,
    MISSING_MODEL,
    sceneGroupIcon,
    sceneGroupPreview,
    scenePick,
    type ToolPick
  } from '#lib/panels/maskToolCatalog.ts';
  import { runPick, type MaskTarget } from '#lib/panels/maskTools.ts';
  import { editor } from '#lib/stores/editor.svelte.ts';
  import { maskModels } from '#lib/stores/maskModels.svelte.ts';
  import { firstFocusable } from '#lib/utils/focusable.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiChevronLeft, mdiChevronRight, mdiDownloadOutline } from '@mdi/js';

  let { target, onclose }: { target: MaskTarget | null; onclose: () => void } = $props();

  type Page = { view: 'tools' } | { view: 'groups' } | { view: 'classes'; group: string };

  let page = $state<Page>({ view: 'tools' });
  let pane = $state<HTMLElement | null>(null);
  let shown = $state<MaskTarget>({ layerId: null, mode: 'add' });

  $effect.pre(() => {
    if (target) shown = target;
  });

  const layerName = $derived(
    editor.edits.masks.find((layer) => layer.id === shown.layerId)?.name ?? ''
  );
  const title = $derived.by(() => {
    if (!shown.layerId) return 'New mask';
    if (shown.mode === 'subtract') return `Subtract from “${layerName}”`;
    if (shown.mode === 'intersect') return `Intersect with “${layerName}”`;
    return `Add to “${layerName}”`;
  });
  const subtitle = $derived.by(() => {
    if (!shown.layerId) return 'Pick a tool to start a mask.';
    if (shown.mode === 'subtract') return 'Pick a tool. Its area is cut out of the mask.';
    if (shown.mode === 'intersect') return 'Pick a tool. Only the overlap stays.';
    return 'Pick a tool. Its area joins the mask.';
  });
  const tools = $derived(aiTools(maskModels.kinds));
  const group = $derived.by(() => {
    if (page.view !== 'classes') return null;
    const id = page.group;
    return maskModels.sceneGroups.find((entry) => entry.id === id) ?? null;
  });
  const heading = 'section-label px-4 pt-3 pb-1.5 text-dark/65';
  const back = 'font-medium text-primary';
  const cell =
    'h-auto w-full rounded-none border-hairline px-3.5 py-3 font-normal text-dark not-disabled:hover:bg-dark/5';

  const manual = $derived(
    shown.layerId
      ? [...MANUAL_TOOLS].sort((a, b) => Number(b.tool === 'brush') - Number(a.tool === 'brush'))
      : MANUAL_TOOLS
  );

  function pick(choice: ToolPick): void {
    runPick(shown, choice);
  }

  function go(next: Page, direction: PushDirection): void {
    const focused = pane?.contains(document.activeElement) ?? false;
    push(pane, direction, () => (page = next));
    const shown = pane?.firstElementChild;
    if (focused && shown) firstFocusable(shown)?.focus({ preventScroll: true });
  }
</script>

{#snippet aiSection()}
  {#if tools.length > 0}
    <span class={heading}>AI</span>
    <div class="grid grid-cols-2 border-t border-hairline">
      {#each tools as entry, index (entry.id)}
        <Button
          type="button"
          variant="ghost"
          color="secondary"
          class="{cell} justify-start gap-3 border-b text-left {index % 2 === 0 ? 'border-r' : ''}"
          aria-label={entry.label}
          disabled={editor.maskGenerating && entry.installed && entry.generates}
          data-menu-row
          data-menu-stay={entry.scene ? '' : undefined}
          onclick={() => {
            if (entry.scene) go({ view: 'groups' }, 'forward');
            else pick(entry.pick);
          }}
        >
          <Icon icon={entry.icon} size="20px" class="shrink-0 opacity-80" aria-hidden="true" />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm {entry.installed ? '' : 'text-dark/65'}">
              {entry.label}
            </span>
            {#if !entry.installed}
              <span class="line-clamp-2 text-xs leading-tight text-warning">
                {MISSING_MODEL}
              </span>
            {/if}
          </span>
          {#if !entry.installed}
            <Icon icon={mdiDownloadOutline} size="20px" class="shrink-0" aria-hidden="true" />
          {:else if entry.scene}
            <Icon
              icon={mdiChevronRight}
              size="20px"
              class="shrink-0 opacity-70"
              aria-hidden="true"
            />
          {/if}
        </Button>
      {/each}
    </div>
  {:else if maskModels.unavailable}
    <span class={heading}>AI</span>
    <p class="px-4 pb-3 text-label leading-snug text-dark/65">{maskModels.unavailable}</p>
  {/if}
{/snippet}

{#snippet shapeTools()}
  <span class={heading}>Shapes</span>
  <div class="grid grid-cols-3 border-t border-hairline">
    {#each manual as item, index (item.tool)}
      <Button
        type="button"
        variant="ghost"
        color="secondary"
        class="{cell} flex-col justify-center gap-1.5 text-center {index % 3 < 2
          ? 'border-r'
          : ''} {index < manual.length - 3 ? 'border-b' : ''}"
        aria-label={item.label}
        data-menu-row
        onclick={() => pick({ kind: 'manual', tool: item.tool })}
      >
        <Icon icon={item.icon} size="20px" class="opacity-80" aria-hidden="true" />
        <span class="text-label leading-tight">{item.label}</span>
      </Button>
    {/each}
  </div>
{/snippet}

<ActionSheet
  open={target !== null}
  onOpenChange={(next) => {
    if (!next) onclose();
  }}
  onExited={() => (page = { view: 'tools' })}
  {title}
>
  <div
    class="flex flex-col items-center gap-0.5 border-b border-hairline px-4 pt-3.5 pb-3 text-center"
  >
    <span class="text-body font-semibold" aria-hidden="true">{title}</span>
    <span class="text-label text-dark/65">{subtitle}</span>
  </div>
  <div class="relative flex flex-col" bind:this={pane}>
    {#if group}
      <div class="flex flex-col">
        <MenuRow
          icon={mdiChevronLeft}
          label={group.name}
          aria-label="Back to {group.name}"
          class={back}
          data-menu-stay
          onclick={() => go({ view: 'groups' }, 'back')}
        />
        {#each group.classes as cls (cls.id)}
          <MenuRow
            label={cls.name}
            disabled={editor.maskGenerating}
            onclick={() => pick(scenePick(cls.id))}
          />
        {/each}
      </div>
    {:else if page.view !== 'tools'}
      <div class="flex flex-col">
        <MenuRow
          icon={mdiChevronLeft}
          label="Scene"
          aria-label="Back to Scene"
          class={back}
          data-menu-stay
          onclick={() => go({ view: 'tools' }, 'back')}
        />
        {#each maskModels.sceneGroups as entry (entry.id)}
          <MenuRow
            icon={sceneGroupIcon(entry.id)}
            class="touch:h-15"
            data-menu-stay
            onclick={() => go({ view: 'classes', group: entry.id }, 'forward')}
          >
            <span class="flex min-w-0 flex-auto flex-col">
              <span class="truncate">{entry.name}</span>
              <span class="truncate text-label text-dark/65">{sceneGroupPreview(entry)}</span>
            </span>
            <Icon
              icon={mdiChevronRight}
              size="20px"
              class="shrink-0 opacity-70"
              aria-hidden="true"
            />
          </MenuRow>
        {/each}
      </div>
    {:else}
      <div class="flex flex-col">
        {#if shown.layerId}
          {@render shapeTools()}
          {@render aiSection()}
        {:else}
          {@render aiSection()}
          {@render shapeTools()}
        {/if}
      </div>
    {/if}
  </div>
</ActionSheet>
