import type { Locale } from '#lib/i18n/locale.js';

export function byLabel<T>(items: readonly T[], label: (item: T) => string, locale: Locale): T[] {
  const collator = new Intl.Collator(locale, { sensitivity: 'base', numeric: true });
  return items
    .map((item) => ({ item, key: label(item) }))
    .sort((a, b) => collator.compare(a.key, b.key))
    .map(({ item }) => item);
}
