<script lang="ts">
	import type { Snippet } from 'svelte';

	/** Form field with a label and a hint. */
	let { label, hint, children }: { label: string; hint?: string; children: Snippet } = $props();
</script>

<label class="flex flex-col gap-1 text-sm">
	<span class="font-medium text-text">{label}</span>
	{@render children()}
	{#if hint}<span class="text-xs text-faint">{hint}</span>{/if}
</label>
