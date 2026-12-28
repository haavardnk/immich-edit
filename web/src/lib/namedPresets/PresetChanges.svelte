<script lang="ts">
  import { Badge, Button } from '@immich/ui';
  import { mdiCheck, mdiRestore } from '@mdi/js';

  let {
    name,
    onrevert,
    onupdate,
    onsettled
  }: {
    name: string;
    onrevert: () => void;
    onupdate: () => Promise<boolean>;
    onsettled: () => void;
  } = $props();

  let saving = $state(false);

  async function update(): Promise<void> {
    if (saving) return;
    saving = true;
    try {
      if (await onupdate()) onsettled();
    } finally {
      saving = false;
    }
  }

  function revert(): void {
    onrevert();
    onsettled();
  }
</script>

<div
  role="group"
  aria-label="Changes to {name}"
  class="mx-2 my-1.5 flex flex-wrap items-center gap-x-2.5 gap-y-2 rounded-lg bg-light-200 py-1.5 ps-3 pe-1.5 touch:mx-3 touch:gap-y-2.5 touch:p-3"
>
  <div class="flex min-w-0 flex-1 items-center gap-2 touch:min-w-40">
    <Badge size="tiny" color="secondary" class="shrink-0">Edited</Badge>
    <span class="truncate text-xs text-dark touch:text-body">{name}</span>
  </div>
  <div class="flex shrink-0 items-center gap-1 touch:grow touch:justify-end touch:gap-2">
    <Button
      size="tiny"
      variant="ghost"
      color="secondary"
      leadingIcon={mdiRestore}
      class="touch:min-h-11 touch:text-sm"
      aria-label="Revert to {name}"
      onclick={revert}
    >
      Revert
    </Button>
    <Button
      size="tiny"
      color="primary"
      leadingIcon={mdiCheck}
      class="touch:min-h-11 touch:flex-1 touch:text-sm"
      loading={saving}
      disabled={saving}
      aria-label="Update preset {name}"
      onclick={() => void update()}
    >
      Update preset
    </Button>
  </div>
</div>
