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
  'buchholz' | 'sonneborn-berger' | 'average' | 'progress' | 'head-to-head';

export interface MatchSet {
  p1Score: number;
  p2Score: number;
  /** Board number for team-match sheets. */
  board?: number;
  /** Board player from participant/team 1's roster. */
  p1Player?: string;
  /** Board player from participant/team 2's roster. */
  p2Player?: string;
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
  /** Player names in board order for team participants. */
  roster?: string[];
  /** false after withdrawal/exclusion; retained for reports and tiebreaks. */
  active?: boolean;
  withdrawnRound?: number;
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
  /// Position within the swiss-core PlannedRound (upsert key with `round`).
  slotIndex?: number;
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
  rounds?: number;
  acceleration?: SwissAcceleration;
  groups?: number;
  legs?: number;
  boardCount?: number;
}
