<script lang="ts" module>
	export interface MediaTexts {
		general: string;
		container: string;
		duration: string;
		size: string;
		bitrate: string;
		chapters: string;
		video: string;
		audio: string;
		subtitles: string;
		external: string;
		language: string;
		codec: string;
		details: string;
		unknownLanguage: string;
		flagDefault: string;
		flagForced: string;
		flagSdh: string;
		flagCommentary: string;
		noTracks: string;
	}

	const en: MediaTexts = {
		general: 'General',
		container: 'Container',
		duration: 'Duration',
		size: 'Size',
		bitrate: 'Bitrate',
		chapters: 'Chapters',
		video: 'Video',
		audio: 'Audio',
		subtitles: 'Subtitles',
		external: 'Files next to the video',
		language: 'Language',
		codec: 'Format',
		details: 'Details',
		unknownLanguage: 'Unknown',
		flagDefault: 'Default',
		flagForced: 'Forced',
		flagSdh: 'SDH',
		flagCommentary: 'Commentary',
		noTracks: 'None'
	};
	const cs: MediaTexts = {
		general: 'Obecné',
		container: 'Kontejner',
		duration: 'Délka',
		size: 'Velikost',
		bitrate: 'Datový tok',
		chapters: 'Kapitoly',
		video: 'Video',
		audio: 'Zvuk',
		subtitles: 'Titulky',
		external: 'Soubory vedle videa',
		language: 'Jazyk',
		codec: 'Formát',
		details: 'Podrobnosti',
		unknownLanguage: 'Neznámý',
		flagDefault: 'Výchozí',
		flagForced: 'Vynucené',
		flagSdh: 'Pro neslyšící',
		flagCommentary: 'Komentář',
		noTracks: 'Žádné'
	};
	const sk: MediaTexts = {
		general: 'Všeobecné',
		container: 'Kontajner',
		duration: 'Dĺžka',
		size: 'Veľkosť',
		bitrate: 'Dátový tok',
		chapters: 'Kapitoly',
		video: 'Video',
		audio: 'Zvuk',
		subtitles: 'Titulky',
		external: 'Súbory vedľa videa',
		language: 'Jazyk',
		codec: 'Formát',
		details: 'Podrobnosti',
		unknownLanguage: 'Neznámy',
		flagDefault: 'Predvolené',
		flagForced: 'Vynútené',
		flagSdh: 'Pre nepočujúcich',
		flagCommentary: 'Komentár',
		noTracks: 'Žiadne'
	};
</script>

<script lang="ts">
	import { AudioLines, Captions, FileText, Film, Info } from '@lucide/svelte';
	import type { Component } from 'svelte';
	import { formatSize } from '../format';
	import { channelsLabel, formatBitrate, formatDuration, languageName, type MediaInfo, type MediaStream } from '../media';

	/** Media analysis: general info, video, audio tracks, subtitles and files next to the video (texts by language). */
	let { info, size = null, lang }: { info: MediaInfo; size?: number | null; lang: string } = $props();

	let text = $derived(({ en, cs, sk } as Record<string, MediaTexts>)[lang] ?? en);

	function t(key: keyof MediaTexts): string {
		return text[key];
	}

	function baseName(path: string): string {
		return path.slice(path.lastIndexOf('/') + 1);
	}

	let video = $derived(info.streams.filter((s) => s.kind === 'video'));
	let audio = $derived(info.streams.filter((s) => s.kind === 'audio'));
	let subtitles = $derived(info.streams.filter((s) => s.kind === 'subtitle'));
	let number = $derived(new Intl.NumberFormat(lang, { maximumFractionDigits: 3 }));

	function language(code: string | null): string {
		return languageName(code, lang) ?? t('unknownLanguage');
	}

	function flags(s: { default?: boolean; forced: boolean; sdh: boolean; commentary?: boolean }): string[] {
		return [
			s.default && t('flagDefault'),
			s.forced && t('flagForced'),
			s.sdh && t('flagSdh'),
			s.commentary && t('flagCommentary')
		].filter((f): f is string => Boolean(f));
	}

	function codec(s: MediaStream): string {
		return s.codec_name ?? s.codec.toUpperCase();
	}

	function videoDetails(s: MediaStream): string {
		return [
			s.width && s.height ? `${s.width}×${s.height}` : null,
			s.frame_rate ? `${number.format(s.frame_rate)} fps` : null,
			s.bit_depth ? `${s.bit_depth} bit` : null,
			...s.hdr,
			formatBitrate(s.bitrate, lang) || null
		]
			.filter(Boolean)
			.join(' · ');
	}

	function audioDetails(s: MediaStream): string {
		return [
			channelsLabel(s.channels, s.channel_layout) || null,
			s.sample_rate ? `${number.format(s.sample_rate / 1000)} kHz` : null,
			formatBitrate(s.bitrate, lang) || null
		]
			.filter(Boolean)
			.join(' · ');
	}

	let general = $derived(
		[
			[t('container'), info.container?.toUpperCase() ?? ''],
			[t('duration'), formatDuration(info.duration_ms)],
			[t('size'), formatSize(size, lang)],
			[t('bitrate'), formatBitrate(info.bitrate, lang)],
			[t('chapters'), info.chapters > 0 ? String(info.chapters) : '']
		].filter(([, value]) => value)
	);
