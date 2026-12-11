<script lang="ts">
  import { yieldPointerKeys } from '#lib/utils/pointerFocus.ts';
  import { Collapsible } from 'bits-ui';

  let { children, ...rest }: Collapsible.TriggerProps = $props();
</script>

<Collapsible.Trigger {...rest}>
  {#snippet child({ props })}
    <button {...yieldPointerKeys(props)}>{@render children?.()}</button>
  {/snippet}
</Collapsible.Trigger>
