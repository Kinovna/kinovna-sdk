<script lang="ts" module>
	export interface SearchTexts {
		placeholder: string;
		here: string;
		everywhere: string;
		found: string;
		limited: string;
		close: string;
		searching: string;
	}

	const en: SearchTexts = {
		placeholder: 'Search by name…',
		here: 'This folder',
		everywhere: 'All storages',
		found: '{count} found for “{query}”',
		limited: 'First {count} found for “{query}” (search stopped at its limit, narrow it down)',
		close: 'Back to folder',
		searching: 'Searching…'
	};
	const cs: SearchTexts = {
		placeholder: 'Hledat podle názvu…',
		here: 'V této složce',
		everywhere: 'Ve všech úložištích',
		found: 'Nalezeno {count} pro „{query}“',
		limited: 'Prvních {count} nálezů pro „{query}“ (hledání narazilo na limit, upřesněte ho)',
		close: 'Zpět do složky',
		searching: 'Hledám…'
	};
	const sk: SearchTexts = {
		placeholder: 'Hľadať podľa názvu…',
		here: 'V tomto priečinku',
		everywhere: 'Vo všetkých úložiskách',
		found: 'Nájdené {count} pre „{query}“',
		limited: 'Prvých {count} nálezov pre „{query}“ (hľadanie narazilo na limit, spresnite ho)',
		close: 'Späť do priečinka',
		searching: 'Hľadám…'
	};

	/** Built-in search texts by the user language. */
	function defaultTexts(lang: string): SearchTexts {
		return ({ en, cs, sk } as Record<string, SearchTexts>)[lang] ?? en;
	}
</script>

<script lang="ts">
	import { ChevronRight, FileVideo, Folder, House, LoaderCircle, Search } from '@lucide/svelte';
	import { untrack } from 'svelte';
	import { VIDEO, type FileEntry, type SearchResult, type StorageRoot } from '../files';
	import { formatSize } from '../format';
	import type { Kinovna } from '../index';

	/**
	 * Selection of a file (default: videos) or a folder in the storages. Calls the plugin methods `roots`
	 * and `list` (`{ root_id, path }`), which return `host.files.roots` / `host.files.list`.
	 * Search: typing filters the open folder, Enter searches it and its subfolders, or all
	 * storages of the picker (method `files_search` = `kinovna_plugin_sdk::search::search_files`).
	 */
	let {
		kinovna,
		title,
		hint,
		labels,
		accept = (entry: FileEntry) => VIDEO.test(entry.name),
		selected = null,
		folder = null,
		location = $bindable(null),
		searchable = true,
		onopen
	}: {
		kinovna: Kinovna;
		title: string;
		hint?: string;
		labels: {
			storage: string;
			empty: string;
			/** Custom search texts (otherwise built-in by language); `found` and `limited` with `{count}` and `{query}`. */
			search?: SearchTexts;
		};
		/** Which files to offer (folders always). */
		accept?: (entry: FileEntry) => boolean;
		/** Highlighted file (`root_id` + path). */
		selected?: { rootId: string; path: string } | null;
		/** Folder in which the picker starts (takes precedence over the folder of the highlighted file). */
		folder?: { rootId: string; path: string } | null;
		/** Currently open folder (folder selection: `accept={() => false}` and a button next to the page). */
		location?: { rootId: string; path: string } | null;
		/** Search (the plugin must have the `files_search` method). */
		searchable?: boolean;
		onopen?: (rootId: string, entry: FileEntry) => void;
	} = $props();

	let texts = $derived(searchable ? (labels.search ?? defaultTexts(kinovna.context.lang)) : null);

	let roots = $state.raw<StorageRoot[]>([]);
	let rootId = $state('');
	let dir = $state('');
	let entries = $state.raw<FileEntry[]>([]);
	let loading = $state(true);
	let crumbs = $derived(dir ? dir.split('/') : []);

	let filter = $state('');
	/** Search all storages (otherwise in the open folder and subfolders). */
	let everywhere = $state(false);
	let searching = $state(false);
	let results = $state.raw<(SearchResult & { query: string }) | null>(null);
	let needle = $derived(filter.trim().toLowerCase());
	let shown = $derived(entries.filter((e) => (e.dir || accept(e)) && (!needle || e.name.toLowerCase().includes(needle))));
	let hits = $derived(results?.entries.filter((e) => rootNames.has(e.root_id) && (e.dir || accept(e))) ?? []);
	let rootNames = $derived(new Map(roots.map((r) => [r.id, r.name])));

	/** Request order: a slower older response is discarded after a newer one. */
	let request = 0;

	function fail(e: unknown) {
		kinovna.toast(e instanceof Error ? e.message : String(e), 'error');
	}

	async function browse(root: string, path: string) {
		const mine = ++request;
		loading = true;
		searching = false;
		try {
			const list = await kinovna.call<FileEntry[]>('list', { root_id: root, path });
			if (mine !== request) return;
			rootId = root;
			dir = path;
			entries = list;
			filter = '';
			results = null;
			location = { rootId: root, path };
		} catch (e) {
			if (mine === request) fail(e);
		} finally {
			if (mine === request) loading = false;
		}
	}

	/** Enter in search: the open folder and subfolders, or all storages (closer hits first). */
	async function search(event: SubmitEvent) {
		event.preventDefault();
		const query = filter.trim();
		if (query.length < 2) return;
		const mine = ++request;
		searching = true;
		try {
			const found = await kinovna.call<SearchResult>('files_search', everywhere ? { query } : { root_id: rootId, path: dir, query });
			if (mine === request) results = { ...found, query };
		} catch (e) {
			if (mine === request) fail(e);
		} finally {
			if (mine === request) searching = false;
		}
	}

	function format(text: string, query: string) {
		return text.replace('{count}', String(hits.length)).replace('{query}', query);
	}

	/** Starts in the folder of the highlighted file, otherwise in the first storage. */
	function start(_node: HTMLElement) {
		untrack(() => {
			void (async () => {
				try {
					roots = await kinovna.call<StorageRoot[]>('roots');
					const known = (at: { rootId: string; path: string } | null) => (at && roots.some((r) => r.id === at.rootId) ? at : null);
					const start = known(folder);
					const from = known(selected);
					if (start) await browse(start.rootId, start.path);
					else if (from) await browse(from.rootId, from.path.split('/').slice(0, -1).join('/'));
					else if (roots[0]) await browse(roots[0].id, '');
					else loading = false;
				} catch (e) {
					loading = false;
					fail(e);
				}
			})();
		});
	}
