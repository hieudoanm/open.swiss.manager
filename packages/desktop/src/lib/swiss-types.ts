export type SwissFormat =
  | 'swiss'
  | 'round_robin'
  | 'team_swiss'
  | 'team_round_robin'
  | 'single_elimination'
  | 'double_elimination'
  | 'group_stage'
  | 'double_round_robin';

export interface SwissPlayer {
  id: number;
  name: string;
  title: string | null;
  rating: number | null;
  fide_id: number | null;
  seed?: number | null;
  group?: string | null;
  active?: boolean;
  withdrawn_round?: number | null;
  federation?: string | null;
  sex?: string | null;
  birth_date?: string | null;
  club?: string | null;
  national_id?: string | null;
  chess_results_uid?: number | null;
}

export type SwissGameResultKind =
  'played' | 'white_forfeit_win' | 'black_forfeit_win' | 'double_forfeit';

export interface SwissGame {
  round: number;
  opponent_id: number;
  opponent_name: string;
  color: 'White' | 'Black';
  points: number;
  kind?: SwissGameResultKind;
}

export interface SwissTournamentPlayer {
  player: SwissPlayer;
  points: number;
  games: SwissGame[];
}

export type SwissSlot =
  | { kind: 'player'; index: number }
  | { kind: 'winner'; round: number; index: number }
  | { kind: 'loser'; round: number; index: number }
  | { kind: 'group_top'; group: number; rank: number };

export interface SwissPlannedPair {
  white: SwissSlot;
  black: SwissSlot | null;
  bye: boolean;
  third_place?: boolean;
  group?: string | null;
}

export interface SwissPlannedRound {
  round: number;
  bracket?: 'winners' | 'losers' | 'final' | null;
  pairs: SwissPlannedPair[];
}

export interface SwissGroupPlan {
  name: string;
  members: number[];
}

export interface SwissSchedule {
  rounds: SwissPlannedRound[];
  groups: SwissGroupPlan[];
}

export type SwissAcceleration = 'none' | 'baku';

export interface SwissScheduleOpts {
  rounds?: number;
  acceleration?: SwissAcceleration;
  groups?: number;
  third_place?: boolean;
  legs?: number;
  current_round?: number;
}

export interface SwissStanding {
  player: SwissPlayer;
  points: number;
  buchholz: number;
  sonneborn_berger: number;
  average: number;
  progress: number;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  rank: number;
}

export interface SwissTournamentMeta {
  name: string;
  city?: string | null;
  federation?: string | null;
  start_date?: string | null;
  end_date?: string | null;
  chief_arbiter?: string | null;
  deputy_arbiter?: string | null;
  time_control?: string | null;
  rounds?: number;
  format?: SwissFormat | null;
  acceleration?: SwissAcceleration;
}

export interface SwissDownloadedResult {
  round: number;
  white_seed: number;
  black_seed: number;
  score: number;
  kind:
    | 'played'
    | 'white_forfeit_win'
    | 'black_forfeit_win'
    | 'double_forfeit'
    | 'pending';
}

export interface SwissImportedPlayer {
  name: string;
  title?: string | null;
  rating?: number | null;
  fide_id?: number | null;
  seed?: number | null;
  group?: string | null;
  federation?: string | null;
  sex?: string | null;
  birth_date?: string | null;
  club?: string | null;
  national_id?: string | null;
  chess_results_uid?: number | null;
}
