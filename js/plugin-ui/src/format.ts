// Formatting of values on plugin pages (by the user language).

/** File size (`4.5 GB`); `null` = empty text. */
export function formatSize(bytes: number | null, lang: string): string {
	if (bytes === null) return '';
	const units = ['B', 'KB', 'MB', 'GB', 'TB'];
	let value = bytes;
	let unit = 0;
	while (value >= 1024 && unit < units.length - 1) {
		value /= 1024;
		unit++;
	}
	return `${new Intl.NumberFormat(lang, { maximumFractionDigits: 1 }).format(value)} ${units[unit]}`;
}

/** Speed (`1.2 MB/s`). */
export function formatSpeed(bps: number, lang: string): string {
	return `${formatSize(bps, lang)}/s`;
}

/** Remaining time (`1 h 05 min`, `3 min`, `40 s`). */
export function formatEta(seconds: number): string {
	const h = Math.floor(seconds / 3600);
	const m = Math.floor((seconds % 3600) / 60);
	if (h >= 24) return `${Math.floor(h / 24)} d ${h % 24} h`;
	if (h > 0) return `${h} h ${String(m).padStart(2, '0')} min`;
	if (m > 0) return `${m} min`;
	return `${Math.max(1, Math.round(seconds))} s`;
}

/** Fraction done (0–100). */
export function percent(done: number, size: number): number {
	return size > 0 ? Math.min(100, (done / size) * 100) : 0;
}

/** File content as base64 (upload via a plugin call). */
export async function fileBase64(file: File): Promise<string> {
	const bytes = new Uint8Array(await file.arrayBuffer());
	let binary = '';
	for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
	return btoa(binary);
}

/** Age (`3 days ago`) from unix seconds; `null` = empty text. */
export function formatAge(unix: number | null, lang: string): string {
	if (unix === null) return '';
	const seconds = Math.round(unix - Date.now() / 1000);
	const rtf = new Intl.RelativeTimeFormat(lang, { numeric: 'auto' });
	const steps: [Intl.RelativeTimeFormatUnit, number][] = [
		['year', 365 * 86400],
		['month', 30 * 86400],
		['day', 86400],
		['hour', 3600],
		['minute', 60]
	];
	for (const [unit, size] of steps) {
		if (Math.abs(seconds) >= size) return rtf.format(Math.round(seconds / size), unit);
	}
	return rtf.format(0, 'minute');
}
