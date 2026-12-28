import { toasts } from '#lib/stores/toasts.svelte.ts';

export async function copyText(text: string, name: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    toasts.push('success', `Copied the ${name}`);
  } catch (error) {
    toasts.fail(`Could not copy the ${name}`, error);
  }
}
