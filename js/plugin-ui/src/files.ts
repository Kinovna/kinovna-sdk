// Files in the Kinovna storages as plugins return them from `host.files` (methods `roots` and `list`).

export interface StorageRoot {
	id: string;
	name: string;
	writable: boolean;
	path: string;
}

export interface FileEntry {
	name: string;
	path: string;
	dir: boolean;
	size: number | null;
	modified: string | null;
	/** The file is a version of a title in the library. */
	library: { item_id: string; file_id: string; title: string } | null;
}

/** A `search` hit (`kinovna_plugin_sdk::search`): an item and its storage. */
export interface SearchHit extends FileEntry {
	root_id: string;
}

export interface SearchResult {
	entries: SearchHit[];
	/** The search ended at the limit; these are not all hits. */
	truncated: boolean;
}

/** Link to the Files page (`filemanager` plugin): opens the folder, for a file its folder with the file highlighted. */
export function filesHref(rootId: string, path: string): string {
	return `/plugins/filemanager/files?${new URLSearchParams({ root: rootId, path })}`;
}

/** Video extensions. */
export const VIDEO = /\.(mkv|mk3d|webm|mp4|m4v|mov|avi|ts|m2ts|wmv)$/i;
