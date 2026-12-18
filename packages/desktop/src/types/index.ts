export type TournamentFormat =
  | 'single-elimination'
  | 'double-elimination'
  | 'round-robin'
  | 'team-round-robin'
  | 'swiss'
  | 'team-swiss'
  | 'group-stage'
  | 'double-round-robin';

export type TournamentStatus =
  'draft' | 'upcoming' | 'in-progress' | 'completed' | 'cancelled';
export type MatchStatus =
  'scheduled' | 'in-progress' | 'completed' | 'postponed' | 'walkover';

export type BestOf = 1 | 3 | 5;

export type MatchScoringRule = 'standard' | 'sets';

export type SwissAcceleration = 'none' | 'baku';

export type Tiebreaker =
  | 'points'
  | 'buchholz'
  | 'buchholz_cut1'
  | 'buchholz_cut2'
  | 'median_buchholz'
  | 'sonneborn_berger'
  | 'sonneborn-berger'
  | 'average_opponent_buchholz'
  | 'average'
  | 'progress'
  | 'progressive_score'
  | 'direct_encounter'
  | 'head-to-head'
  | 'wins'
  | 'games_won'
  | 'wins_with_black'
  | 'games_with_black'
  | 'rating'
  | 'national_rating'
  | 'average_opponent_rating'
  | 'performance_rating'
  | 'games_played'
  | 'additional_points'
  | 'rank_correction'
  | 'fore_buchholz'
  | 'koya'
  | 'perfect_performance'
  | 'average_opponent_performance'
  | 'average_perfect_opponent_performance'
  | 'match_points';

/** Independent player in a team participant's roster. Stable ids allow board
 * results, rating reports, and PGN to survive substitutions and name corrections. */
export interface TeamPlayer {
  id: string;
  name: string;
  title?: string;
  rating?: number;
  nationalRating?: number;
  fideId?: number;
  federation?: string;
  sex?: string;
  birthDate?: string;
  club?: string;
  nationalId?: string;
  /** Federation-specific state/province/region code. */
  region?: string;
  chessResultsUid?: number;
  familyName?: string;
  givenName?: string;
  boardNumber?: number;
  active?: boolean;
}

/** Color-accurate result kind for one independent team board game. */
export type TeamBoardResultKind =
  'played' | 'white_forfeit_win' | 'black_forfeit_win' | 'double_forfeit';

export interface MatchSet {
  p1Score: number;
  p2Score: number;
  /** Board number for team-match sheets. */
  board?: number;
  /** Stable board player id from participant/team 1's roster. */
  p1PlayerId?: string;
  /** Stable board player id from participant/team 2's roster. */
  p2PlayerId?: string;
  /** Legacy/display board player name from participant/team 1's roster. */
  p1Player?: string;
  /** Legacy/display board player name from participant/team 2's roster. */
  p2Player?: string;
  /** Color-accurate independent board-game result kind. */
  kind?: TeamBoardResultKind;
  /** Optional annotation-preserving SAN movetext for this board game. */
  movesPgn?: string;
}

export interface RatingCategory {
  name: string;
  min_rating?: number;
  max_rating?: number;
  types?: string[];
  lines?: number;
}

export type UnplayedRoundPolicy =
  | 'fide2026'
  | 'actual_opponent_score'
  | 'exclude_unplayed'
  | 'exclude_byes'
  | 'exclude_forfeits';

export type DirectEncounterForfeitPolicy = 'fide' | 'include' | 'exclude';

export type RoundRobinWithdrawalPolicy = 'status_markers' | 'count_normally';

/** Federation/tournament-specific tie-break regulations. */
export interface TiebreakRules {
  unplayed?: {
    buchholz?: UnplayedRoundPolicy;
    sonneborn_berger?: UnplayedRoundPolicy;
    average_opponent_buchholz?: UnplayedRoundPolicy;
  };
  direct_encounter_forfeits?: DirectEncounterForfeitPolicy;
  round_robin_withdrawals?: RoundRobinWithdrawalPolicy;
  win_points?: number;
  draw_points?: number;
}

export type PrizeKind = 'money' | 'non_money';
export type PrizeTiePolicy =
  | 'share_equally'
  | 'share_adjacent_places'
  | 'tiebreak_order'
  | 'manual'
  | 'share'
  | 'tiebreak';
export type PrizeRedistribution =
  'next_eligible' | 'share_among_tied' | 'unassigned';

export interface PrizeEligibility {
  overallPlaces?: number[];
  minOverallPlace?: number;
  maxOverallPlace?: number;
  categoryPlace?: number;
  /** Configured rating-category name. */
  category?: string;
  minRating?: number;
  maxRating?: number;
  includeUnrated?: boolean;
  playerTypes?: string[];
  sexes?: string[];
  groups?: string[];
  federations?: string[];
  clubs?: string[];
}

