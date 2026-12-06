<script lang="ts">
  import EditableLabel from '#lib/components/EditableLabel.svelte';
  import { reveal } from '#lib/motion/reveal.ts';
  import { Button, IconButton } from '@immich/ui';
  import { mdiCheck, mdiClose } from '@mdi/js';
  import { untrack } from 'svelte';

  let {
    initial,
    ariaLabel,
    placeholder,
    required = true,
    validate,
    maxlength,
    onsave,
    oncancel
  }: {
    initial: string;
    ariaLabel: string;
    placeholder?: string;
    required?: boolean;
    validate?: (name: string) => string | null;
    maxlength?: number;
    onsave: (name: string) => Promise<void>;
    oncancel: () => void;
  } = $props();

  const uid = $props.id();
  let value = $state(untrack(() => initial));
  let busy = $state(false);

  const error = $derived(validate?.(value) ?? null);
  const blocked = $derived(busy || error !== null || (required && !value.trim()));

  async function save(): Promise<void> {
    if (blocked) return;
    busy = true;
    try {
      await onsave(value);
    } finally {
      busy = false;
    }
  }
</script>

<div class="flex min-w-0 flex-1 flex-col">
  <div class="flex min-w-0 items-center gap-0.5 touch:gap-2">
    <div class="min-w-0 flex-1">
      <EditableLabel
        compact
        {ariaLabel}
        {placeholder}
        describedBy={error ? `${uid}-error` : undefined}
        {maxlength}
        bind:value
        oncommit={save}
        {oncancel}
      />
    </div>
    <IconButton
      size="tiny"
      variant="ghost"
      color="secondary"
      class="touch:hidden"
      icon={mdiCheck}
      title="Save"
      aria-label="Save name"
      disabled={blocked}
      onclick={() => void save()}
    />
    <IconButton
      size="tiny"
      variant="ghost"
      color="secondary"
      class="touch:hidden"
      icon={mdiClose}
      title="Cancel"
      aria-label="Cancel"
      onclick={oncancel}
    />
    <Button
      size="small"
      variant="ghost"
      color="primary"
      class="hidden min-h-11 font-semibold touch:inline-flex"
      disabled={blocked}
      onclick={() => void save()}
    >
      Save
    </Button>
  </div>
  {#if error}
    <div transition:reveal class="pt-1">
      <p
        id="{uid}-error"
        class="rounded-lg bg-danger/10 px-2.5 py-1.5 text-xs leading-snug text-danger-800 touch:text-label"
      >
        {error}
      </p>
    </div>
  {/if}
</div>
