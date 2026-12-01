// SDK for the web UI of plugin pages. The UI runs in an isolated frame and talks to Kinovna only
// over the bridge: plugin calls (`call`), messages, the confirmation dialog and navigation in Kinovna.
//
//   const kinovna = await connect();
//   const files = await kinovna.call<FileEntry[]>('list', { path: '/' });

import {
	isBridgeMessage,
	type HostMessage,
	type PluginContext,
	type PluginMessage,
	type ToastTone,
	type UploadEvent,
	type UploadFile
} from './protocol';

export * from './protocol';

/** Plugin call error (HTTP status and the message from the server or plugin). */
export class PluginCallError extends Error {
	constructor(
		readonly status: number,
		message: string
	) {
		super(message);
		this.name = 'PluginCallError';
	}
}

export interface Kinovna {
	readonly context: PluginContext;
	/** Calls a plugin method (`ui.call`); the server verifies the login and permissions again. */
	call<T = unknown>(method: string, params?: unknown): Promise<T>;
	/** Does the user have the permission (e.g. `plugin.filemanager.write`)? */
	can(permission: string): boolean;
	toast(message: string, tone?: ToastTone): void;
	/** Kinovna confirmation dialog. */
	confirm(options: { title: string; message: string; confirm?: string; danger?: boolean }): Promise<boolean>;
	/** Navigates to a Kinovna page (e.g. `/items/…`). */
	navigate(href: string): void;
	/**
	 * Uploads files via Kinovna: for each one calls the plugin method `method` (file parameters
	 * and `size`), which opens the upload (`host.files.upload`) and the data goes to the server in parts.
	 * Returns after queueing; progress is shown by Kinovna, results are reported to `onUpload`.
	 */
	upload(method: string, files: UploadFile[]): Promise<void>;
	/** Result of each file upload (returns an unsubscribe function). */
	onUpload(listener: (event: UploadEvent) => void): () => void;
}

function send(message: PluginMessage) {
	// the frame has an isolated origin: the parent is always Kinovna, which embedded the page
	window.parent.postMessage(message, '*');
}

/** Kinovna theme into the document CSS variables (the page uses them in its styles). */
function applyTheme(theme: Record<string, string>) {
	for (const [name, value] of Object.entries(theme)) document.documentElement.style.setProperty(name, value);
}

/** Connects the UI to Kinovna and waits for the initial data (user, language, theme). */
export function connect(): Promise<Kinovna> {
	let nextId = 1;
	const uploadListeners = new Set<(event: UploadEvent) => void>();
	const pending = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();

	return new Promise((ready) => {
		window.addEventListener('message', (event: MessageEvent) => {
			if (event.source !== window.parent || !isBridgeMessage(event.data)) return;
			const msg = event.data as HostMessage;
			if (msg.type === 'init') {
				applyTheme(msg.context.theme);
				document.documentElement.lang = msg.context.lang;
				const context = msg.context;
				ready({
					context,
					call<T>(method: string, params?: unknown) {
						const id = nextId++;
						return new Promise<T>((resolve, reject) => {
							pending.set(id, { resolve: resolve as (v: unknown) => void, reject });
							send({ kinovna: 1, type: 'call', id, method, params });
						});
					},
					can: (permission) => context.user.role === 'admin' || context.user.permissions.includes(permission),
					toast: (message, tone = 'info') => send({ kinovna: 1, type: 'toast', tone, message }),
					confirm(options) {
						const id = nextId++;
						return new Promise<boolean>((resolve) => {
							pending.set(id, { resolve: resolve as (v: unknown) => void, reject: () => resolve(false) });
							send({ kinovna: 1, type: 'confirm', id, ...options });
						});
					},
					navigate: (href) => send({ kinovna: 1, type: 'navigate', href }),
					upload(method, files) {
						const id = nextId++;
						return new Promise<void>((resolve, reject) => {
							pending.set(id, { resolve: () => resolve(), reject });
							send({ kinovna: 1, type: 'upload', id, method, files });
						});
					},
					onUpload(listener) {
						uploadListeners.add(listener);
						return () => uploadListeners.delete(listener);
					}
				});
				return;
			}
			if (msg.type === 'uploaded') {
				for (const listener of uploadListeners) listener(msg.event);
				return;
			}
			const waiting = pending.get(msg.id);
			if (!waiting) return;
			pending.delete(msg.id);
			if (msg.type === 'confirmed') waiting.resolve(msg.value);
			else if (msg.ok) waiting.resolve(msg.result);
			else waiting.reject(new PluginCallError(msg.error.status, msg.error.message));
		});
		send({ kinovna: 1, type: 'ready' });
	});
}
