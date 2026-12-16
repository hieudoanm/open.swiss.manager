import type {
  SwissDownloadedResult,
  SwissFormat,
  SwissImportedPlayer,
  SwissSchedule,
  SwissScheduleOpts,
  SwissSlot,
  SwissStanding,
  SwissTiebreakKey,
  SwissTournamentMeta,
  SwissTournamentPlayer,
} from './swiss-types';
import type { Match as AppMatch, Participant as AppParticipant } from '@/types';
import init, {
  admin_report_json,
  chess_results_results_json,
  chess_results_xml_json,
  ecf_report_json,
  import_players_json,
  pair_round_json,
  offline_diff_json,
  offline_merge_json,
  offline_package_json,
  offline_package_with_options_json,
  pgn_adjust_text,
  pgn_json,
  pgn_parse_json,
  print_layout_json,
  resolve_slot_json,
  round_robin_json,
  report_json,
  schedule_json,
  standings_config_json,
  standings_json,
  swiss_manager_xml_json,
  trf16_json,
} from '@swiss-manager/wasm';

export type {
  SwissFormat,
  SwissSchedule,
  SwissScheduleOpts,
  SwissSlot,
  SwissStanding,
  SwissTournamentPlayer,
};

let ready: Promise<void> | null = null;

const ensureWasm = (): Promise<void> => {
  ready ??= init().then(() => undefined);
  return ready;
};

interface WasmGame {
  round: number;
  opponent_id: number;
  opponent_name: string;
  color: 'White' | 'Black';
  points: number;
  kind?:
    | 'played'
    | 'white_forfeit_win'
    | 'black_forfeit_win'
    | 'double_forfeit'
    | 'pending';
  moves?: string;
}

interface WasmPlayer {
  player: {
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
    chess_results_uid?: number | null;
  };
  points: number;
  games: WasmGame[];
}

export type SwissTeamPointScoring = boolean | 'matchpoints' | 'gamepoints';

const isTeamFormat = (format: SwissFormat): boolean =>
  format === 'team_swiss' || format === 'team_round_robin';

/// Resolve the scoring serialization for team tournaments. `true` is kept
/// for backwards compatibility and means traditional 2/1/0 match points;
/// `gamepoints` preserves the entered board-score aggregate instead.
export const teamPointScoring = (
  format: SwissFormat,
  basis: 'matchpoints' | 'gamepoints' = 'matchpoints'
): SwissTeamPointScoring => (isTeamFormat(format) ? basis : false);

const normalizeTeamPointScoring = (
  scoring: SwissTeamPointScoring
): 'matchpoints' | 'gamepoints' | null => {
  if (scoring === true) return 'matchpoints';
  if (scoring === false) return null;
  return scoring;
};

