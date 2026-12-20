export type SwissFormat =
  | 'swiss'
  | 'round_robin'
  | 'team_swiss'
  | 'team_round_robin'
  | 'single_elimination'
  | 'double_elimination'
  | 'group_stage'
  | 'double_round_robin';

export type SwissTiebreakKey =
  | 'points'
  | 'buchholz'
  | 'buchholz_cut1'
  | 'buchholz_cut2'
  | 'median_buchholz'
  | 'sonneborn_berger'
  | 'average_opponent_buchholz'
  | 'progress'
  | 'progressive_score'
  | 'direct_encounter'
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

export interface SwissTeamPlayer {
  id: string;
  name: string;
  title?: string | null;
  rating?: number | null;
  national_rating?: number | null;
  fide_id?: number | null;
  federation?: string | null;
  sex?: string | null;
  birth_date?: string | null;
  club?: string | null;
  national_id?: string | null;
  region?: string | null;
  chess_results_uid?: number | null;
  family_name?: string | null;
  given_name?: string | null;
  board_number?: number | null;
  active?: boolean;
}

export interface SwissPlayerAdmin {
  family_name?: string | null;
  given_name?: string | null;
  short_name?: string | null;
  national_rating?: number | null;
  k_factor?: number | null;
  player_type?: string | null;
  club_number?: string | null;
  club_name?: string | null;
  region?: string | null;
  board_number?: number | null;
  team_number?: number | null;
  rank_correction?: number | null;
  additional_points?: number | null;
  pairing_order?: number | null;
  status?: string | null;
  source?: string | null;
  roster?: SwissTeamPlayer[];
}

export interface SwissRatingCategory {
  name: string;
  min_rating?: number | null;
  max_rating?: number | null;
  types?: string[];
  lines?: number;
}

export type SwissPrizeKind = 'money' | 'non_money';
export type SwissPrizeTiePolicy =
  'share_equally' | 'share_adjacent_places' | 'tiebreak_order' | 'manual';
export type SwissPrizeRedistribution =
  'next_eligible' | 'share_among_tied' | 'unassigned';

export interface SwissPrizeEligibility {
  overall_places?: number[];
  min_overall_place?: number | null;
  max_overall_place?: number | null;
  category_place?: number | null;
  category?: string | null;
  min_rating?: number | null;
  max_rating?: number | null;
  include_unrated?: boolean;
  player_types?: string[];
  sexes?: string[];
  groups?: string[];
  federations?: string[];
  clubs?: string[];
}

export interface SwissPrizeManualAllocation {
  player: string;
  amount?: number | null;
}

export interface SwissMoneyPrize {
  name: string;
  amount: number;
  category?: string | null;
  place?: number | null;
  ties?: string | null;
  kind?: SwissPrizeKind;
  award?: string | null;
  currency?: string | null;
  priority?: number | null;
  series?: string | null;
  tie_policy?: SwissPrizeTiePolicy | null;
  eligibility?: SwissPrizeEligibility;
  one_per_player?: boolean | null;
  redistribution?: SwissPrizeRedistribution | null;
  manual_allocations?: SwissPrizeManualAllocation[];
  manual_winners?: string[];
}

export interface SwissPrizeRules {
  one_prize_per_player?: boolean;
  redistribution?: SwissPrizeRedistribution;
}

export interface SwissTournamentAdmin {
  tiebreaks?: SwissTiebreakKey[];
  tiebreak_rules?: SwissTiebreakRules;
  remarks?: string | null;
  sites?: string[];
  round_dates?: string[];
  age_groups?: string[];
  cutoff_date?: string | null;
  bye_points?: number;
  team_bye_points?: number;
  sorting?: string;
  check_board_order?: boolean;
  team_points?: string;
  board_count?: number | null;
  statusline?: string | null;
  min_games_board_list?: number;
  rating_categories?: SwissRatingCategory[];
  money_prizes?: SwissMoneyPrize[];
  prize_rules?: SwissPrizeRules;
}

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
  // Flattened PlayerAdmin fields used by swiss-core JSON.
  family_name?: string | null;
  given_name?: string | null;
  short_name?: string | null;
  national_rating?: number | null;
  k_factor?: number | null;
  player_type?: string | null;
  club_number?: string | null;
  club_name?: string | null;
  region?: string | null;
  board_number?: number | null;
  team_number?: number | null;
  rank_correction?: number | null;
  additional_points?: number | null;
  pairing_order?: number | null;
  status?: string | null;
  source?: string | null;
  roster?: SwissTeamPlayer[];
}

