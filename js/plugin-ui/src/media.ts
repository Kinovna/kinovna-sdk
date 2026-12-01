// Media analysis (`host.files.media_info`): types and formatting of track data.

export interface MediaStream {
	index: number;
	kind: 'video' | 'audio' | 'subtitle' | 'attachment' | string;
	codec: string;
	codec_name: string | null;
	language: string | null;
	title: string | null;
	bitrate: number | null;
	width: number | null;
	height: number | null;
	frame_rate: number | null;
	bit_depth: number | null;
	hdr: string[];
	channels: number | null;
	channel_layout: string | null;
	sample_rate: number | null;
	default: boolean;
	forced: boolean;
	sdh: boolean;
	commentary: boolean;
}

/** External subtitles and audio next to the video. */
export interface ExternalTrackFile {
	path: string;
	kind: string;
	codec: string;
	language: string | null;
	forced: boolean;
	sdh: boolean;
}

/** Media analysis (ffprobe + MediaInfo on the server). */
export interface MediaInfo {
	container: string | null;
	duration_ms: number | null;
	bitrate: number | null;
	chapters: number;
	streams: MediaStream[];
	external: ExternalTrackFile[];
}

export function formatDuration(ms: number | null): string {
	if (ms === null) return '';
	const total = Math.round(ms / 1000);
	const h = Math.floor(total / 3600);
	const m = Math.floor((total % 3600) / 60);
	const s = total % 60;
	const pad = (n: number) => String(n).padStart(2, '0');
	return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

export function formatBitrate(bps: number | null, lang: string): string {
	if (!bps) return '';
	const format = new Intl.NumberFormat(lang, { maximumFractionDigits: 1 });
	return bps >= 1_000_000 ? `${format.format(bps / 1_000_000)} Mb/s` : `${format.format(bps / 1000)} kb/s`;
}

/** Audio channels: layout (`5.1(side)` → `5.1`), otherwise by count. */
export function channelsLabel(channels: number | null, layout: string | null): string {
	const fromLayout = layout?.match(/^\d+\.\d+/)?.[0];
	if (fromLayout) return fromLayout;
	if (layout === 'stereo' || channels === 2) return '2.0';
	if (layout === 'mono' || channels === 1) return '1.0';
	if (channels === 6) return '5.1';
	if (channels === 8) return '7.1';
	return channels ? String(channels) : '';
}

/** Bibliographic ISO 639-2 codes → terminologic ones understood by `Intl.DisplayNames`. */
const BIBLIOGRAPHIC: Record<string, string> = {
	cze: 'ces', slo: 'slk', ger: 'deu', fre: 'fra', dut: 'nld', chi: 'zho', gre: 'ell', per: 'fas',
	rum: 'ron', alb: 'sqi', arm: 'hye', baq: 'eus', bur: 'mya', geo: 'kat', ice: 'isl', mac: 'mkd',
	mao: 'mri', may: 'msa', tib: 'bod', wel: 'cym'
};

/** Language name in the user language (`cze` → "Czech"); `null` = unknown. */
export function languageName(code: string | null, lang: string): string | null {
	const raw = code?.trim().toLowerCase();
	if (!raw || raw === 'und' || raw === 'unk' || raw === 'mis' || raw === 'zxx') return null;
	const normalized = BIBLIOGRAPHIC[raw] ?? raw;
	try {
		const name = new Intl.DisplayNames([lang], { type: 'language' }).of(normalized);
		return name && name.toLowerCase() !== normalized ? name : raw;
	} catch {
		return raw;
	}
}