/// Map the app's Participant/Match model onto swiss-core's TournamentPlayer.
/// participant1 is treated as White. Team events either use 2/1/0 match
/// points or preserve the board-score aggregate according to `teamPoints`.
/// `groupName` resolves a participant's groupId to the Group record name.
export const toWasmPlayers = (
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints: SwissTeamPointScoring = false
): WasmPlayer[] => {
  const teamBasis = normalizeTeamPointScoring(teamMatchPoints);
  const winPoints = teamBasis === 'matchpoints' ? 2 : 1;
  const drawPoints = teamBasis === 'matchpoints' ? 1 : 0.5;
  const preserveGamePoints = teamBasis === 'gamepoints';
  const index = new Map(participants.map((p, i) => [p.id, i + 1]));
  const name = new Map(participants.map((p, i) => [i + 1, p.name]));
  const games = new Map<number, WasmGame[]>();

  for (const m of matches) {
    if (m.status !== 'completed' && m.status !== 'walkover') continue;
    const w = index.get(m.participant1Id!);
    if (w === undefined) continue;
    // bye / walkover-by-null: phantom opponent -1. Explicit scores carry
    // configurable zero/half/full byes; legacy rows without a score keep the
    // traditional automatic win.
    if (m.participant2Id == null) {
      const explicitScore =
        typeof m.participant1Score === 'number' &&
        Number.isFinite(m.participant1Score)
          ? m.participant1Score
          : null;
      const automaticWin =
        m.winnerId === m.participant1Id || m.status === 'walkover';
      const byePoints = explicitScore ?? (automaticWin ? winPoints : null);
      if (byePoints != null) {
        games.set(w, [
          ...(games.get(w) ?? []),
          {
            round: m.round,
            opponent_id: -1,
            opponent_name: 'BYE',
            color: 'White',
            points: byePoints,
          },
        ]);
      }
      continue;
    }
    const b = index.get(m.participant2Id);
    const draw =
      m.status === 'completed' &&
      (m.winnerId === null || m.participant1Score === m.participant2Score);
    const doubleForfeit = m.status === 'walkover' && m.winnerId === null;
    const kind: NonNullable<WasmGame['kind']> =
      m.status === 'walkover'
        ? doubleForfeit
          ? 'double_forfeit'
          : m.winnerId === m.participant1Id
            ? 'white_forfeit_win'
            : 'black_forfeit_win'
        : 'played';
    const fallbackP1Points = doubleForfeit
      ? 0
      : draw
        ? drawPoints
        : m.winnerId === m.participant1Id
          ? winPoints
          : 0;
    if (b === undefined) continue;
    const fallbackP2Points = doubleForfeit
      ? 0
      : draw
        ? drawPoints
        : winPoints - fallbackP1Points;
    const hasP1Score =
      typeof m.participant1Score === 'number' &&
      Number.isFinite(m.participant1Score);
    const hasP2Score =
      typeof m.participant2Score === 'number' &&
      Number.isFinite(m.participant2Score);
    const useEnteredGamePoints = preserveGamePoints && kind === 'played';
    const p1Points =
      useEnteredGamePoints && hasP1Score
        ? (m.participant1Score as number)
        : fallbackP1Points;
    const p2Points =
      useEnteredGamePoints && hasP2Score
        ? (m.participant2Score as number)
        : fallbackP2Points;
    games.set(w, [
      ...(games.get(w) ?? []),
      {
        round: m.round,
        opponent_id: b,
        opponent_name: name.get(b) ?? '',
        color: 'White',
        points: p1Points,
        kind,
        moves: m.movesPgn?.trim() || undefined,
      },
    ]);
    games.set(b, [
      ...(games.get(b) ?? []),
      {
        round: m.round,
        opponent_id: w,
        opponent_name: name.get(w) ?? '',
        color: 'Black',
        points: p2Points,
        kind,
        moves: m.movesPgn?.trim() || undefined,
      },
    ]);
  }

  return participants.map((p, i) => {
    const id = i + 1;
    const gs = games.get(id) ?? [];
    return {
      player: {
        id,
        name: p.name,
        title: p.title ?? null,
        rating: p.rating != null ? Math.round(p.rating) : null,
        fide_id: p.fideId ?? null,
        seed: p.seed ?? null,
        group: p.groupId ? (groupName?.(p.groupId) ?? p.groupId) : null,
        active: p.active ?? true,
        withdrawn_round: p.withdrawnRound ?? null,
        federation: p.federation ?? null,
        sex: p.sex ?? null,
        birth_date: p.birthDate ?? null,
        club: p.club ?? null,
        national_id: p.nationalId ?? null,
        chess_results_uid: p.chessResultsUid ?? null,
        family_name: p.familyName ?? null,
        given_name: p.givenName ?? null,
        short_name: p.shortName ?? null,
        national_rating: p.nationalRating ?? null,
        k_factor: p.kFactor ?? null,
        player_type: p.playerType ?? null,
        club_number: p.clubNumber ?? null,
        club_name: p.clubName ?? null,
        board_number: p.boardNumber ?? null,
        team_number: p.teamNumber ?? null,
        rank_correction: p.rankCorrection ?? null,
        additional_points: p.additionalPoints ?? null,
        pairing_order: p.pairingOrder ?? null,
        status: p.playerStatus ?? null,
        source: p.source ?? null,
      },
      points: gs.reduce((s, g) => s + g.points, 0),
      games: gs,
    };
  });
};