export type SwissGameResultKind =
  'played' | 'white_forfeit_win' | 'black_forfeit_win' | 'double_forfeit';

export interface SwissTeamBoardGame {
  board: number;
  white_player_id: string;
  black_player_id: string;
  white_player_name?: string;
  black_player_name?: string;
  white_points: number;
  black_points: number;
  kind?: SwissGameResultKind;
  moves?: string | null;
}

export interface SwissGame {
  round: number;
  opponent_id: number;
  opponent_name: string;
  color: 'White' | 'Black';
  points: number;
  kind?: SwissGameResultKind | 'pending';
  bye_type?: 'pairing_allocated' | 'requested' | null;
  moves?: string | null;
  board_games?: SwissTeamBoardGame[];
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
  /** Desktop-only conversion hint for team schedules; not sent to core. */
  team_points?: 'matchpoints' | 'gamepoints';
  /** Desktop-only board-count hint for the team game-points fallback scale. */
  board_count?: number | null;
  /** Desktop-only scoring scale for materialized standings history. */
  tiebreak_rules?: SwissTiebreakRules;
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
  ranking_disposition?: 'counted_last' | 'unranked_withdrawn' | null;
  tiebreak_values?: number[];
}

export type SwissUnplayedRoundPolicy =
  | 'fide2026'
  | 'actual_opponent_score'
  | 'exclude_unplayed'
  | 'exclude_byes'
  | 'exclude_forfeits';

export interface SwissTiebreakRules {
  unplayed: {
    buchholz: SwissUnplayedRoundPolicy;
    sonneborn_berger: SwissUnplayedRoundPolicy;
    average_opponent_buchholz: SwissUnplayedRoundPolicy;
  };
  direct_encounter_forfeits: 'fide' | 'include' | 'exclude';
  round_robin_withdrawals: 'status_markers' | 'count_normally';
  win_points?: number;
  draw_points?: number;
}

export interface SwissTiebreakContext {
  pairing_scheme: 'swiss' | 'round_robin';
  rules: SwissTiebreakRules;
  standings_round: number;
  scheduled_rounds: number;
  win_points: number;
  draw_points: number;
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
  // Flattened TournamentAdmin fields used by swiss-core JSON.
  tiebreaks?: SwissTiebreakKey[];
  tiebreak_rules?: SwissTiebreakRules;
  remarks?: string | null;
  sites?: string[];
  round_dates?: string[];
  age_groups?: string[];
  cutoff_date?: string | null;
  bye_points?: number;
  team_bye_points?: number;
  sorting?: string;
  check_board_order?: boolean;
  team_points?: string;
  board_count?: number | null;
  statusline?: string | null;
  min_games_board_list?: number;
  rating_categories?: SwissRatingCategory[];
  money_prizes?: SwissMoneyPrize[];
  prize_rules?: SwissPrizeRules;
}

export type SwissPrizeAllocationStatus = 'awarded' | 'unassigned' | 'withheld';
export type SwissPrizeAuditOutcome =
  | 'awarded'
  | 'redistributed'
  | 'ineligible'
  | 'already_awarded'
  | 'not_selected'
  | 'tied_not_awarded'
  | 'manual_missing'
  | 'manual_ineligible'
  | 'prize_unassigned'
  | 'withheld';

export interface SwissPrizeAllocation {
  prize_indices: number[];
  prize_name: string;
  series?: string;
  kind: SwissPrizeKind;
  player_id?: number;
  player_name?: string;
  final_rank?: number;
  amount: number;
  currency?: string;
  award?: string;
  status: SwissPrizeAllocationStatus;
  reason: string;
  manual: boolean;
}

export interface SwissPrizeAuditEntry {
  prize_index: number;
  prize_name: string;
  player_id?: number;
  player_name?: string;
  outcome: SwissPrizeAuditOutcome;
  reason: string;
}

