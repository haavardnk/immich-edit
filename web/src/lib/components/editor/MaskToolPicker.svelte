<script lang="ts">
  import { Button, Icon } from '@immich/ui';
  import { mdiDownloadOutline } from '@mdi/js';
  import { lockedAria } from '#lib/actions/lockedAria.ts';
  import type { AssetFace } from '#lib/api/faces.ts';
  import type { MaskKind } from '#lib/api/masks.ts';
  import MenuFlyout from '#lib/components/MenuFlyout.svelte';
  import MenuRow from '#lib/components/MenuRow.svelte';
  import MaskPeopleRows from '#lib/components/editor/MaskPeopleRows.svelte';
  import {
    aiTools,
    MANUAL_TOOLS,
    sceneGroupIcon,
    scenePick,
    type AiSubmenu,
    type ToolPick
  } from '#lib/panels/maskToolCatalog.ts';
  import type { PartsGroup, SceneGroup } from '#lib/types/masks.ts';
  import { keysFor } from '#lib/shortcuts/labels.ts';

  let {
    aiKinds,
    sceneGroups = [],
    peopleMasks = false,
    parts = [],
    offerParts = false,
    assetId = null,
    faces = [],
    aiUnavailable = null,
    busy = false,
    onpick,
    ondismiss
  }: {
    aiKinds: { kind: MaskKind; installed: boolean }[];
    sceneGroups?: SceneGroup[];
    peopleMasks?: boolean;
    parts?: PartsGroup[];
    offerParts?: boolean;
    assetId?: string | null;
    faces?: AssetFace[];
    aiUnavailable?: string | null;
    busy?: boolean;
    onpick: (pick: ToolPick) => void;
    ondismiss?: () => void;
  } = $props();

  let submenuOpen = $state<AiSubmenu | null>(null);
  let groupOpen = $state<string | null>(null);

  const tools = $derived(aiTools(aiKinds, { people: peopleMasks, parts: parts.length > 0 }));

  function submenuChange(id: AiSubmenu): (next: boolean) => void {
    return (next) => {
      if (next) submenuOpen = id;
      else if (submenuOpen === id) submenuOpen = null;
      if (submenuOpen !== 'scene') groupOpen = null;
    };
  }

  function groupChange(id: string): (next: boolean) => void {
    return (next) => {
      if (next) groupOpen = id;
      else if (groupOpen === id) groupOpen = null;
    };
  }
</script>

<div class="w-56 py-1">
  {#if tools.length > 0}
    <div class="section-label px-3 pt-1 pb-1 text-dark/65">AI</div>
    {#each tools as entry (entry.id)}
      {#if entry.submenu === 'people'}
        <MenuFlyout
          open={submenuOpen === 'people'}
          onOpenChange={submenuChange('people')}
          onDismiss={ondismiss}
          icon={entry.icon}
          label={entry.label}
          disabled={busy}
          anchor="left"
          contentClass="flex w-60 flex-col py-1"
        >
          <div class="flex max-h-[28rem] flex-col overflow-y-auto" data-people-list>
            <MaskPeopleRows
              {assetId}
              {faces}
              {busy}
              {peopleMasks}
              {parts}
              {offerParts}
              {onpick}
              {ondismiss}
            />
          </div>
        </MenuFlyout>
      {:else if entry.submenu === 'scene'}
        <MenuFlyout
          open={submenuOpen === 'scene'}
          onOpenChange={submenuChange('scene')}
          onDismiss={ondismiss}
          icon={entry.icon}
          label={entry.label}
          disabled={busy}
          anchor="left"
          contentClass="flex w-64 flex-col py-1"
        >
          {#each sceneGroups as group (group.id)}
            <MenuFlyout
              open={groupOpen === group.id}
              onOpenChange={groupChange(group.id)}
              onDismiss={ondismiss}
              icon={sceneGroupIcon(group.id)}
              label={group.name}
              disabled={busy}
              anchor="left"
              contentClass="flex w-44 flex-col py-1"
            >
              {#each group.classes as cls (cls.id)}
                <MenuRow
                  label={cls.name}
                  disabled={busy}
                  onclick={() => onpick(scenePick(cls.id))}
                />
              {/each}
            </MenuFlyout>
          {/each}
        </MenuFlyout>
      {:else}
        <Button
          type="button"
          size="tiny"
          variant="ghost"
          color="secondary"
          class="w-full items-start justify-start gap-2.5 rounded-none px-3 py-1.5 text-left {entry.installed &&
          !entry.locked
            ? ''
            : 'text-dark/65'}"
          disabled={busy && entry.installed && entry.generates}
          aria-label={entry.name}
          {@attach lockedAria(entry.locked !== null)}
          onclick={() => onpick(entry.pick)}
        >
          <Icon
            icon={entry.icon}
            size="14px"
            class="mt-0.5 shrink-0 opacity-70"
            aria-hidden="true"
          />
          <span class="flex-1 min-w-0">
            <span class="block text-xs truncate">{entry.label}</span>
            {#if entry.hint}
              <span class="block text-micro text-dark/65 truncate">{entry.hint}</span>
            {/if}
          </span>
          {#if !entry.installed}
            <Icon
              icon={mdiDownloadOutline}
              size="14px"
              class="mt-0.5 shrink-0"
              aria-hidden="true"
            />
          {/if}
        </Button>
      {/if}
    {/each}
    <div class="my-1 border-t border-hairline"></div>
  {:else if aiUnavailable}
    <div class="section-label px-3 pt-1 pb-1 text-dark/65">AI</div>
    <div class="px-3 pb-2 text-micro text-dark/65 leading-snug">
      {aiUnavailable}
    </div>
    <div class="my-1 border-t border-hairline"></div>
  {/if}
  <div class="section-label px-3 pt-1 pb-1 text-dark/65">Manual</div>
  {#each MANUAL_TOOLS as item (item.tool)}
    <Button
      type="button"
      size="tiny"
      variant="ghost"
      color="secondary"
      class="w-full items-start justify-start gap-2.5 rounded-none px-3 py-1.5 text-left"
      onclick={() => onpick({ kind: 'manual', tool: item.tool })}
    >
      <Icon icon={item.icon} size="14px" class="mt-0.5 shrink-0 opacity-70" aria-hidden="true" />
      <span class="flex-1 min-w-0 truncate text-xs">{item.label}</span>
      {#if item.bind}
        <span class="mt-0.5 shrink-0 font-mono text-micro text-dark/65" aria-hidden="true">
          {keysFor(item.bind)}
        </span>
      {/if}
    </Button>
  {/each}
</div>
