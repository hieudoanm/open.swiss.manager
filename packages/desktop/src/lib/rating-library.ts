import { db, type RatingEntrySearchRequest } from '@/lib/db';
import type { RatingLibraryEntry, RatingList } from '@/types';
import type { SwissImportedPlayer } from '@/lib/swiss-types';
import { parseRatingListFileInBatches } from '@/lib/rating-import';
import {
  compareRatingEntries,
  compareRatingSearchEntries,
  effectiveRating,
  normalizedRatingText,
  ratingEntryMatches,
} from '@/lib/rating-index';

export const ratingEntryId = (
  player: Pick<
    SwissImportedPlayer,
    'name' | 'fide_id' | 'national_id' | 'chess_results_uid' | 'federation'
  >
): string => {
  if (player.fide_id != null) return `fide:${player.fide_id}`;
  if (player.chess_results_uid != null) return `cr:${player.chess_results_uid}`;
  if (player.national_id) return `nat:${player.national_id}`;
  const key = `${player.name}|${player.federation ?? ''}`
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
  return `name:${key}`;
};

/// Rating entries are scoped by immutable list-version id. Re-importing the
/// same file/list name creates a new version instead of destroying the older
/// source; explicit list precedence decides which version is authoritative.
export const ratingEntryScopedId = (
  player: Parameters<typeof ratingEntryId>[0],
  listName: string,
  listId = listName
): string => `${listId.trim() || 'rating-list'}::${ratingEntryId(player)}`;

export const ratingEntryFromImport = (
  player: SwissImportedPlayer,
  listName: string,
  importedAt = Date.now(),
  listId = listName
): RatingLibraryEntry => ({
  id: ratingEntryScopedId(player, listName, listId),
  listId,
  listName,
  source: player.source ?? undefined,
  importedAt,
  name: player.name,
  familyName: player.family_name ?? undefined,
  givenName: player.given_name ?? undefined,
  shortName: player.short_name ?? undefined,
  title: player.title ?? undefined,
  rating: player.rating ?? undefined,
  nationalRating: player.national_rating ?? undefined,
  fideId: player.fide_id ?? undefined,
  federation: player.federation ?? undefined,
  sex: player.sex ?? undefined,
  birthDate: player.birth_date ?? undefined,
  club: player.club ?? player.club_name ?? undefined,
  clubNumber: player.club_number ?? undefined,
  clubName: player.club_name ?? undefined,
  region: player.region ?? undefined,
  nationalId: player.national_id ?? undefined,
  chessResultsUid: player.chess_results_uid ?? undefined,
  kFactor: player.k_factor ?? undefined,
  playerType: player.player_type ?? undefined,
  boardNumber: player.board_number ?? undefined,
  teamNumber: player.team_number ?? undefined,
  rankCorrection: player.rank_correction ?? undefined,
  additionalPoints: player.additional_points ?? undefined,
  pairingOrder: player.pairing_order ?? undefined,
  playerStatus: player.status ?? undefined,
});

const IMPORT_BATCH_SIZE = 500;
const RATING_LIBRARY_CHANGE_CHANNEL = 'swiss-manager.rating-library-change';

let sharedRatingLibraryChannel: BroadcastChannel | null = null;

const ratingLibraryChannel = (): BroadcastChannel | null => {
  if (typeof window === 'undefined' || !('BroadcastChannel' in window)) {
    return null;
  }
  sharedRatingLibraryChannel ??= new BroadcastChannel(
    RATING_LIBRARY_CHANGE_CHANNEL
  );
  return sharedRatingLibraryChannel;
};

const publishRatingLibraryChange = (): void => {
  ratingLibraryChannel()?.postMessage({ type: 'rating-library-changed' });
};

/** Subscribe other windows/views to committed rating-library metadata changes. */
export const subscribeRatingLibraryChanges = (
  listener: () => void
): (() => void) => {
  const channel = ratingLibraryChannel();
  if (!channel) return () => undefined;
  const handler = (): void => listener();
  channel.addEventListener('message', handler);
  return () => channel.removeEventListener('message', handler);
};

const committedSessionCount = async (
  listId: string,
  fallback: number
): Promise<number> => {
  const lists = await db.getRatingLists().catch(() => []);
  return lists.find((list) => list.id === listId)?.entryCount ?? fallback;
};

/** Import an already materialized player array as one immutable list version.
 * Large-file imports should use importRatingListFile, which parses and stores
 * in bounded batches; this compatibility API still chunks database writes. */
export const importRatingEntries = async (
  players: SwissImportedPlayer[],
  listName: string
): Promise<number> => {
  if (!players.length) return 0;
  const importedAt = Date.now();
  const session = await db.beginRatingListImport({
    name: listName,
    source: players[0]?.source ?? undefined,
    importedAt,
  });
  let count = 0;
  try {
    for (let index = 0; index < players.length; index += IMPORT_BATCH_SIZE) {
      const batch = players.slice(index, index + IMPORT_BATCH_SIZE);
      await session.addEntries(
        batch.map((player) =>
          ratingEntryFromImport(player, listName, importedAt, session.listId)
        )
      );
      count += batch.length;
    }
    await session.commit();
    publishRatingLibraryChange();
    return committedSessionCount(session.listId, count);
  } catch (error) {
    await session.abort().catch(() => undefined);
    throw error;
  }
};