export interface SwissPrizeAllocationReport {
  allocations: SwissPrizeAllocation[];
  audit: SwissPrizeAuditEntry[];
  warnings: string[];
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
  // Flattened PlayerAdmin fields used by swiss-core JSON.
  family_name?: string | null;
  given_name?: string | null;
  short_name?: string | null;
  national_rating?: number | null;
  k_factor?: number | null;
  player_type?: string | null;
  club_number?: string | null;
  club_name?: string | null;
  region?: string | null;
  board_number?: number | null;
  team_number?: number | null;
  rank_correction?: number | null;
  additional_points?: number | null;
  pairing_order?: number | null;
  status?: string | null;
  source?: string | null;
}

export type SwissPgnSeverity = 'error' | 'warning';

export interface SwissPgnDiagnostic {
  severity: SwissPgnSeverity;
  message: string;
  line: number;
  column: number;
  context?: string | null;
}

export type SwissPgnImportStatus =
  | 'ready'
  | 'rejected_invalid'
  | 'rejected_mismatch'
  | 'duplicate'
  | 'unmatched_players'
  | 'unmatched_pairing'
  | 'ambiguous_pairing'
  | 'no_movetext';

export interface SwissPgnImportPlanItem {
  game_index: number;
  white: string;
  black: string;
  round?: number | null;
  white_id?: number | null;
  black_id?: number | null;
  target_round?: number | null;
  movetext: string;
  result: string;
  status: SwissPgnImportStatus;
  reason?: string | null;
  overwrite_existing: boolean;
  error_count: number;
  warning_count: number;
  diagnostics: SwissPgnDiagnostic[];
}

export interface SwissPgnImportPlan {
  total_games: number;
  ready: number;
  rejected_invalid: number;
  rejected_mismatch: number;
  duplicates: number;
  unmatched_players: number;
  unmatched_pairings: number;
  ambiguous_pairings: number;
  no_movetext: number;
  items: SwissPgnImportPlanItem[];
}

export interface SwissValidatedMovetext {
  tags: Record<string, string>;
  movetext: string;
  result: string;
  diagnostics: SwissPgnDiagnostic[];
  valid: boolean;
}

export type SwissPrintPageSize = 'a4' | 'a5' | 'letter';
export type SwissPrintOrientation = 'portrait' | 'landscape';

export interface SwissPrintPageSettings {
  size?: SwissPrintPageSize | null;
  orientation?: SwissPrintOrientation | null;
  margin_top_mm?: number | null;
  margin_right_mm?: number | null;
  margin_bottom_mm?: number | null;
  margin_left_mm?: number | null;
  repeat_table_headers: boolean;
  avoid_row_breaks: boolean;
}

export interface SwissPrintTypography {
  font_family: string;
  font_size_pt?: number | null;
  table_font_scale: number;
}

export interface SwissPrintHeaderFooter {
  enabled: boolean;
  left: string;
  center: string;
  right: string;
  include_tournament: boolean;
  include_report: boolean;
  include_round: boolean;
  include_date: boolean;
  include_generated: boolean;
}

export interface SwissPrintMetadataTemplate {
  visible: boolean;
  order: string[];
  hidden: string[];
}

export interface SwissPrintColumnTemplate {
  order: string[];
  hidden: string[];
}

export interface SwissPrintPageBreaks {
  batch_reports: boolean;
  before_h2: boolean;
  before_h3: boolean;
}

export interface SwissPrintTemplate {
  schema_version: number;
  id: string;
  name: string;
  description: string;
  report_kinds: string[];
  page: SwissPrintPageSettings;
  typography: SwissPrintTypography;
  header: SwissPrintHeaderFooter;
  footer: SwissPrintHeaderFooter;
  metadata: SwissPrintMetadataTemplate;
  columns: SwissPrintColumnTemplate;
  page_breaks: SwissPrintPageBreaks;
}

export interface SwissPrintTemplateContext {
  tournament?: string;
  report?: string;
  round?: number | null;
  date?: string;
  site?: string;
  generated?: string;
  suppress_header_footer?: boolean;
}

export interface SwissPrintTemplateValidation {
  valid: boolean;
  errors: string[];
}