const toWasmPlayersWithPending = (
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints: SwissTeamPointScoring = false
): WasmPlayer[] => {
  const players = toWasmPlayers(
    participants,
    matches,
    groupName,
    teamMatchPoints
  );
  const index = new Map(participants.map((p, i) => [p.id, i + 1]));
  const byId = new Map(players.map((p) => [p.player.id, p]));
  for (const m of matches) {
    if (m.status === 'completed' || m.status === 'walkover') continue;
    if (!m.participant1Id || !m.participant2Id) continue;
    const white = index.get(m.participant1Id);
    const black = index.get(m.participant2Id);
    if (white === undefined || black === undefined) continue;
    const whitePlayer = byId.get(white);
    const blackPlayer = byId.get(black);
    if (!whitePlayer || !blackPlayer) continue;
    whitePlayer.games.push({
      round: m.round,
      opponent_id: black,
      opponent_name: blackPlayer.player.name,
      color: 'White',
      points: 0,
      kind: 'pending',
    });
    blackPlayer.games.push({
      round: m.round,
      opponent_id: white,
      opponent_name: whitePlayer.player.name,
      color: 'Black',
      points: 0,
      kind: 'pending',
    });
  }
  return players;
};

/// Parse FIDE-style XML, TRF16, or header-based CSV player/rating lists.
export const swissImportPlayers = async (
  input: string
): Promise<SwissImportedPlayer[]> => {
  await ensureWasm();
  return JSON.parse(import_players_json(input)) as SwissImportedPlayer[];
};

/// JSON string of TournamentPlayer[] — shared input for every wasm call.
export const playersJson = (
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints: SwissTeamPointScoring = false
): string =>
  JSON.stringify(
    toWasmPlayers(participants, matches, groupName, teamMatchPoints)
  );

const parseOpts = (opts?: SwissScheduleOpts): string =>
  JSON.stringify({
    rounds: opts?.rounds ?? 0,
    acceleration: opts?.acceleration ?? 'none',
    groups: opts?.groups ?? 4,
    third_place: opts?.third_place ?? false,
    legs: opts?.legs ?? 2,
    current_round: opts?.current_round ?? 0,
  });

export interface SwissPairing {
  round: number;
  white_id: number | null;
  black_id: number | null;
  bye: boolean;
  bracket?: 'winners' | 'losers' | 'final' | null;
  group?: string | null;
}

export const normalizeTiebreakKey = (
  key: import('@/types').Tiebreaker
): SwissTiebreakKey => {
  switch (key) {
    case 'sonneborn-berger':
      return 'sonneborn_berger';
    case 'average':
      return 'average_opponent_buchholz';
    case 'head-to-head':
      return 'direct_encounter';
    default:
      return key as SwissTiebreakKey;
  }
};

export const normalizeTiebreakers = (
  keys?: import('@/types').Tiebreaker[]
): SwissTiebreakKey[] => {
  const normalized = (keys ?? []).map(normalizeTiebreakKey);
  return normalized.includes('points') ? normalized : ['points', ...normalized];
};

export const swissStandings = async (
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints: SwissTeamPointScoring = false
): Promise<SwissStanding[]> => {
  await ensureWasm();
  return JSON.parse(
    standings_json(
      playersJson(participants, matches, groupName, teamMatchPoints)
    )
  ) as SwissStanding[];
};

/// Standings ordered entirely inside swiss-core using the tournament's
/// configured tie-break sequence.
export const swissStandingsConfigured = async (
  participants: AppParticipant[],
  matches: AppMatch[],
  tiebreakers: import('@/types').Tiebreaker[] | undefined,
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints: SwissTeamPointScoring = false
): Promise<SwissStanding[]> => {
  await ensureWasm();
  return JSON.parse(
    standings_config_json(
      playersJson(participants, matches, groupName, teamMatchPoints),
      JSON.stringify(normalizeTiebreakers(tiebreakers))
    )
  ) as SwissStanding[];
};

export const swissPairRound = async (
  participants: AppParticipant[],
  matches: AppMatch[],
  round: number,
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints: SwissTeamPointScoring = false
): Promise<SwissPairing[]> => {
  await ensureWasm();
  return JSON.parse(
    pair_round_json(
      playersJson(participants, matches, groupName, teamMatchPoints),
      round
    )
  ) as SwissPairing[];
};

export const swissRoundRobin = async (
  participants: AppParticipant[],
  rounds: number
): Promise<SwissPairing[]> => {
  await ensureWasm();
  return JSON.parse(
    round_robin_json(JSON.stringify(toWasmPlayers(participants, [])), rounds)
  ) as SwissPairing[];
};

