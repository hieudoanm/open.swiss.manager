import type { RatingLibraryEntry } from '@/types';

/** Locale-insensitive normalized search form used by both storage backends. */
export const normalizedRatingText = (input: string): string =>
  input
    .normalize('NFD')
    .replace(/\p{M}+/gu, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim()
    .replace(/\s+/g, ' ');

export const ratingNameKey = (input: string): string =>
  normalizedRatingText(input).split(/\s+/).filter(Boolean).sort().join(' ');

export const effectiveRating = (
  entry: Pick<RatingLibraryEntry, 'rating' | 'nationalRating'>
): number | undefined => entry.rating ?? entry.nationalRating;

const compact = (values: Array<string | number | undefined>): string =>
  values.filter((value) => value !== undefined && value !== '').join(' ');

/** Searchable metadata intentionally includes the fields historically
 * accepted by the rating-library search box, not only the display name. */
export const ratingSearchText = (entry: RatingLibraryEntry): string =>
  normalizedRatingText(
    compact([
      entry.name,
      entry.familyName,
      entry.givenName,
      entry.shortName,
      entry.nationalId,
      entry.federation,
      entry.club,
      entry.clubName,
    ])
  );

/** Unique overlapping trigrams. They provide a compact portable substring
 * index in SQLite and a multiEntry index in IndexedDB without depending on FTS
 * modules that are not guaranteed to be enabled in every embedded SQLite
 * build. One/two-character substring searches are deliberately rare scan
 * fallbacks: indexing all bigrams substantially degrades large-list import
 * performance because common bigrams have very dense inverted-index postings. */
export const ratingIndexGrams = (input: string): string[] => {
  const text = normalizedRatingText(input);
  if (text.length < 3) return [];
  const grams = new Set<string>();
  for (let index = 0; index <= text.length - 3; index += 1) {
    grams.add(text.slice(index, index + 3));
  }
  return [...grams];
};

/** Necessary indexed trigrams for a user substring query. One/two-character
 * queries intentionally fall back to a scan rather than incurring the
 * large import-time cost of dense bigram postings. */
export const ratingQueryGrams = (input: string): string[] => {
  const text = normalizedRatingText(input);
  if (text.length < 3) return [];
  return ratingIndexGrams(text);
};

/** Encode a trigram as one whitespace-separated FTS token. SQLite's simple
 * tokenizer treats punctuation as a separator, so spaces cannot be represented
 * by direct punctuation substitution. Fixed-width hexadecimal UTF-16 code
 * units are alphanumeric, collision-free, and guaranteed to tokenize as
 * exactly one FTS token per trigram. */
export const ratingTrigramToken = (trigram: string): string => {
  let encoded = 't';
  for (let index = 0; index < trigram.length; index += 1) {
    encoded += trigram.charCodeAt(index).toString(16).padStart(4, '0');
  }
  return encoded;
};

export interface IndexedRatingLibraryEntry extends RatingLibraryEntry {
  normalizedName: string;
  nameKey: string;
  searchText: string;
  nationalIdKey?: string;
  federationKey?: string;
  effectiveRating?: number;
  trigrams: string[];
}

/** Add derived index fields. The original entry remains embedded unchanged
 * in SQLite's JSON payload; IndexedDB stores the same object plus these index
 * fields because object-store indexes must be able to read them. */
export const prepareRatingEntry = (
  entry: RatingLibraryEntry
): IndexedRatingLibraryEntry => {
  const normalizedName = normalizedRatingText(entry.name);
  const searchText = ratingSearchText(entry);
  return {
    ...entry,
    normalizedName,
    nameKey: ratingNameKey(entry.name),
    searchText,
    nationalIdKey: entry.nationalId
      ? normalizedRatingText(entry.nationalId)
      : undefined,
    federationKey: entry.federation
      ? normalizedRatingText(entry.federation)
      : undefined,
    effectiveRating: effectiveRating(entry),
    trigrams: ratingIndexGrams(searchText),
  };
};

export const stripRatingEntryIndex = (
  entry: IndexedRatingLibraryEntry | RatingLibraryEntry
): RatingLibraryEntry => {
  const copy = {
    ...(entry as IndexedRatingLibraryEntry),
  } as Partial<IndexedRatingLibraryEntry>;
  delete copy.normalizedName;
  delete copy.nameKey;
  delete copy.searchText;
  delete copy.nationalIdKey;
  delete copy.federationKey;
  delete copy.effectiveRating;
  delete copy.trigrams;
  return copy as RatingLibraryEntry;
};

/** Stable player identity within one rating list. Scoped row ids have the form
 * `<list-version>::<player-key>`; deduplicating on the player key makes exact
 * identity lookup resolve one authoritative row per person across immutable
 * list versions while preserving the configured list precedence order. */
export const ratingEntryPlayerKey = (
  entry: Pick<RatingLibraryEntry, 'id'>
): string => {
  const separator = entry.id.indexOf('::');
  return separator >= 0 ? entry.id.slice(separator + 2) : entry.id;
};

export const dedupeRatingEntriesByPlayer = (
  entries: RatingLibraryEntry[]
): RatingLibraryEntry[] => {
  const seen = new Set<string>();
  return entries.filter((entry) => {
    const key = ratingEntryPlayerKey(entry);
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
};

export interface RatingIdentity {
  fideId?: number;
  chessResultsUid?: number;
  nationalId?: string;
  name?: string;
}

/** Lower ranks are stronger identity evidence. External federation IDs beat
 * exact-name fallback regardless of list precedence, preventing a same-name
 * row in a preferred list from overriding an exact ID match elsewhere. */
export const ratingIdentityMatchRank = (
  entry: RatingLibraryEntry,
  identity: RatingIdentity
): number => {
  if (identity.fideId != null && entry.fideId === identity.fideId) return 0;
  if (
    identity.chessResultsUid != null &&
    entry.chessResultsUid === identity.chessResultsUid
  ) {
    return 0;
  }
  if (
    identity.nationalId &&
    entry.nationalId &&
    normalizedRatingText(entry.nationalId) ===
      normalizedRatingText(identity.nationalId)
  ) {
    return 1;
  }
  if (
    identity.name &&
    ratingNameKey(entry.name) === ratingNameKey(identity.name)
  ) {
    return 2;
  }
  return 3;
};

export const compareRatingIdentityEntries = (
  a: RatingLibraryEntry,
  b: RatingLibraryEntry,
  identity: RatingIdentity,
  priorityOf: (entry: RatingLibraryEntry) => number
): number =>
  ratingIdentityMatchRank(a, identity) - ratingIdentityMatchRank(b, identity) ||
  compareRatingEntries(a, b, priorityOf);

export interface RatingEntrySearchFilters {
  minRating?: number;
  maxRating?: number;
  federation?: string;
}

export const ratingEntryMatches = (
  entry: RatingLibraryEntry,
  query: string,
  filters: RatingEntrySearchFilters = {}
): boolean => {
  const rating = effectiveRating(entry);
  if (
    filters.minRating != null &&
    (rating == null || rating < filters.minRating)
  ) {
    return false;
  }
  if (
    filters.maxRating != null &&
    (rating == null || rating > filters.maxRating)
  ) {
    return false;
  }
  const federation = normalizedRatingText(filters.federation ?? '');
  if (
    federation &&
    normalizedRatingText(entry.federation ?? '') !== federation
  ) {
    return false;
  }
  const q = normalizedRatingText(query);
  if (!q) return true;
  const numeric = /^\d+$/.test(query.trim())
    ? Number.parseInt(query.trim(), 10)
    : Number.NaN;
  if (
    Number.isFinite(numeric) &&
    (entry.fideId === numeric || entry.chessResultsUid === numeric)
  ) {
    return true;
  }
  if (entry.nationalId && normalizedRatingText(entry.nationalId) === q) {
    return true;
  }
  return ratingSearchText(entry).includes(q);
};

/** Lower ranks are stronger search evidence. Exact external IDs are shown
 * before incidental substring matches even when they occur in a lower-priority
 * list; rows with equal evidence still follow configured list precedence. */
export const ratingEntrySearchMatchRank = (
  entry: RatingLibraryEntry,
  query: string
): number => {
  const trimmed = query.trim();
  const numeric = /^\d+$/.test(trimmed)
    ? Number.parseInt(trimmed, 10)
    : Number.NaN;
  if (
    Number.isFinite(numeric) &&
    (entry.fideId === numeric || entry.chessResultsUid === numeric)
  ) {
    return 0;
  }
  const q = normalizedRatingText(query);
  if (entry.nationalId && normalizedRatingText(entry.nationalId) === q) {
    return 1;
  }
  if (ratingNameKey(entry.name) === ratingNameKey(query)) return 2;
  return 3;
};

export const compareRatingSearchEntries = (
  a: RatingLibraryEntry,
  b: RatingLibraryEntry,
  query: string,
  priorityOf: (entry: RatingLibraryEntry) => number
): number =>
  ratingEntrySearchMatchRank(a, query) - ratingEntrySearchMatchRank(b, query) ||
  compareRatingEntries(a, b, priorityOf);

export const compareRatingEntries = (
  a: RatingLibraryEntry,
  b: RatingLibraryEntry,
  priorityOf: (entry: RatingLibraryEntry) => number
): number =>
  priorityOf(a) - priorityOf(b) ||
  (effectiveRating(b) ?? -1) - (effectiveRating(a) ?? -1) ||
  a.name.localeCompare(b.name) ||
  a.id.localeCompare(b.id);

export const legacyRatingListId = (entry: RatingLibraryEntry): string =>
  entry.listId ??
  `legacy:${entry.listName || 'rating-list'}:${
    Number.isFinite(entry.importedAt) ? entry.importedAt : 0
  }`;

/** Attach an entry to its immutable list version and ensure the row id is
 * unique across versions. Pre-indexing rows often used `<list-name>::<player>`
 * as their id, so two versions of the same list collided for the same player.
 * Migration rewrites those ids to `<version-id>::<player>` while retaining the
 * stable player key used for cross-version identity deduplication. */
export const versionedRatingEntry = (
  entry: RatingLibraryEntry
): RatingLibraryEntry => {
  const listId = legacyRatingListId(entry);
  const prefix = `${listId}::`;
  return {
    ...entry,
    listId,
    id: entry.id.startsWith(prefix)
      ? entry.id
      : `${prefix}${ratingEntryPlayerKey(entry)}`,
  };
};

/** Build immutable list metadata for legacy/imported flat rows. Existing
 * priority metadata wins when available; otherwise newer imports are placed
 * first, preserving the pre-indexing newest-version precedence behavior. */
export const ratingSnapshotFromEntries = (
  entries: RatingLibraryEntry[],
  existingLists: Array<{
    id: string;
    name: string;
    source?: string;
    importedAt: number;
    priority: number;
    entryCount: number;
    status: 'importing' | 'ready';
  }> = []
): {
  lists: Array<{
    id: string;
    name: string;
    source?: string;
    importedAt: number;
    priority: number;
    entryCount: number;
    status: 'importing' | 'ready';
  }>;
  entries: RatingLibraryEntry[];
} => {
  const listsById = new Map(existingLists.map((list) => [list.id, list]));
  const groups = new Map<string, RatingLibraryEntry[]>();
  const normalizedEntries = entries.map((entry) => {
    const listId = legacyRatingListId(entry);
    const normalized = versionedRatingEntry(entry);
    const group = groups.get(listId) ?? [];
    group.push(normalized);
    groups.set(listId, group);
    return normalized;
  });

  const discovered = [...groups.entries()].map(([listId, rows]) => {
    const first = rows[0];
    const importedAt = Math.max(...rows.map((row) => row.importedAt));
    return {
      id: listId,
      name: first?.listName ?? 'rating-list',
      source: first?.source,
      importedAt,
      priority: Number.MAX_SAFE_INTEGER,
      entryCount: rows.length,
      status: 'ready' as const,
    };
  });
  const missing = discovered
    .filter((list) => !listsById.has(list.id))
    .sort(
      (a, b) => b.importedAt - a.importedAt || a.name.localeCompare(b.name)
    );
  const lists = [...existingLists]
    .filter((list) => groups.has(list.id))
    .sort((a, b) => a.priority - b.priority);
  for (const list of missing) {
    lists.push({ ...list, priority: lists.length });
  }
  lists.forEach((list, index) => {
    list.priority = index;
    list.entryCount = groups.get(list.id)?.length ?? list.entryCount;
    list.status = 'ready';
  });
  return { lists, entries: normalizedEntries };
};