export interface RatingLibraryFileImportOptions {
  signal?: AbortSignal;
  onProgress?: (progress: {
    bytesRead: number;
    totalBytes: number;
    playersImported: number;
  }) => void;
}

/** Stream CSV/TRF/XML rating-list files in bounded batches. The list stays in
 * an invisible importing state until commit, so cancellation or parse/storage
 * failure never exposes a partial version. */
export const importRatingListFile = async (
  file: Blob & { name?: string },
  options: RatingLibraryFileImportOptions = {}
): Promise<number> => {
  const listName = file.name?.trim() || 'rating-list';
  const importedAt = Date.now();
  const session = await db.beginRatingListImport({
    name: listName,
    importedAt,
  });
  let count = 0;
  try {
    await parseRatingListFileInBatches(
      file,
      async (players, progress) => {
        await session.addEntries(
          players.map((player) =>
            ratingEntryFromImport(player, listName, importedAt, session.listId)
          )
        );
        count += players.length;
        options.onProgress?.({
          ...progress,
          playersImported: count,
        });
      },
      IMPORT_BATCH_SIZE,
      options.signal
    );
    if (!count) {
      await session.abort();
      return 0;
    }
    await session.commit();
    publishRatingLibraryChange();
    return committedSessionCount(session.listId, count);
  } catch (error) {
    await session.abort().catch(() => undefined);
    throw error;
  }
};

/// Compatibility export for callers that genuinely need a snapshot. Search,
/// count, refresh, and UI paths should use the indexed methods instead.
export const getRatingEntries = (): Promise<RatingLibraryEntry[]> =>
  db.exportRatingEntries();

export const getRatingLists = (): Promise<RatingList[]> => db.getRatingLists();

export const getRatingEntryCount = (): Promise<number> =>
  db.getRatingEntryCount();

export const setRatingListOrder = async (listIds: string[]): Promise<void> => {
  await db.setRatingListOrder(listIds);
  publishRatingLibraryChange();
};

export const clearRatingLibrary = async (): Promise<void> => {
  await db.clearRatingEntries();
  publishRatingLibraryChange();
};

const normalized = normalizedRatingText;

export interface RatingEntrySearchFilters {
  minRating?: number;
  maxRating?: number;
  federation?: string;
}

/** Indexed backend query. This is the production search path and does not
 * materialize the complete rating library in the renderer. */
export const queryRatingEntries = (
  query: string,
  limit = 25,
  filters: RatingEntrySearchFilters = {}
): Promise<RatingLibraryEntry[]> => {
  const request: RatingEntrySearchRequest = { query, limit, ...filters };
  return db.searchRatingEntries(request);
};

/** Pure snapshot filtering retained for tests, migration validation, and
 * small in-memory result sets. It is intentionally not used by the large
 * library UI path. */
export const searchRatingEntries = (
  entries: RatingLibraryEntry[],
  query: string,
  limit = 25,
  filters: RatingEntrySearchFilters = {}
): RatingLibraryEntry[] => {
  const q = normalized(query);
  const federation = normalized(filters.federation ?? '');
  const hasFilters =
    filters.minRating != null || filters.maxRating != null || !!federation;
  if (!q && !hasFilters) return [];
  return entries
    .filter((entry) => ratingEntryMatches(entry, query, filters))
    .sort((a, b) =>
      compareRatingSearchEntries(
        a,
        b,
        query,
        // Compatibility snapshots have no list metadata; negative timestamps
        // preserve the historical newest-first ordering in the generic
        // precedence comparator while exact-match evidence still ranks first.
        (entry) => -entry.importedAt
      )
    )
    .slice(0, limit);
};

/** Exact identity lookup ordered by configured list precedence. */
export const findRatingEntriesByIdentity = (identity: {
  fideId?: number;
  chessResultsUid?: number;
  nationalId?: string;
  name?: string;
}): Promise<RatingLibraryEntry[]> => db.findRatingEntriesByIdentity(identity);

export const bestRatingEntryForIdentity = async (identity: {
  fideId?: number;
  chessResultsUid?: number;
  nationalId?: string;
  name?: string;
}): Promise<RatingLibraryEntry | undefined> =>
  (await findRatingEntriesByIdentity(identity))[0];

export interface RatingRefreshParticipant {
  name: string;
  seed?: number;
  fideId?: number;
  chessResultsUid?: number;
  nationalId?: string;
}

/** Refresh participant metadata through indexed exact-identity lookups. Small
 * bounded worker batches avoid serial round-trip latency without
 * materializing the rating library or flooding storage. Sparse rating rows
 * only overwrite fields they actually define. */