</script>

{#snippet row(root: string, entry: FileEntry, place: string | null)}
	{@const active = !entry.dir && selected?.rootId === root && selected.path === entry.path}
	<li>
		<button
			class={['flex w-full min-w-0 items-center gap-2 px-3 py-2 text-left text-sm hover:bg-surface-2', active && 'bg-accent/10 text-accent']}
			aria-current={active || undefined}
			onclick={() => (entry.dir ? browse(root, entry.path) : onopen?.(root, entry))}
		>
			{#if entry.dir}<Folder size={16} class="shrink-0 text-accent" />{:else}<FileVideo size={16} class="shrink-0 text-info" />{/if}
			<span class="flex min-w-0 flex-col">
				<span class="truncate">{entry.name}</span>
				{#if place !== null}<span class="truncate text-xs text-faint">{place}</span>{/if}
			</span>
			{#if !entry.dir}<span class="ml-auto shrink-0 text-xs text-faint tabular-nums">{formatSize(entry.size, kinovna.context.lang)}</span>{/if}
		</button>
	</li>
{/snippet}

<section class="flex flex-col gap-3 rounded-xl border border-line bg-surface p-4" {@attach start}>
	<div>
		<h2 class="text-lg font-semibold text-text">{title}</h2>
		{#if hint}<p class="text-sm text-muted">{hint}</p>{/if}
	</div>
	<div class="flex flex-wrap items-center gap-2">
		<select
			class="rounded-lg border border-line bg-bg px-3 py-2 text-sm text-text outline-none focus:border-accent"
			aria-label={labels.storage}
			value={rootId}
			onchange={(e) => browse(e.currentTarget.value, '')}
		>
			{#each roots as root (root.id)}<option value={root.id}>{root.name}</option>{/each}
		</select>
		<nav class="flex flex-wrap items-center gap-1 text-sm text-muted">
			<button class="rounded p-1 hover:bg-surface-2 hover:text-text" aria-label={labels.storage} onclick={() => browse(rootId, '')}><House size={14} /></button>
			{#each crumbs as crumb, i (i)}
				<ChevronRight size={12} />
				<button class="rounded px-1 hover:bg-surface-2 hover:text-text" onclick={() => browse(rootId, crumbs.slice(0, i + 1).join('/'))}>{crumb}</button>
			{/each}
		</nav>
		{#if texts}
			<form class="ml-auto flex flex-wrap items-center gap-2" onsubmit={search}>
				<div class="relative">
					<Search size={14} class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-faint" />
					<input
						type="search"
						bind:value={filter}
						placeholder={texts.placeholder}
						aria-label={texts.placeholder}
						class="w-56 rounded-lg border border-line bg-bg py-2 pr-2 pl-8 text-sm text-text outline-none focus:border-accent"
					/>
				</div>
				<div class="flex rounded-lg border border-line p-0.5 text-xs" role="radiogroup" aria-label={texts.placeholder}>
					{#each [false, true] as all (all)}
						<button
							type="button"
							role="radio"
							aria-checked={everywhere === all}
							class={['rounded-md px-2 py-1.5', everywhere === all ? 'bg-accent/15 text-accent' : 'text-muted hover:text-text']}
							onclick={() => (everywhere = all)}
						>
							{all ? texts.everywhere : texts.here}
						</button>
					{/each}
				</div>
			</form>
		{/if}
	</div>
	{#if texts && results}
		<div class="flex items-center gap-3 rounded-lg bg-surface-2 px-3 py-2 text-xs text-muted">
			<Search size={14} class="text-accent" />
			<span>{format(results.truncated ? texts.limited : texts.found, results.query)}</span>
			<button class="ml-auto text-accent hover:underline" onclick={() => (results = null)}>{texts.close}</button>
		</div>
	{/if}
	<ul class="relative max-h-[60vh] min-h-24 overflow-y-auto rounded-lg border border-line" aria-busy={loading || searching}>
		{#if loading || searching}
			<li class="absolute inset-0 flex items-center justify-center gap-2 bg-bg/60 text-sm text-muted">
				<LoaderCircle size={16} class="animate-spin text-accent" />{#if searching}{texts?.searching}{/if}
			</li>
		{/if}
		{#if results}
			{#each hits as hit (`${hit.root_id}/${hit.path}`)}
				{@const parent = hit.path.split('/').slice(0, -1).join('/') || '/'}
				{@render row(hit.root_id, hit, everywhere ? `${rootNames.get(hit.root_id) ?? ''}: ${parent}` : parent)}
			{:else}
				{#if !searching}<li class="px-3 py-6 text-center text-sm text-faint">{labels.empty}</li>{/if}
			{/each}
		{:else}
			{#each shown as entry (entry.path)}
				{@render row(rootId, entry, null)}
			{:else}
				{#if !loading}<li class="px-3 py-6 text-center text-sm text-faint">{labels.empty}</li>{/if}
			{/each}
		{/if}
	</ul>
</section>