/// Planned schedule for any format (slots may be unresolved).
export const swissSchedule = async (
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  opts?: SwissScheduleOpts,
  groupName?: (groupId: string) => string | undefined
): Promise<SwissSchedule> => {
  await ensureWasm();
  const pj = playersJson(
    participants,
    matches,
    groupName,
    teamPointScoring(format, opts?.team_points)
  );
  return JSON.parse(
    schedule_json(format, pj, parseOpts(opts))
  ) as SwissSchedule;
};

/// Resolve a slot to a 0-based index into `participants` or null.
export const resolveSwissSlot = async (
  slot: SwissSlot,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  opts?: SwissScheduleOpts,
  groupName?: (groupId: string) => string | undefined
): Promise<number | null> => {
  await ensureWasm();
  const pj = playersJson(
    participants,
    matches,
    groupName,
    teamPointScoring(format, opts?.team_points)
  );
  const out = resolve_slot_json(
    JSON.stringify(slot),
    format,
    pj,
    parseOpts(opts)
  );
  return out === 'null' ? null : Number(out);
};

const formatDateForReport = (timestamp?: number): string | null => {
  if (!timestamp) return null;
  const d = new Date(timestamp);
  const yyyy = d.getUTCFullYear();
  const mm = String(d.getUTCMonth() + 1).padStart(2, '0');
  const dd = String(d.getUTCDate()).padStart(2, '0');
  return `${yyyy}/${mm}/${dd}`;
};

export const swissTournamentMeta = (
  tournament: import('@/types').Tournament,
  format: SwissFormat
): SwissTournamentMeta => ({
  name: tournament.name,
  city: tournament.city ?? tournament.venue ?? null,
  federation: tournament.federation ?? null,
  start_date: formatDateForReport(tournament.startDate),
  end_date: formatDateForReport(tournament.endDate),
  chief_arbiter: tournament.chiefArbiter ?? null,
  deputy_arbiter: tournament.deputyArbiter ?? null,
  time_control: tournament.timeControl ?? null,
  rounds: tournament.rounds ?? 0,
  format,
  acceleration: tournament.acceleration ?? 'none',
  tiebreaks: normalizeTiebreakers(tournament.tiebreakers),
  remarks: tournament.remarks ?? null,
  sites: tournament.sites ?? [],
  round_dates: tournament.roundDates ?? [],
  age_groups: tournament.ageGroups ?? [],
  cutoff_date: tournament.cutoffDate ?? null,
  bye_points: tournament.byePoints ?? 1,
  team_bye_points: tournament.teamByePoints ?? 2,
  sorting: tournament.sorting ?? 'international',
  check_board_order: tournament.checkBoardOrder ?? false,
  team_points: tournament.teamPoints ?? 'matchpoints',
  statusline: tournament.statusline ?? null,
  min_games_board_list: tournament.minGamesBoardList ?? 0,
  rating_categories: tournament.ratingCategories ?? [],
  money_prizes: tournament.moneyPrizes ?? [],
});

/// chess-results.com result-upload XML for one round. Players without a
/// chess-results Uid are skipped; import the server's alphabetic XML first.
export const swissChessResultsXml = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  tournamentNumber: string,
  securityId: string,
  round: number,
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return chess_results_xml_json(
    playersJson(
      participants,
      matches,
      groupName,
      teamPointScoring(format, tournament.teamPoints)
    ),
    tournamentNumber,
    securityId,
    round
  );
};

/// Documented Swiss-Manager Players/Results XML interchange export.
export const swissManagerXml = async (
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  kind: 'players' | 'results',
  groupName?: (groupId: string) => string | undefined,
  teamPoints: 'matchpoints' | 'gamepoints' = 'matchpoints'
): Promise<string> => {
  await ensureWasm();
  return swiss_manager_xml_json(
    playersJson(
      participants,
      matches,
      groupName,
      teamPointScoring(format, teamPoints)
    ),
    kind
  );
};

/// FIDE TRF16 fixed-width export generated by swiss-core.
export const swissTrf16 = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return trf16_json(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    playersJson(
      participants,
      matches,
      groupName,
      teamPointScoring(format, tournament.teamPoints)
    )
  );
};

export interface SwissEcfReportOptions {
  eventCode: string;
  resultsOfficer?: string;
  resultsOfficerAddress: string;
  treasurer: string;
  treasurerAddress: string;
  minutesForGame?: number;
  secondsPerMove?: number;
}

