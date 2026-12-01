// Bridge between Kinovna and the plugin web UI (a page in an isolated frame).
// Messages go over postMessage; each carries `kinovna: 1` (bridge version).

export const BRIDGE_VERSION = 1;

/** Who uses the page (role and permissions verified by the server). */
export interface PluginUser {
	id: string;
	username: string;
	/** Role key (`admin`, `user`, custom). */
	role: string;
	roleName: string;
	/** Specific permissions (including `plugin.<id>.*`). */
	permissions: string[];
}

/** Initial data for the page: user, language and Kinovna theme. */
export interface PluginContext {
	plugin: string;
	page: string;
	user: PluginUser;
	/** `cs`, `sk`, `en`… */
	lang: string;
	/** CSS variables of the Kinovna theme (`--color-bg`, `--color-accent`…). */
	theme: Record<string, string>;
}

export type ToastTone = 'info' | 'success' | 'error';

/** File to upload: `params` is passed to the plugin method (with the `size` added). */
export interface UploadFile {
	file: File;
	params: Record<string, unknown>;
}

/**
 * Result of uploading one file (reported by Kinovna to the page while it is open).
 * The upload itself runs in Kinovna, so it continues after leaving the page.
 */
export interface UploadEvent {
	state: 'done' | 'failed' | 'cancelled';
	name: string;
	params: Record<string, unknown>;
	error?: string;
}

/** Messages from the plugin UI to Kinovna. */
export type PluginMessage =
	| { kinovna: 1; type: 'ready' }
	| { kinovna: 1; type: 'call'; id: number; method: string; params?: unknown }
	| { kinovna: 1; type: 'toast'; tone: ToastTone; message: string }
	| { kinovna: 1; type: 'confirm'; id: number; title: string; message: string; confirm?: string; danger?: boolean }
	| { kinovna: 1; type: 'navigate'; href: string }
	/**
	 * File upload: for each one Kinovna calls the plugin method (`method`, returns
	 * `{ id }` from `host.files.upload`) and sends the data to the server in parts.
	 */
	| { kinovna: 1; type: 'upload'; id: number; method: string; files: UploadFile[] };

/** Messages from Kinovna to the plugin UI. */
export type HostMessage =
	| { kinovna: 1; type: 'init'; context: PluginContext }
	| { kinovna: 1; type: 'result'; id: number; ok: true; result: unknown }
	| { kinovna: 1; type: 'result'; id: number; ok: false; error: { status: number; message: string } }
	| { kinovna: 1; type: 'confirmed'; id: number; value: boolean }
	| { kinovna: 1; type: 'uploaded'; event: UploadEvent };

export function isBridgeMessage(data: unknown): data is { kinovna: number; type: string } {
	return typeof data === 'object' && data !== null && (data as { kinovna?: unknown }).kinovna === BRIDGE_VERSION;
}
