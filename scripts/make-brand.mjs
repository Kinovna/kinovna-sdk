// Generates the Kinovna brand assets in brand/ (SVG sources and PNG exports) from one
// definition of the logo. Text is converted to outlines (Inter Bold), so the SVGs do not
// depend on installed fonts.
//
// Usage (from the repo root, needs `pnpm install` in scripts/ once):
//   node scripts/make-brand.mjs            brand/*.svg, brand/png/*.png, brand/store/*.png, brand/colors.json
//   node scripts/make-brand.mjs --desktop  + regenerate the desktop icons in ../clients (kinovna-clients
//                                          checked out next to this repo)

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(import.meta.url);
const { Resvg } = require('@resvg/resvg-js');
const opentype = require('opentype.js');

const brand = join(root, 'brand');
const png = join(brand, 'png');
const store = join(brand, 'store');
const clients = join(root, '..', 'clients');
const cache = join(root, 'scripts', 'node_modules', '.cache', 'kinovna-brand');
mkdirSync(png, { recursive: true });
mkdirSync(store, { recursive: true });
mkdirSync(cache, { recursive: true });

/** Brand colours (the same tokens as clients/web/src/app.css). */
const COLORS = {
	accent: '#f5b83d',
	accentStrong: '#ffc95c',
	accentInk: '#1a1206',
	background: '#07070b',
	surface: '#101017',
	surface2: '#181822',
	line: '#2a2a38',
	text: '#ececf3',
	muted: '#9a9aad'
};

/** The letter K of the logo in a 512×512 box (the favicon's 32×32 geometry × 16). */
const K_PATH = 'M144 128v256M144 256l144-128M200 216 336 384';
const K_STROKE = 48;

const icon = (size = 512) => `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 512 512">
  <rect width="512" height="512" rx="128" fill="${COLORS.surface}"/>
  <path d="${K_PATH}" fill="none" stroke="${COLORS.accent}" stroke-width="${K_STROKE}" stroke-linecap="round" stroke-linejoin="round"/>
</svg>
`;

/** Just the K, centred and shrunk into the safe zone of adaptive/maskable icons (66 %). */
const foreground = (color) => `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <g transform="translate(256 256) scale(0.66) translate(-240 -256)">
    <path d="${K_PATH}" fill="none" stroke="${color}" stroke-width="${K_STROKE}" stroke-linecap="round" stroke-linejoin="round"/>
  </g>
</svg>
`;

async function interBold() {
	const file = join(cache, 'inter-latin-700.woff');
	if (!existsSync(file)) {
		const res = await fetch('https://cdn.jsdelivr.net/fontsource/fonts/inter@latest/latin-700-normal.woff');
		if (!res.ok) throw new Error(`Inter: HTTP ${res.status}`);
		writeFileSync(file, Buffer.from(await res.arrayBuffer()));
	}
	const data = readFileSync(file);
	return opentype.parse(data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength));
}

/** Text as an outline path; `tracking` in em (Tailwind tracking-tight = -0.025). */
function textPath(font, text, x, baseline, size, tracking = 0) {
	const scale = size / font.unitsPerEm;
	// glyph by glyph without OpenType substitutions (opentype.js cannot handle all Inter tables)
	const glyphs = [...text].map((char) => font.charToGlyph(char));
	let cursor = x;
	const parts = [];
	glyphs.forEach((glyph, i) => {
		parts.push(glyph.getPath(cursor, baseline, size).toPathData(2));
		const kerning = i + 1 < glyphs.length ? font.getKerningValue(glyph, glyphs[i + 1]) : 0;
		cursor += (glyph.advanceWidth + kerning) * scale + tracking * size;
	});
	return { d: parts.join(''), width: cursor - x - tracking * size };
}

