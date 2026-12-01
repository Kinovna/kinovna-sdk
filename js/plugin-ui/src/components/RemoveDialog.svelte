<script lang="ts">
	import { LoaderCircle, Trash2, TriangleAlert } from '@lucide/svelte';
	import Button from './Button.svelte';
	import Modal from './Modal.svelte';

	/** Removal confirmation (torrent, download…), optionally including the downloaded files. */
	let {
		open = $bindable(false),
		labels,
		onremove
	}: {
		open?: boolean;
		labels: {
			title: string;
			text: string;
			deleteFiles: string;
			deleteFilesHint: string;
			cancel: string;
			remove: string;
		};
		/** The error is let through, and the dialog then stays open. */
		onremove: (deleteFiles: boolean) => Promise<void>;
	} = $props();

	let deleteFiles = $state(false);
	let busy = $state(false);

	async function confirm() {
		busy = true;
		try {
			await onremove(deleteFiles);
			open = false;
		} catch {
			// the caller showed the error
		} finally {
			busy = false;
		}
	}
</script>

<Modal title={labels.title} bind:open closeLabel={labels.cancel}>
	<div class="flex flex-col gap-4 text-sm">
		<p class="text-text">{labels.text}</p>
		<label class="flex items-start gap-2 text-text">
			<input type="checkbox" class="mt-0.5 accent-[var(--color-danger)]" bind:checked={deleteFiles} />
			<span>
				{labels.deleteFiles}
				{#if deleteFiles}<span class="mt-1 flex items-center gap-1 text-xs text-danger"><TriangleAlert size={12} />{labels.deleteFilesHint}</span>{/if}
			</span>
		</label>
	</div>
	{#snippet actions()}
		<Button variant="ghost" onclick={() => (open = false)}>{labels.cancel}</Button>
		<Button variant="danger" disabled={busy} onclick={confirm}>
			{#if busy}<LoaderCircle size={14} class="animate-spin" />{:else}<Trash2 size={14} />{/if}{labels.remove}
		</Button>
	{/snippet}
</Modal>
