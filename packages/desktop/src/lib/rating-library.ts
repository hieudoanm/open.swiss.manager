import { db } from '@/lib/db';
import type { RatingLibraryEntry } from '@/types';
import type { SwissImportedPlayer } from '@/lib/swiss-types';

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
    .toLocaleLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
  return `name:${key}`;
};

/// Rating entries are scoped by list version so multiple simultaneous local
/// lists can coexist. Re-importing the same list name replaces that list's
/// row for the same person, while a newer/different list never destroys the
/// older source.
export const ratingEntryScopedId = (
  player: Parameters<typeof ratingEntryId>[0],
  listName: string
): string => `${listName.trim() || 'rating-list'}::${ratingEntryId(player)}`;

export const ratingEntryFromImport = (
  player: SwissImportedPlayer,
  listName: string,
  importedAt = Date.now()
): RatingLibraryEntry => ({
  id: ratingEntryScopedId(player, listName),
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

export const importRatingEntries = async (
  players: SwissImportedPlayer[],
  listName: string
): Promise<number> => {
  const entries = players.map((player) =>
    ratingEntryFromImport(player, listName)
  );
  await db.upsertRatingEntries(entries);
  return entries.length;
};

export const getRatingEntries = (): Promise<RatingLibraryEntry[]> =>
  db.getRatingEntries();

export const clearRatingLibrary = (): Promise<void> => db.clearRatingEntries();

const normalized = (input: string): string =>
  input
    .toLocaleLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();

export interface RatingEntrySearchFilters {
  minRating?: number;
  maxRating?: number;
  federation?: string;
}

const effectiveRating = (entry: RatingLibraryEntry): number | undefined =>
  entry.rating ?? entry.nationalRating;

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
  const exactId = /^\d+$/.test(query.trim())
    ? Number.parseInt(query.trim(), 10)
    : Number.NaN;
  return entries
    .filter((entry) => {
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
      if (federation && normalized(entry.federation ?? '') !== federation) {
        return false;
      }
      if (!q) return true;
      if (Number.isFinite(exactId)) {
        if (entry.fideId === exactId || entry.chessResultsUid === exactId) {
          return true;
        }
      }
      const haystack = [
        entry.name,
        entry.familyName,
        entry.givenName,
        entry.shortName,
        entry.nationalId,
        entry.federation,
        entry.club,
      ]
        .filter(Boolean)
        .join(' ');
      return normalized(haystack).includes(q);
    })
    .sort(
      (a, b) =>
        b.importedAt - a.importedAt ||
        (b.rating ?? b.nationalRating ?? 0) -
          (a.rating ?? a.nationalRating ?? 0) ||
        a.name.localeCompare(b.name)
    )
    .slice(0, limit);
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
    boardNumber: entry.boardNumber,
    teamNumber: entry.teamNumber,
    rankCorrection: entry.rankCorrection,
    additionalPoints: entry.additionalPoints,
    pairingOrder: entry.pairingOrder,
    playerStatus: entry.playerStatus,
    source: entry.source ?? entry.listName,
  });
