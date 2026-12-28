<script lang="ts">
  import { Button } from '@immich/ui';
  import type { Snippet } from 'svelte';

  let {
    onclick,
    href,
    target,
    children,
    ...rest
  }: {
    onclick?: () => void;
    href?: string;
    target?: string;
    children: Snippet;
  } & Record<string, unknown> = $props();
</script>

<Button
  size="tiny"
  variant="ghost"
  color="secondary"
  class="-ml-2 px-2 touch:h-11 touch:text-label"
  {onclick}
  {href}
  {target}
  {...rest}
>
  {@render children()}
</Button>
