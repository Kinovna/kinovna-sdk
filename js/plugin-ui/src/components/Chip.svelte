<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	/** Round label button: a filter (filled when selected) or a toggle (`outline`, outlined when selected). */
	let {
		active,
		outline = false,
		children,
		...rest
	}: HTMLButtonAttributes & { active: boolean; outline?: boolean; children: Snippet } = $props();
</script>

<button
	type="button"
	{...rest}
	class={[
		'inline-flex items-center gap-1 rounded-full px-3 py-1.5 text-sm font-medium transition-colors',
		outline && 'border',
		outline && (active ? 'border-accent bg-accent/15 text-accent' : 'border-line text-muted hover:bg-surface-2 hover:text-text'),
		!outline && (active ? 'bg-accent text-accent-ink' : 'bg-surface-2 text-muted hover:bg-surface-3 hover:text-text')
	]}
>
	{@render children()}
</button>