/** Icon + "Kinovna" in one line; `ink` is the colour of the text. */
function wordmark(font, ink) {
	const iconSize = 96;
	const gap = 28;
	const fontSize = 72;
	const capHeight = (font.tables.os2?.sCapHeight ?? 0.727 * font.unitsPerEm) * (fontSize / font.unitsPerEm);
	const baseline = iconSize / 2 + capHeight / 2;
	const text = textPath(font, 'Kinovna', iconSize + gap, baseline, fontSize, -0.025);
	const width = Math.ceil(iconSize + gap + text.width + 4);
	return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${iconSize}" viewBox="0 0 ${width} ${iconSize}">
  <svg width="${iconSize}" height="${iconSize}" viewBox="0 0 512 512">
    <rect width="512" height="512" rx="128" fill="${COLORS.surface}"/>
    <path d="${K_PATH}" fill="none" stroke="${COLORS.accent}" stroke-width="${K_STROKE}" stroke-linecap="round" stroke-linejoin="round"/>
  </svg>
  <path d="${text.d}" fill="${ink}"/>
</svg>
`;
}

/** 1280×640 picture for the GitHub repository and link previews. */
function socialPreview(font) {
	const w = 1280;
	const h = 640;
	const iconSize = 160;
	const gap = 44;
	const fontSize = 120;
	const capHeight = (font.tables.os2?.sCapHeight ?? 0.727 * font.unitsPerEm) * (fontSize / font.unitsPerEm);
	const name = textPath(font, 'Kinovna', 0, 0, fontSize, -0.025);
	const left = (w - (iconSize + gap + name.width)) / 2;
	const top = 220;
	const title = textPath(font, 'Kinovna', left + iconSize + gap, top + iconSize / 2 + capHeight / 2, fontSize, -0.025);
	const taglineSize = 40;
	const tagline = textPath(font, 'Your private cinema', 0, 0, taglineSize);
	const taglinePath = textPath(font, 'Your private cinema', (w - tagline.width) / 2, top + iconSize + 110, taglineSize);
	return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">
  <defs>
    <radialGradient id="glow" cx="50%" cy="-10%" r="80%">
      <stop offset="0" stop-color="${COLORS.accent}" stop-opacity="0.16"/>
      <stop offset="0.7" stop-color="${COLORS.accent}" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="${w}" height="${h}" fill="${COLORS.background}"/>
  <rect width="${w}" height="${h}" fill="url(#glow)"/>
  <svg x="${left}" y="${top}" width="${iconSize}" height="${iconSize}" viewBox="0 0 512 512">
    <rect width="512" height="512" rx="128" fill="${COLORS.surface}"/>
    <path d="${K_PATH}" fill="none" stroke="${COLORS.accent}" stroke-width="${K_STROKE}" stroke-linecap="round" stroke-linejoin="round"/>
  </svg>
  <path d="${title.d}" fill="${COLORS.text}"/>
  <path d="${taglinePath.d}" fill="${COLORS.muted}"/>
</svg>
`;
}

const TAGLINE = 'Your private cinema';

/** Logo square at x/y; `rounded` false gives a full-bleed square (stores apply their own mask). */
const iconAt = (x, y, size, rounded = true) => `<svg x="${x}" y="${y}" width="${size}" height="${size}" viewBox="0 0 512 512">
    <rect width="512" height="512" rx="${rounded ? 128 : 0}" fill="${COLORS.surface}"/>
    <path d="${K_PATH}" fill="none" stroke="${COLORS.accent}" stroke-width="${K_STROKE}" stroke-linecap="round" stroke-linejoin="round"/>
  </svg>`;

/**
 * Centred icon + "Kinovna" (+ optional tagline) on the dark background with the golden glow:
 * Google Play feature graphic (1024×500) and Android TV banner (1280×720).
 */
