<script lang="ts">
	/** Progress indicator (download, copy…) in the Kinovna style; can also be embedded in text. */
	let {
		value,
		tone = 'accent',
		size = 'md',
		label
	}: {
		/** 0–100 */
		value: number;
		tone?: 'accent' | 'success' | 'danger' | 'muted';
		size?: 'sm' | 'md';
		/** Label for screen readers. */
		label?: string;
	} = $props();

	let clamped = $derived(Math.max(0, Math.min(100, value)));
</script>

<span
	class={['block overflow-hidden rounded-full bg-surface-3', size === 'sm' ? 'h-1' : 'h-2']}
	role="progressbar"
	aria-valuemin={0}
	aria-valuemax={100}
	aria-valuenow={Math.round(clamped)}
	aria-label={label}
>
	<span
		class={[
			'block h-full rounded-full transition-[width]',
			tone === 'accent' && 'bg-accent',
			tone === 'success' && 'bg-success',
			tone === 'danger' && 'bg-danger',
			tone === 'muted' && 'bg-faint'
		]}
		style:width={`${clamped}%`}
	></span>
</span>