</script>

{#snippet section(title: string, Icon: Component<{ size?: number; class?: string }>, count: number)}
	<h3 class="mb-2 flex items-center gap-2 text-xs font-semibold tracking-wider text-faint uppercase">
		<Icon size={14} class="text-accent" />{title}
		<span class="rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] text-muted">{count}</span>
	</h3>
{/snippet}

{#snippet flagList(list: string[])}
	{#each list as flag (flag)}
		<span class="rounded-md bg-accent/12 px-1.5 py-0.5 text-[11px] text-accent">{flag}</span>
	{/each}
{/snippet}

<div class="flex flex-col gap-6">
	<section>
		{@render section(t('general'), Info, general.length)}
		<dl class="grid grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] gap-3">
			{#each general as [label, value] (label)}
				<div class="rounded-xl border border-line bg-bg px-3 py-2">
					<dt class="text-xs text-faint">{label}</dt>
					<dd class="mt-0.5 font-medium tabular-nums">{value}</dd>
				</div>
			{/each}
		</dl>
	</section>

	{#if video.length > 0}
		<section>
			{@render section(t('video'), Film, video.length)}
			<ul class="flex flex-col gap-2">
				{#each video as s (s.index)}
					<li class="rounded-xl border border-line bg-bg px-3 py-2">
						<p class="font-medium">{codec(s)}</p>
						<p class="text-sm text-muted">{videoDetails(s)}</p>
					</li>
				{/each}
			</ul>
		</section>
	{/if}

	<section>
		{@render section(t('audio'), AudioLines, audio.length)}
		{#if audio.length === 0}
			<p class="text-sm text-faint">{t('noTracks')}</p>
		{:else}
			<table class="w-full text-sm">
				<thead class="text-left text-xs text-faint">
					<tr>
						<th class="w-10 py-1 font-medium">#</th>
						<th class="py-1 font-medium">{t('language')}</th>
						<th class="py-1 font-medium">{t('codec')}</th>
						<th class="py-1 font-medium">{t('details')}</th>
					</tr>
				</thead>
				<tbody>
					{#each audio as s, i (s.index)}
						<tr class="border-t border-line/60 align-top">
							<td class="py-2 text-faint tabular-nums">{i + 1}</td>
							<td class="py-2">
								<p class="font-medium">{language(s.language)}</p>
								{#if s.title}<p class="text-xs text-faint">{s.title}</p>{/if}
							</td>
							<td class="py-2">{codec(s)}</td>
							<td class="py-2">
								<div class="flex flex-wrap items-center gap-1.5">
									<span class="text-muted">{audioDetails(s)}</span>{@render flagList(flags(s))}
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</section>

	<section>
		{@render section(t('subtitles'), Captions, subtitles.length)}
		{#if subtitles.length === 0}
			<p class="text-sm text-faint">{t('noTracks')}</p>
		{:else}
			<table class="w-full text-sm">
				<thead class="text-left text-xs text-faint">
					<tr>
						<th class="w-10 py-1 font-medium">#</th>
						<th class="py-1 font-medium">{t('language')}</th>
						<th class="py-1 font-medium">{t('codec')}</th>
						<th class="py-1 font-medium"></th>
					</tr>
				</thead>
				<tbody>
					{#each subtitles as s, i (s.index)}
						<tr class="border-t border-line/60 align-top">
							<td class="py-2 text-faint tabular-nums">{i + 1}</td>
							<td class="py-2">
								<p class="font-medium">{language(s.language)}</p>
								{#if s.title}<p class="text-xs text-faint">{s.title}</p>{/if}
							</td>
							<td class="py-2">{codec(s)}</td>
							<td class="py-2"><div class="flex flex-wrap gap-1.5">{@render flagList(flags(s))}</div></td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</section>

	{#if info.external.length > 0}
		<section>
			{@render section(t('external'), FileText, info.external.length)}
			<ul class="flex flex-col gap-1.5 text-sm">
				{#each info.external as track (track.path)}
					<li class="flex flex-wrap items-center gap-2 rounded-xl border border-line bg-bg px-3 py-2">
						{#if track.kind === 'audio'}<AudioLines size={14} class="text-muted" />{:else}<Captions size={14} class="text-muted" />{/if}
						<span class="font-medium">{language(track.language)}</span>
						<span class="text-muted">{track.codec.toUpperCase()}</span>
						{@render flagList(flags(track))}
						<span class="ml-auto min-w-0 truncate text-xs text-faint">{baseName(track.path)}</span>
					</li>
				{/each}
			</ul>
		</section>
	{/if}
</div>
