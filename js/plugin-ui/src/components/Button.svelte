<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	/** Button in the Kinovna style. */
	let {
		variant = 'secondary',
		size = 'md',
		children,
		class: className,
		...rest
	}: HTMLButtonAttributes & { variant?: 'primary' | 'secondary' | 'ghost' | 'danger'; size?: 'sm' | 'md'; children: Snippet } = $props();
</script>

<button
	{...rest}
	class={[
		'inline-flex items-center justify-center gap-2 rounded-lg font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-50',
		size === 'sm' ? 'px-2.5 py-1.5 text-xs' : 'px-3.5 py-2 text-sm',
		variant === 'primary' && 'bg-accent text-accent-ink hover:bg-accent-strong',
		variant === 'secondary' && 'border border-line bg-surface-2 text-text hover:bg-surface-3',
		variant === 'ghost' && 'text-muted hover:bg-surface-2 hover:text-text',
		variant === 'danger' && 'bg-danger/15 text-danger hover:bg-danger/25',
		className
	]}
>
	{@render children()}
</button>
