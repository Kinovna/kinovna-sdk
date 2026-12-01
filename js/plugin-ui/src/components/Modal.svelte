<script lang="ts">
	import { X } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	/** Dialog in the Kinovna style (native `<dialog>`: focus, Esc, overlay). */
	let {
		title,
		open = $bindable(false),
		closeLabel,
		size = 'md',
		onrequestclose,
		children,
		actions
	}: {
		title: string;
		open?: boolean;
		closeLabel: string;
		/** `xl` = file preview (wide, the content scrolls). */
		size?: 'md' | 'xl';
		/** Closing with the cross or Esc; without it the dialog closes immediately (e.g. unsaved changes ask first). */
		onrequestclose?: () => void;
		children: Snippet;
		actions?: Snippet;
	} = $props();

	function requestClose() {
		if (onrequestclose) onrequestclose();
		else open = false;
	}

	/** Opens or closes the native dialog according to `open`. */
	function sync(node: HTMLDialogElement) {
		if (open && !node.open) node.showModal();
		if (!open && node.open) node.close();
	}
</script>

{#if open}
	<dialog
		{@attach sync}
		onclose={() => (open = false)}
		oncancel={(e) => {
			e.preventDefault();
			requestClose();
		}}
		class={[
			'm-auto flex-col rounded-2xl border border-line bg-surface p-0 text-text shadow-2xl backdrop:bg-black/70 backdrop:backdrop-blur-sm open:flex',
			size === 'xl' ? 'h-[min(52rem,calc(100vh-2rem))] w-[min(72rem,calc(100vw-2rem))]' : 'w-[min(32rem,calc(100vw-2rem))]'
		]}
	>
		<header class="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
			<h2 class="min-w-0 truncate text-base font-semibold">{title}</h2>
			<button class="rounded-lg p-1.5 text-muted hover:bg-surface-2 hover:text-text" aria-label={closeLabel} onclick={requestClose}>
				<X size={18} />
			</button>
		</header>
		<div class={['px-5 py-4', size === 'xl' && 'min-h-0 flex-1 overflow-auto']}>{@render children()}</div>
		{#if actions}
			<footer class="flex items-center justify-end gap-2 border-t border-line px-5 py-3">{@render actions()}</footer>
		{/if}
	</dialog>
{/if}
