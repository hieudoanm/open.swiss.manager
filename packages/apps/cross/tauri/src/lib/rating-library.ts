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
  ratingNameKey,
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

/** Notify other open views/windows after a workflow outside this module
 * commits rating-library metadata through the storage layer. */
export const notifyRatingLibraryChanged = (): void =>
  publishRatingLibraryChange();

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

/** Make one retained immutable version authoritative within its managed
 * source family. This is a non-destructive rollback/selection operation: all
 * versions remain installed, and precedence outside that source family is
 * preserved as much as the global priority ordering allows. */
export const activateRatingListVersion = async (
  listId: string
): Promise<void> => {
  const lists = await getRatingLists();
  const target = lists.find((list) => list.id === listId);
  if (!target) throw new Error('Rating-list version does not exist');
  const sourceKey = target.sourceKey ?? target.provenance?.sourceKey;
  if (!sourceKey) {
    const ids = [
      listId,
      ...lists.filter((list) => list.id !== listId).map((list) => list.id),
    ];
    await setRatingListOrder(ids);
    return;
  }
  const sameSource = lists.filter(
    (list) => (list.sourceKey ?? list.provenance?.sourceKey) === sourceKey
  );
  if (sameSource[0]?.id === listId) return;
  const ids = lists.map((list) => list.id);
  ids.splice(ids.indexOf(listId), 1);
  const insertAt = ids.indexOf(sameSource[0].id);
  ids.splice(insertAt, 0, listId);
  await setRatingListOrder(ids);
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

export type RatingParticipantMatchKind =
  'fideId' | 'nationalId' | 'chessResultsUid' | 'exactIdentity';

export type RatingParticipantRefreshStatus =
  'updated' | 'unchanged' | 'ambiguous' | 'unmatched';

export interface RatingParticipantFieldChange {
  field: string;
  before?: string;
  after?: string;
}

export interface RatingParticipantRefreshRow<
  T extends RatingRefreshParticipant,
> {
  participant: T;
  status: RatingParticipantRefreshStatus;
  matchKind?: RatingParticipantMatchKind;
  matchedEntryName?: string;
  candidateCount: number;
  changes: RatingParticipantFieldChange[];
  /** Identifier differences deliberately preserved unless the arbiter
   * explicitly applies the preview with identifier overwrite enabled. */
  conflicts: RatingParticipantFieldChange[];
  updatedParticipant?: T;
}

const displayValue = (value: unknown): string | undefined =>
  value == null || value === '' ? undefined : String(value);

const uniqueByPlayerIdentity = (
  entries: RatingLibraryEntry[]
): RatingLibraryEntry[] => {
  const seen = new Set<string>();
  return entries.filter((entry) => {
    const key = ratingEntryId({
      name: entry.name,
      fide_id: entry.fideId,
      national_id: entry.nationalId,
      chess_results_uid: entry.chessResultsUid,
      federation: entry.federation,
    });
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
};

const stagedParticipantMatch = <T extends RatingRefreshParticipant>(
  participant: T,
  entries: RatingLibraryEntry[]
): {
  kind?: RatingParticipantMatchKind;
  matches: RatingLibraryEntry[];
} => {
  const unique = uniqueByPlayerIdentity(entries);
  if (participant.fideId != null) {
    const matches = unique.filter(
      (entry) => entry.fideId === participant.fideId
    );
    if (matches.length) return { kind: 'fideId', matches };
  }
  const nationalId = participant.nationalId?.trim();
  if (nationalId) {
    const wanted = normalized(nationalId);
    const matches = unique.filter(
      (entry) => entry.nationalId && normalized(entry.nationalId) === wanted
    );
    if (matches.length) return { kind: 'nationalId', matches };
  }
  if (participant.chessResultsUid != null) {
    const matches = unique.filter(
      (entry) => entry.chessResultsUid === participant.chessResultsUid
    );
    if (matches.length) return { kind: 'chessResultsUid', matches };
  }
  const name = ratingNameKey(participant.name);
  const matches = name
    ? unique.filter((entry) => ratingNameKey(entry.name) === name)
    : [];
  return matches.length ? { kind: 'exactIdentity', matches } : { matches: [] };
};

/** Produce one reviewable participant-refresh row. Sparse rating-list fields
 * never erase local data. Existing non-empty federation/chess-results
 * identifiers are conflicts rather than silently overwritten. */
export const planParticipantRatingRefreshRow = <
  T extends RatingRefreshParticipant,
>(
  participant: T,
  entries: RatingLibraryEntry[],
  overwriteIdentifiers = false
): RatingParticipantRefreshRow<T> => {
  const { kind, matches } = stagedParticipantMatch(participant, entries);
  if (!kind || !matches.length) {
    return {
      participant,
      status: 'unmatched',
      candidateCount: 0,
      changes: [],
      conflicts: [],
    };
  }
  if (matches.length !== 1) {
    return {
      participant,
      status: 'ambiguous',
      matchKind: kind,
      candidateCount: matches.length,
      changes: [],
      conflicts: [],
    };
  }
  const entry = matches[0];
  const patch = ratingEntryRefreshPatch(entry);
  const changes: RatingParticipantFieldChange[] = [];
  const conflicts: RatingParticipantFieldChange[] = [];
  const updated: Record<string, unknown> = {
    ...(participant as unknown as Record<string, unknown>),
  };
  const identifierFields = new Set(['fideId', 'nationalId', 'chessResultsUid']);
  for (const [field, incoming] of Object.entries(patch)) {
    if (incoming === undefined) continue;
    const current = (participant as unknown as Record<string, unknown>)[field];
    if (current === incoming) continue;
    const item = {
      field,
      before: displayValue(current),
      after: displayValue(incoming),
    };
    if (
      identifierFields.has(field) &&
      current != null &&
      current !== '' &&
      !overwriteIdentifiers
    ) {
      conflicts.push(item);
    } else {
      changes.push(item);
      updated[field] = incoming;
    }
  }
  return {
    participant,
    status: changes.length ? 'updated' : 'unchanged',
    matchKind: kind,
    matchedEntryName: entry.name,
    candidateCount: 1,
    changes,
    conflicts,
    updatedParticipant: {
      ...(updated as object),
      seed: participant.seed,
    } as T,
  };
};

/** Plan a complete tournament refresh using indexed exact-identity lookups.
 * No participant is mutated; the UI can present every change/conflict before
 * the arbiter chooses to apply the reviewed rows. */
export const planParticipantsRatingRefresh = async <
  T extends RatingRefreshParticipant,
>(
  participants: T[],
  options: { overwriteIdentifiers?: boolean; concurrency?: number } = {}
): Promise<RatingParticipantRefreshRow<T>[]> => {
  const concurrency = Math.max(1, options.concurrency ?? 8);
  const rows: RatingParticipantRefreshRow<T>[] = [];
  for (let index = 0; index < participants.length; index += concurrency) {
    rows.push(
      ...(await Promise.all(
        participants
          .slice(index, index + concurrency)
          .map(async (participant) => {
            const entries = await findRatingEntriesByIdentity({
              fideId: participant.fideId,
              chessResultsUid: participant.chessResultsUid,
              nationalId: participant.nationalId,
              name: participant.name,
            });
            return planParticipantRatingRefreshRow(
              participant,
              entries,
              options.overwriteIdentifiers ?? false
            );
          })
      ))
    );
  }
  return rows;
};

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
  options: RatingParticipantRefreshOptions<T> & {
    overwriteIdentifiers?: boolean;
  } = {}
): Promise<number> => {
  const rows = await planParticipantsRatingRefresh(participants, {
    overwriteIdentifiers: options.overwriteIdentifiers ?? false,
  });
  const changed = rows
    .filter((row) => row.status === 'updated' && row.updatedParticipant)
    .map((row) => row.updatedParticipant!);
  const writeBatchSize = Math.max(1, options.batchSize ?? 100);
  for (let index = 0; index < changed.length; index += writeBatchSize) {
    const batch = changed.slice(index, index + writeBatchSize);
    if (options.updateParticipants) {
      await options.updateParticipants(batch);
    } else {
      await Promise.all(
        batch.map((participant) => updateParticipant(participant))
      );
    }
  }
  return changed.length;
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

/** Fields safe for an in-event metadata refresh. Tournament/pairing
 * administration such as board assignments, rank corrections, additional
 * points, pairing order, and status is deliberately excluded even when a TRF
 * file was imported into the library: those values belong to the event that
 * originally produced the file, not necessarily to this tournament. */
export const ratingEntryRefreshPatch = (
  entry: RatingLibraryEntry
): Partial<import('@/types').Participant> => {
  const patch = ratingEntryParticipantPatch(entry);
  delete patch.boardNumber;
  delete patch.teamNumber;
  delete patch.rankCorrection;
  delete patch.additionalPoints;
  delete patch.pairingOrder;
  delete patch.playerStatus;
  return patch;
};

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
