<script lang="ts">
	import { FileDown } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	/** Area for dragging files in with the mouse (e.g. `.nzb`, `.torrent`); shows an overlay while dragging. */
	let {
		accept,
		label,
		ondrop,
		children,
		class: className
	}: {
		/** Extensions including the dot (`['.nzb']`); other files are ignored. */
		accept: string[];
		/** Overlay text ("Drop .nzb files here"). */
		label: string;
		ondrop: (files: File[]) => void;
		children: Snippet;
		class?: string;
	} = $props();

	/** Nesting of dragenter/dragleave (events also come from descendants). */
	let depth = $state(0);

	function hasFiles(event: DragEvent) {
		return event.dataTransfer?.types.includes('Files') ?? false;
	}

	function matching(list: FileList | undefined): File[] {
		return Array.from(list ?? []).filter((f) => accept.some((ext) => f.name.toLowerCase().endsWith(ext)));
	}

	function enter(event: DragEvent) {
		if (!hasFiles(event)) return;
		event.preventDefault();
		depth++;
	}

	function over(event: DragEvent) {
		if (!hasFiles(event)) return;
		event.preventDefault();
		if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
	}

	function leave(event: DragEvent) {
		if (!hasFiles(event)) return;
		depth = Math.max(0, depth - 1);
	}

	/** A file dropped outside the area would be opened by the browser instead of the page. */
	function block(event: DragEvent) {
		if (hasFiles(event)) event.preventDefault();
	}

	function drop(event: DragEvent) {
		if (!hasFiles(event)) return;
		event.preventDefault();
		depth = 0;
		const files = matching(event.dataTransfer?.files);
		if (files.length > 0) ondrop(files);
	}
</script>

<svelte:window ondragover={block} ondrop={block} />

<div class={['relative', className]} role="region" aria-label={label} ondragenter={enter} ondragover={over} ondragleave={leave} ondrop={drop}>
	{@render children()}
	{#if depth > 0}
		<div class="pointer-events-none absolute inset-0 z-50 flex flex-col items-center justify-center gap-2 rounded-xl border-2 border-dashed border-accent bg-bg/85 text-accent">
			<FileDown size={36} />
			<span class="text-sm font-medium">{label}</span>
		</div>
	{/if}
</div>