function lockup(font, w, h, { iconSize, fontSize, tagline }) {
	const gap = iconSize * 0.28;
	const capHeight = (font.tables.os2?.sCapHeight ?? 0.727 * font.unitsPerEm) * (fontSize / font.unitsPerEm);
	const nameWidth = textPath(font, 'Kinovna', 0, 0, fontSize, -0.025).width;
	const left = (w - (iconSize + gap + nameWidth)) / 2;
	const taglineSize = tagline ? Math.round(fontSize * 0.34) : 0;
	const block = iconSize + (tagline ? taglineSize * 2.2 : 0);
	const top = (h - block) / 2;
	const name = textPath(font, 'Kinovna', left + iconSize + gap, top + iconSize / 2 + capHeight / 2, fontSize, -0.025);
	let line = '';
	if (tagline) {
		const width = textPath(font, TAGLINE, 0, 0, taglineSize).width;
		line = `<path d="${textPath(font, TAGLINE, (w - width) / 2, top + iconSize + taglineSize * 2, taglineSize).d}" fill="${COLORS.muted}"/>`;
	}
	return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">
  <defs>
    <radialGradient id="glow" cx="50%" cy="-10%" r="80%">
      <stop offset="0" stop-color="${COLORS.accent}" stop-opacity="0.16"/>
      <stop offset="0.7" stop-color="${COLORS.accent}" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="${w}" height="${h}" fill="${COLORS.background}"/>
  <rect width="${w}" height="${h}" fill="url(#glow)"/>
  ${iconAt(left, top, iconSize)}
  <path d="${name.d}" fill="${COLORS.text}"/>
  ${line}
</svg>
`;
}

function renderStore(svg, file) {
	writeFileSync(join(store, file), new Resvg(svg, { fitTo: { mode: 'original' } }).render().asPng());
	console.log(`✓ brand/store/${file}`);
}

function write(name, svg) {
	writeFileSync(join(brand, name), svg);
	console.log(`✓ brand/${name}`);
}

function render(svg, file, width) {
	const out = new Resvg(svg, { fitTo: width ? { mode: 'width', value: width } : { mode: 'original' } }).render().asPng();
	writeFileSync(join(png, file), out);
	console.log(`✓ brand/png/${file}`);
}

const font = await interBold();
const sources = {
	'icon.svg': icon(),
	'icon-foreground.svg': foreground(COLORS.accent),
	'icon-mono.svg': foreground('#000000'),
	'wordmark.svg': wordmark(font, COLORS.text),
	'wordmark-on-light.svg': wordmark(font, COLORS.surface),
	'social-preview.svg': socialPreview(font)
};
for (const [name, svg] of Object.entries(sources)) write(name, svg);

for (const size of [16, 32, 48, 64, 128, 256, 512, 1024]) render(sources['icon.svg'], `icon-${size}.png`, size);
render(sources['icon-foreground.svg'], 'icon-foreground-1024.png', 1024);
render(sources['icon-mono.svg'], 'icon-mono-1024.png', 1024);
render(sources['wordmark.svg'], 'wordmark.png', 1200);
render(sources['wordmark-on-light.svg'], 'wordmark-on-light.png', 1200);
render(sources['social-preview.svg'], 'social-preview.png');

// app stores (Google Play listing; Android TV banner also for the in-app banner source)
renderStore(`<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512">${iconAt(0, 0, 512, false)}</svg>`, 'play-icon-512.png');
renderStore(lockup(font, 1024, 500, { iconSize: 150, fontSize: 112, tagline: true }), 'play-feature-1024x500.png');
renderStore(lockup(font, 1280, 720, { iconSize: 220, fontSize: 164, tagline: false }), 'tv-banner-1280x720.png');

// Windows MSIX package (Microsoft Store): tile, taskbar and Store logos, copied to
// ../clients/desktop/msix/Assets. Sizes for 200 % scale; Windows scales them down.
const msix = join(store, 'msix');
mkdirSync(msix, { recursive: true });
const square = (size) => `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}">${iconAt(0, 0, size)}</svg>`;
/** Icon centred on the surface colour (tiles, which Windows shows as full rectangles). */
const tile = (w, h, iconSize) => `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}">
  <rect width="${w}" height="${h}" fill="${COLORS.surface}"/>
  ${iconAt((w - iconSize) / 2, (h - iconSize) / 2, iconSize)}
</svg>`;
const msixAssets = {
	'StoreLogo.png': square(100),
	'Square44x44Logo.png': square(88),
	'Square150x150Logo.png': tile(300, 300, 200),
	'Wide310x150Logo.png': tile(620, 300, 200),
	'Square310x310Logo.png': tile(620, 620, 400)
};
// taskbar and Start list icons in exact pixel sizes, without the tile plate
for (const size of [16, 24, 32, 48, 256]) msixAssets[`Square44x44Logo.targetsize-${size}_altform-unplated.png`] = square(size);
for (const [file, svg] of Object.entries(msixAssets)) {
	writeFileSync(join(msix, file), new Resvg(svg, { fitTo: { mode: 'original' } }).render().asPng());
}
console.log(`✓ brand/store/msix/ (${Object.keys(msixAssets).length} files)`);

writeFileSync(join(brand, 'colors.json'), JSON.stringify(COLORS, null, '\t') + '\n');
console.log('✓ brand/colors.json');

if (process.argv.includes('--desktop')) {
	// desktop icons (ico, icns, png) from the largest export
	execFileSync('pnpm', ['--filter', 'desktop', 'tauri', 'icon', join(png, 'icon-1024.png'), '-o', 'src-tauri/icons'], {
		cwd: clients,
		stdio: 'inherit',
		shell: true
	});
	console.log('✓ ../clients/desktop/src-tauri/icons');
}
