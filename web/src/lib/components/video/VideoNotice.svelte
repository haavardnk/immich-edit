<script lang="ts">
  import { shift } from '#lib/motion/shift.ts';
  import { Button, Icon } from '@immich/ui';
  import { mdiAlertCircleOutline, mdiRefresh } from '@mdi/js';

  type Cause = 'codec' | 'player';

  const COPY: Record<Cause, { title: string; body: string }> = {
    codec: {
      title: "This video can't play in this browser",
      body: 'Immich sent a format this browser cannot decode. A new upload plays once Immich finishes transcoding it; otherwise the Immich admin can change Video transcoding so it is always transcoded.'
    },
    player: {
      title: "The video player didn't load",
      body: 'immich-edit could not download its video player. Check the connection and retry.'
    }
  };

  let { cause, onRetry }: { cause: Cause; onRetry: () => void } = $props();

  const copy = $derived(COPY[cause]);
</script>

<div
  role="alert"
  data-testid="video-notice"
  data-video-notice
  class="dark pointer-events-auto mx-4 flex max-w-md items-start gap-3 rounded-lg border border-hairline bg-light px-5 py-4 text-dark shadow-popover"
  transition:shift={{ y: 8 }}
>
  <Icon
    icon={mdiAlertCircleOutline}
    size="24"
    class="mt-px shrink-0 text-warning"
    aria-hidden="true"
  />
  <div class="flex min-w-0 flex-col items-start gap-2">
    <p class="text-sm font-medium">{copy.title}</p>
    <p class="text-xs text-muted">{copy.body}</p>
    <Button
      size="small"
      variant="outline"
      color="secondary"
      class="mt-1 touch:min-h-11"
      leadingIcon={mdiRefresh}
      onclick={onRetry}
    >
      Retry
    </Button>
  </div>
</div>