export interface PrizeManualAllocation {
  player: string;
  amount?: number;
}

export interface MoneyPrize {
  name: string;
  amount: number;
  /** Backwards-compatible rating-category name. */
  category?: string;
  /** Backwards-compatible target place within the filtered eligible group. */
  place?: number;
  /** Backwards-compatible legacy tie policy. Prefer tiePolicy. */
  ties?: 'share' | 'tiebreak' | 'manual' | string;
  kind?: PrizeKind;
  /** Printable non-money award such as a trophy or medal. */
  award?: string;
  currency?: string;
  /** Lower values are allocated first for one-prize-per-player conflicts. */
  priority?: number;
  /** Adjacent-place series name such as overall. */
  series?: string;
  tiePolicy?: PrizeTiePolicy;
  eligibility?: PrizeEligibility;
  onePerPlayer?: boolean;
  redistribution?: PrizeRedistribution;
  manualAllocations?: PrizeManualAllocation[];
  /** Simple equal-share manual names/seeds; prefer manualAllocations. */
  manualWinners?: string[];
}

export interface PrizeRules {
  onePrizePerPlayer?: boolean;
  redistribution?: PrizeRedistribution;
}

export interface Tournament {
  id: string;
  name: string;
  description: string;
  format: TournamentFormat;
  status: TournamentStatus;
  maxParticipants: number;
  createdAt: number;
  updatedAt: number;
  startDate?: number;
  endDate?: number;
  isSample?: boolean;
  year?: number;
  venue?: string;
  city?: string;
  federation?: string;
  chiefArbiter?: string;
  deputyArbiter?: string;
  timeControl?: string;
  /** Requested round count for Swiss events. */
  rounds?: number;
  /** FIDE-approved Swiss acceleration method. */
  acceleration?: SwissAcceleration;
  /** Group count for group-stage events. */
  groups?: number;
  /** Legs for round-robin-family events (2 = double round-robin). */
  legs?: number;
  /** Board count for team-match events. */
  boardCount?: number;
  bestOf?: BestOf;
  scoringRule?: MatchScoringRule;
  thirdPlacePlayoff?: boolean;
  tiebreakers?: Tiebreaker[];
  /** Federation/tournament-specific tie-break regulations. */
  tiebreakRules?: TiebreakRules;
  /** Private arbiter remarks; not printed unless explicitly included in custom reports. */
  remarks?: string;
  /** Playing sites used by round/venue assignment and printouts. */
  sites?: string[];
  /** Physical table capacity of the playing venue, used for assignment and
   * over-capacity conflict warnings. */
  tableCount?: number;
  /** Optional per-round date/time labels. */
  roundDates?: string[];
  /** Age-group definitions such as U12,U14,U20,S50. */
  ageGroups?: string[];
  cutoffDate?: string;
  byePoints?: number;
  teamByePoints?: number;
  /** Rating used for initial sorting: international (FIDE) or national. */
  sorting?: 'international' | 'national';
  checkBoardOrder?: boolean;
  /** Team Swiss scoring/pairing basis. */
  teamPoints?: 'matchpoints' | 'gamepoints';
  statusline?: string;
  minGamesBoardList?: number;
  ratingCategories?: RatingCategory[];
  moneyPrizes?: MoneyPrize[];
  prizeRules?: PrizeRules;
}

export interface Participant {
  id: string;
  tournamentId: string;
  name: string;
  familyName?: string;
  givenName?: string;
  seed?: number;
  rating?: number;
  title?: string;
  fideId?: number;
  groupId?: string;
  federation?: string;
  sex?: string;
  birthDate?: string;
  club?: string;
  /** Federation-specific national rating/member identifier (ECF/DSB/Swiss/LOK/etc.). */
  nationalId?: string;
  /** chess-results.com unique player id (Uid, not starting rank). */
  chessResultsUid?: number;
  shortName?: string;
  nationalRating?: number;
  kFactor?: number;
  /** Age/sex/category type such as U12, U20, S50 or a custom class. */
  playerType?: string;
  clubNumber?: string;
  clubName?: string;
  /** Federation-specific state/province/region code (for example a US state). */
  region?: string;
  boardNumber?: number;
  teamNumber?: number;
  /** Lower values manually sort ahead when rank correction is selected. */
  rankCorrection?: number;
  /** Qualification/playoff/manual points included by compatible tie-breaks. */
  additionalPoints?: number;
  /** Preferred ordering in printed pairing/result lists. */
  pairingOrder?: number;
  /** Round-robin status marker such as + or -. */
  playerStatus?: string;
  /** Rating-list/manual-input source marker such as FID, AUT, or manual. */
  source?: string;
  /** Legacy player names in board order for team participants. This is kept as
   * a display/interchange mirror; rosterPlayers is the independent identity model. */
  roster?: string[];
  /** Independent board-level players belonging to a team participant. */
  rosterPlayers?: TeamPlayer[];
  /** false after withdrawal/exclusion; retained for reports and tiebreaks. */
  active?: boolean;
  withdrawnRound?: number;
}

