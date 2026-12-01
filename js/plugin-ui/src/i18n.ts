// Translations of plugin pages by the user language from Kinovna (default English).

/** Translation function: `{name}` in the text is replaced by the parameter. */
export function translator<T extends Record<string, string>>(dictionaries: Record<string, T>, lang: string, fallback = 'en') {
	const dict = dictionaries[lang] ?? dictionaries[fallback];
	return (key: keyof T, params: Record<string, string | number> = {}) =>
		String(dict[key]).replace(/\{(\w+)\}/g, (_, name: string) => (name in params ? String(params[name]) : `{${name}}`));
}