/// Parse a saved public chess-results.com round pairing/results HTML page.
export const swissChessResultsDownloaded = async (
  html: string,
  round: number
): Promise<SwissDownloadedResult[]> => {
  await ensureWasm();
  return JSON.parse(
    chess_results_results_json(html, round)
  ) as SwissDownloadedResult[];
};

/// English Chess Federation text rating report generated by swiss-core.
export const swissEcfReport = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  options: SwissEcfReportOptions,
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return ecf_report_json(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    playersJson(
      participants,
      matches,
      groupName,
      teamPointScoring(format, tournament.teamPoints)
    ),
    JSON.stringify(options)
  );
};

/// Result-only PGN export generated by swiss-core.
export const swissPgn = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return pgn_json(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    playersJson(
      participants,
      matches,
      groupName,
      teamPointScoring(format, tournament.teamPoints)
    )
  );
};

/// Round-specific professional print layout generated by swiss-core. Pending
/// matches are included only in this print-oriented player serialization.
export const swissPrintLayout = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  kind: 'pairing-sheet' | 'result-slips',
  round: number,
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return print_layout_json(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    JSON.stringify(
      toWasmPlayersWithPending(
        participants,
        matches,
        groupName,
        teamPointScoring(format, tournament.teamPoints)
      )
    ),
    kind,
    round
  );
};

/// Print/text/Excel-compatible report generated by swiss-core.
export const swissReport = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  kind: 'text' | 'html' | 'excel' | 'dwz',
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return report_json(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    playersJson(
      participants,
      matches,
      groupName,
      teamPointScoring(format, tournament.teamPoints)
    ),
    kind
  );
};

export type SwissAdminReportKind =
  | 'alphabetical'
  | 'starting-rank'
  | 'pairings'
  | 'results'
  | 'cross-table'
  | 'round-robin-cross-table'
  | 'match-cards'
  | 'category-prizes'
  | 'money-prizes'
  | 'pairing-checklist'
  | 'team-composition'
  | 'board-performance'
  | 'team-validation'
  | 'title-norms';

/// Local administration/print report generated by swiss-core.
export const swissAdminReport = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  kind: SwissAdminReportKind,
  round = 1,
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return admin_report_json(
    kind,
    JSON.stringify(swissTournamentMeta(tournament, format)),
    playersJson(
      participants,
      matches,
      groupName,
      teamPointScoring(format, tournament.teamPoints)
    ),
    round
  );
};

/// Parse PGN into normalized JSON games for inspection/import workflows.
export const swissParsePgn = async (input: string): Promise<unknown[]> => {
  await ensureWasm();
  return JSON.parse(pgn_parse_json(input)) as unknown[];
};

/// Adjust external PGN metadata against the current tournament.
export const swissAdjustPgn = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  input: string,
  ignoreRound = false,
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return pgn_adjust_text(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    playersJson(
      participants,
      matches,
      groupName,
      teamPointScoring(format, tournament.teamPoints)
    ),
    input,
    ignoreRound
  );
};

/// Export complete offline tournament state as implementation-neutral JSON.
export const swissOfflinePackage = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  const players = playersJson(
    participants,
    matches,
    groupName,
    teamPointScoring(format, tournament.teamPoints)
  );
  const meta = JSON.stringify(swissTournamentMeta(tournament, format));
  const options = JSON.stringify({
    groups: tournament.groups,
    third_place: tournament.thirdPlacePlayoff,
    legs: tournament.legs,
  });
  // Older generated WASM packages do not expose the schedule-options wrapper;
  // retain compatibility while writing complete packages whenever available.
  return typeof offline_package_with_options_json === 'function'
    ? offline_package_with_options_json(meta, players, options)
    : offline_package_json(meta, players);
};

interface OfflineMergeInput {
  local: SwissTournamentPlayer[];
  remote: SwissTournamentPlayer[];
}

/// Diff two serializations in the shape used by an offline-state package.
export const swissOfflineDiff = async (
  input: OfflineMergeInput
): Promise<string[]> => {
  await ensureWasm();
  return JSON.parse(offline_diff_json(JSON.stringify(input))) as string[];
};

/// Merge remote offline player state into local player state.
export const swissOfflineMerge = async (
  input: OfflineMergeInput
): Promise<SwissTournamentPlayer[]> => {
  await ensureWasm();
  return JSON.parse(
    offline_merge_json(JSON.stringify(input))
  ) as SwissTournamentPlayer[];
};