export interface RatingListProvenance {
  sourceKey?: string;
  format?: string;
  downloadUrl?: string;
  homepage?: string;
  updateCadence?: string;
  license?: string;
  attribution?: string;
  sourceDate?: string;
  remoteLastModified?: string;
  remoteEtag?: string;
  remoteSize?: number;
  sha256?: string;
}

export interface RatingList {
  id: string;
  name: string;
  source?: string;
  /** Stable managed-source key shared by immutable versions of one source. */
  sourceKey?: string;
  provenance?: RatingListProvenance;
  importedAt: number;
  /** Lower values win when multiple list versions contain the same player. */
  priority: number;
  entryCount: number;
  status: 'importing' | 'ready';
}

export interface RatingLibraryEntry {
  id: string;
  /** Immutable list-version id. Optional only for pre-migration legacy rows. */
  listId?: string;
  listName: string;
  source?: string;
  importedAt: number;
  name: string;
  familyName?: string;
  givenName?: string;
  shortName?: string;
  title?: string;
  rating?: number;
  nationalRating?: number;
  fideId?: number;
  federation?: string;
  sex?: string;
  birthDate?: string;
  club?: string;
  clubNumber?: string;
  clubName?: string;
  nationalId?: string;
  /** Federation-specific state/province/region code (for example a US state). */
  region?: string;
  chessResultsUid?: number;
  kFactor?: number;
  playerType?: string;
  boardNumber?: number;
  teamNumber?: number;
  rankCorrection?: number;
  additionalPoints?: number;
  pairingOrder?: number;
  playerStatus?: string;
}

export interface Match {
  id: string;
  tournamentId: string;
  round: number;
  bracket?: 'winners' | 'losers' | 'final';
  participant1Id: string | null;
  participant2Id: string | null;
  participant1Score: number | null;
  participant2Score: number | null;
  winnerId: string | null;
  status: MatchStatus;
  scheduledAt?: number;
  venue?: string;
  sets?: MatchSet[];
  /** Optional SAN movetext for a single chess game, without or with the final result token. */
  movesPgn?: string;
  isThirdPlaceMatch?: boolean;
  /** true when an arbiter manually overrode the generated pairing. */
  manual?: boolean;
  /** Administrative origin of a null-participant bye for tie-break classification. */
  byeType?: 'pairing_allocated' | 'requested';
  /// Position within the swiss-core PlannedRound (upsert key with `round`).
  slotIndex?: number;
  /** Physical venue table/board number assigned for this round's match. */
  table?: number;
  /// Unresolved swiss-core Slot JSON for pending participants.
  slotW?: string;
  slotB?: string;
}

export interface Group {
  id: string;
  tournamentId: string;
  name: string;
  participantIds: string[];
}

export interface Standing {
  participantId: string;
  tournamentId: string;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  points: number;
  position: number;
  buchholz?: number;
  sonnebornBerger?: number;
  averageScore?: number;
  progress?: number;
  rankingDisposition?: 'counted_last' | 'unranked_withdrawn' | null;
}

export interface StandingSnapshot {
  id: string;
  tournamentId: string;
  label: string;
  createdAt: number;
  standings: Standing[];
}

export interface TournamentTemplate {
  id: string;
  name: string;
  description: string;
  format: TournamentFormat;
  maxParticipants: number;
  createdAt: number;
  bestOf?: BestOf;
  scoringRule?: MatchScoringRule;
  thirdPlacePlayoff?: boolean;
  tiebreakers?: Tiebreaker[];
  tiebreakRules?: TiebreakRules;
  rounds?: number;
  acceleration?: SwissAcceleration;
  groups?: number;
  legs?: number;
  boardCount?: number;
  remarks?: string;
  sites?: string[];
  roundDates?: string[];
  ageGroups?: string[];
  cutoffDate?: string;
  byePoints?: number;
  teamByePoints?: number;
  sorting?: 'international' | 'national';
  checkBoardOrder?: boolean;
  teamPoints?: 'matchpoints' | 'gamepoints';
  statusline?: string;
  minGamesBoardList?: number;
  ratingCategories?: RatingCategory[];
  moneyPrizes?: MoneyPrize[];
  prizeRules?: PrizeRules;
}