export interface RatingParticipantRefreshOptions<T> {
  /** Optional batched persistence callback. Supplying it avoids hundreds or
   * thousands of separate document writes/renders in large tournaments. */
  updateParticipants?: (participants: T[]) => unknown | Promise<unknown>;
  batchSize?: number;
}

export const refreshParticipantsFromRatingLibrary = async <
  T extends RatingRefreshParticipant,
>(
  participants: T[],
  updateParticipant: (participant: T) => unknown | Promise<unknown>,
  options: RatingParticipantRefreshOptions<T> = {}
): Promise<number> => {
  let updated = 0;
  const concurrency = 8;
  const writeBatchSize = Math.max(1, options.batchSize ?? 100);
  let pendingWrites: T[] = [];

  const flushWrites = async (): Promise<void> => {
    if (!pendingWrites.length) return;
    const batch = pendingWrites;
    pendingWrites = [];
    if (options.updateParticipants) {
      await options.updateParticipants(batch);
    } else {
      await Promise.all(
        batch.map((participant) => updateParticipant(participant))
      );
    }
  };

  for (let index = 0; index < participants.length; index += concurrency) {
    const changedParticipants = await Promise.all(
      participants
        .slice(index, index + concurrency)
        .map(async (participant) => {
          const entry = await bestRatingEntryForIdentity({
            fideId: participant.fideId,
            chessResultsUid: participant.chessResultsUid,
            nationalId: participant.nationalId,
            name: participant.name,
          });
          if (!entry) return undefined;
          const patch = ratingEntryParticipantPatch(entry);
          const changed = Object.entries(patch).some(
            ([key, value]) =>
              (participant as unknown as Record<string, unknown>)[key] !== value
          );
          if (!changed) return undefined;
          return {
            ...participant,
            ...patch,
            seed: participant.seed,
          } as T;
        })
    );
    const changed: T[] = [];
    for (const participant of changedParticipants) {
      if (participant) changed.push(participant as T);
    }
    updated += changed.length;
    pendingWrites.push(...changed);
    if (pendingWrites.length >= writeBatchSize) await flushWrites();
  }
  await flushWrites();
  return updated;
};

export const ratingEntryToParticipant = (
  entry: RatingLibraryEntry,
  tournamentId: string,
  seed: number
): Omit<import('@/types').Participant, 'id'> => ({
  tournamentId,
  name: entry.name,
  seed,
  title: entry.title,
  rating: entry.rating,
  fideId: entry.fideId,
  federation: entry.federation,
  sex: entry.sex,
  birthDate: entry.birthDate,
  club: entry.club,
  nationalId: entry.nationalId,
  chessResultsUid: entry.chessResultsUid,
  familyName: entry.familyName,
  givenName: entry.givenName,
  shortName: entry.shortName,
  nationalRating: entry.nationalRating,
  kFactor: entry.kFactor,
  playerType: entry.playerType,
  clubNumber: entry.clubNumber,
  clubName: entry.clubName,
  region: entry.region,
  boardNumber: entry.boardNumber,
  teamNumber: entry.teamNumber,
  rankCorrection: entry.rankCorrection,
  additionalPoints: entry.additionalPoints,
  pairingOrder: entry.pairingOrder,
  playerStatus: entry.playerStatus,
  source: entry.source ?? entry.listName,
});

const definedProperties = <T extends object>(input: T): Partial<T> =>
  Object.fromEntries(
    Object.entries(input).filter(([, value]) => value !== undefined)
  ) as Partial<T>;

export const ratingEntryParticipantPatch = (
  entry: RatingLibraryEntry
): Partial<import('@/types').Participant> =>
  definedProperties({
    name: entry.name,
    title: entry.title,
    rating: entry.rating,
    fideId: entry.fideId,
    federation: entry.federation,
    sex: entry.sex,
    birthDate: entry.birthDate,
    club: entry.club,
    nationalId: entry.nationalId,
    chessResultsUid: entry.chessResultsUid,
    familyName: entry.familyName,
    givenName: entry.givenName,
    shortName: entry.shortName,
    nationalRating: entry.nationalRating,
    kFactor: entry.kFactor,
    playerType: entry.playerType,
    clubNumber: entry.clubNumber,
    clubName: entry.clubName,
    region: entry.region,
    boardNumber: entry.boardNumber,
    teamNumber: entry.teamNumber,
    rankCorrection: entry.rankCorrection,
    additionalPoints: entry.additionalPoints,
    pairingOrder: entry.pairingOrder,
    playerStatus: entry.playerStatus,
    source: entry.source ?? entry.listName,
  });

export const sortEntriesByConfiguredPrecedence = (
  entries: RatingLibraryEntry[],
  lists: RatingList[]
): RatingLibraryEntry[] => {
  const priorities = new Map(lists.map((list) => [list.id, list.priority]));
  return [...entries].sort((a, b) =>
    compareRatingEntries(
      a,
      b,
      (entry) =>
        (entry.listId ? priorities.get(entry.listId) : undefined) ??
        Number.MAX_SAFE_INTEGER
    )
  );
};
