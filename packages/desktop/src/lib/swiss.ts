import type {
  SwissDownloadedResult,
  SwissFormat,
  SwissImportedPlayer,
  SwissMoneyPrize,
  SwissPrizeEligibility,
  SwissPrizeRedistribution,
  SwissPrizeTiePolicy,
  SwissSchedule,
  SwissScheduleOpts,
  SwissSlot,
  SwissPlannedPair,
  SwissStanding,
  SwissTiebreakContext,
  SwissTiebreakKey,
  SwissTiebreakRules,
  SwissPrizeAllocationReport,
  SwissPgnImportPlan,
  SwissValidatedMovetext,
  SwissTournamentMeta,
  SwissTournamentPlayer,
  SwissPrintTemplate,
  SwissPrintTemplateContext,
  SwissPrintTemplateValidation,
  SwissTeamBoardGame,
} from './swiss-types';
import type {
  Match as AppMatch,
  MoneyPrize,
  Participant as AppParticipant,
  PrizeRules,
} from '@/types';
import {
  defaultTiebreakersForFormat,
  tiebreakersForFormat,
} from '@/lib/match-rules';
import {
  boardGamesFromMatch,
  swissTeamPlayer,
  teamPlayerFromSwiss,
  teamRoster,
} from '@/lib/team-model';
import init, {
  admin_report_json,
  chess_results_results_json,
  chess_results_xml_json,
  ecf_report_json,
  external_pairing_input_json,
  external_pairing_parse_json,
  icu_report_json,
  import_players_json,
  knsb_report_json,
  pair_round_json,
  offline_diff_json,
  offline_merge_json,
  offline_package_json,
  offline_package_with_options_json,
  pgn_adjust_text,
  pgn_json,
  pgn_import_plan_json,
  pgn_parse_json,
  pgn_validate_movetext_for_result_json,
  pgn_validate_movetext_json,
  print_layout_json,
  print_template_apply_json,
  print_template_default_json,
  print_template_validate_json,
  prize_allocation_json,
  resolve_slot_json,
  round_robin_json,
  report_json,
  schedule_json,
  standings_config_json,
  standings_context_json,
  standings_json,
  swiss_manager_xml_json,
  team_board_level_players_json,
  team_board_match_validate_json,
  team_board_totals_json,
  team_rosters_validate_json,
  trf16_json,
  uscf_report_zip,
} from '@swiss-manager/wasm';

export type {
  SwissFormat,
  SwissPrizeAllocationReport,
  SwissPgnImportPlan,
  SwissValidatedMovetext,
  SwissSchedule,
  SwissScheduleOpts,
  SwissSlot,
  SwissPlannedPair,
  SwissStanding,
  SwissTournamentPlayer,
  SwissPrintTemplate,
  SwissPrintTemplateContext,
  SwissPrintTemplateValidation,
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
  bye_type?: 'pairing_allocated' | 'requested';
  moves?: string;
  board_games?: SwissTeamBoardGame[];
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
    region?: string | null;
    chess_results_uid?: number | null;
    roster?: ReturnType<typeof swissTeamPlayer>[];
  };
  points: number;
  games: WasmGame[];
}

export type SwissTeamPointScoring = boolean | 'matchpoints' | 'gamepoints';

export interface SwissScoringScale {
  winPoints?: number;
  drawPoints?: number;
}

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
  teamMatchPoints: SwissTeamPointScoring = false,
  scoringScale?: SwissScoringScale
): WasmPlayer[] => {
  const teamBasis = normalizeTeamPointScoring(teamMatchPoints);
  const defaultWinPoints = teamBasis === 'matchpoints' ? 2 : 1;
  const defaultDrawPoints = teamBasis === 'matchpoints' ? 1 : 0.5;
  const winPoints =
    typeof scoringScale?.winPoints === 'number' &&
    Number.isFinite(scoringScale.winPoints) &&
    scoringScale.winPoints > 0
      ? scoringScale.winPoints
      : defaultWinPoints;
  const drawPoints =
    typeof scoringScale?.drawPoints === 'number' &&
    Number.isFinite(scoringScale.drawPoints) &&
    scoringScale.drawPoints >= 0 &&
    scoringScale.drawPoints <= winPoints
      ? scoringScale.drawPoints
      : defaultDrawPoints;
  const preserveGamePoints = teamBasis === 'gamepoints';
  const index = new Map(participants.map((p, i) => [p.id, i + 1]));
  const name = new Map(participants.map((p, i) => [i + 1, p.name]));
  const participantById = new Map(participants.map((p) => [p.id, p]));
  const games = new Map<number, WasmGame[]>();
  const pushGame = (playerIndex: number, game: WasmGame): void => {
    const existing = games.get(playerIndex);
    if (existing) {
      existing.push(game);
    } else {
      games.set(playerIndex, [game]);
    }
  };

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
        pushGame(w, {
          round: m.round,
          opponent_id: -1,
          opponent_name: 'BYE',
          color: 'White',
          points: byePoints,
          // Generated null-participant slots are pairing-allocated byes;
          // explicit manual bye assignments carry `requested` on the match.
          bye_type: m.byeType ?? 'pairing_allocated',
        });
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
    const boardGames = boardGamesFromMatch(
      m,
      m.participant1Id ? participantById.get(m.participant1Id) : undefined,
      m.participant2Id ? participantById.get(m.participant2Id) : undefined
    );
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
        : m.winnerId === m.participant2Id
          ? winPoints
          : 0;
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
    pushGame(w, {
      round: m.round,
      opponent_id: b,
      opponent_name: name.get(b) ?? '',
      color: 'White',
      points: p1Points,
      kind,
      moves: m.movesPgn?.trim() || undefined,
      board_games: boardGames,
    });
    pushGame(b, {
      round: m.round,
      opponent_id: w,
      opponent_name: name.get(w) ?? '',
      color: 'Black',
      points: p2Points,
      kind,
      moves: m.movesPgn?.trim() || undefined,
      board_games: boardGames,
    });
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
        region: p.region ?? null,
        board_number: p.boardNumber ?? null,
        team_number: p.teamNumber ?? null,
        rank_correction: p.rankCorrection ?? null,
        additional_points: p.additionalPoints ?? null,
        pairing_order: p.pairingOrder ?? null,
        status: p.playerStatus ?? null,
        source: p.source ?? null,
        roster: teamRoster(p).map(swissTeamPlayer),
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
  teamMatchPoints: SwissTeamPointScoring = false,
  scoringScale?: SwissScoringScale
): WasmPlayer[] => {
  const players = toWasmPlayers(
    participants,
    matches,
    groupName,
    teamMatchPoints,
    scoringScale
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
      moves: m.movesPgn?.trim() || undefined,
    });
    blackPlayer.games.push({
      round: m.round,
      opponent_id: white,
      opponent_name: whitePlayer.player.name,
      color: 'Black',
      points: 0,
      kind: 'pending',
      moves: m.movesPgn?.trim() || undefined,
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
  teamMatchPoints: SwissTeamPointScoring = false,
  scoringScale?: SwissScoringScale
): string =>
  JSON.stringify(
    toWasmPlayers(
      participants,
      matches,
      groupName,
      teamMatchPoints,
      scoringScale
    )
  );

/// JSON string of TournamentPlayer[] including pending pairings. PGN import
/// needs pending fixtures because movetext is usually imported before results.
export const playersJsonWithPending = (
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints: SwissTeamPointScoring = false,
  scoringScale?: SwissScoringScale
): string =>
  JSON.stringify(
    toWasmPlayersWithPending(
      participants,
      matches,
      groupName,
      teamMatchPoints,
      scoringScale
    )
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

const defaultTiebreakRules = (): SwissTiebreakRules => ({
  unplayed: {
    buchholz: 'fide2026',
    sonneborn_berger: 'fide2026',
    average_opponent_buchholz: 'fide2026',
  },
  direct_encounter_forfeits: 'fide',
  round_robin_withdrawals: 'status_markers',
});

export const normalizeTiebreakRules = (
  rules?: import('@/types').TiebreakRules
): SwissTiebreakRules => {
  const winPoints =
    typeof rules?.win_points === 'number' &&
    Number.isFinite(rules.win_points) &&
    rules.win_points > 0
      ? rules.win_points
      : undefined;
  let drawPoints =
    typeof rules?.draw_points === 'number' &&
    Number.isFinite(rules.draw_points) &&
    rules.draw_points >= 0
      ? rules.draw_points
      : undefined;
  if (
    winPoints !== undefined &&
    drawPoints !== undefined &&
    drawPoints > winPoints
  ) {
    drawPoints = undefined;
  }
  return {
    unplayed: {
      buchholz: rules?.unplayed?.buchholz ?? 'fide2026',
      sonneborn_berger: rules?.unplayed?.sonneborn_berger ?? 'fide2026',
      average_opponent_buchholz:
        rules?.unplayed?.average_opponent_buchholz ?? 'fide2026',
    },
    direct_encounter_forfeits: rules?.direct_encounter_forfeits ?? 'fide',
    round_robin_withdrawals: rules?.round_robin_withdrawals ?? 'status_markers',
    ...(winPoints !== undefined ? { win_points: winPoints } : {}),
    ...(drawPoints !== undefined ? { draw_points: drawPoints } : {}),
  };
};

const scoringScaleForBasis = (
  basis: 'matchpoints' | 'gamepoints' | null,
  boardCount: number | null | undefined,
  input?: import('@/types').TiebreakRules | SwissTiebreakRules
): SwissScoringScale => {
  const rules = normalizeTiebreakRules(input);
  const gamePointScale = Math.max(1, boardCount ?? 1);
  const defaultWin =
    basis === 'matchpoints' ? 2 : basis === 'gamepoints' ? gamePointScale : 1;
  const defaultDraw =
    basis === 'matchpoints'
      ? 1
      : basis === 'gamepoints'
        ? gamePointScale / 2
        : 0.5;
  let winPoints = rules.win_points ?? defaultWin;
  let drawPoints = rules.draw_points ?? defaultDraw;
  if (drawPoints > winPoints) {
    if (rules.draw_points !== undefined) drawPoints = defaultDraw;
    if (drawPoints > winPoints) {
      winPoints = defaultWin;
      drawPoints = defaultDraw;
    }
  }
  return { winPoints, drawPoints };
};

export const scoringScaleForTournament = (
  tournament?: import('@/types').Tournament
): SwissScoringScale | undefined => {
  if (!tournament) return undefined;
  const isTeam =
    tournament.format === 'team-swiss' ||
    tournament.format === 'team-round-robin';
  return scoringScaleForBasis(
    isTeam ? (tournament.teamPoints ?? 'matchpoints') : null,
    tournament.boardCount,
    tournament.tiebreakRules
  );
};

const scoringScaleForSchedule = (
  format: SwissFormat,
  opts?: SwissScheduleOpts
): SwissScoringScale =>
  scoringScaleForBasis(
    isTeamFormat(format) ? (opts?.team_points ?? 'matchpoints') : null,
    opts?.board_count,
    opts?.tiebreak_rules
  );

const tournamentSwissFormat = (
  format: import('@/types').Tournament['format']
): SwissFormat =>
  ({
    'single-elimination': 'single_elimination',
    'double-elimination': 'double_elimination',
    'round-robin': 'round_robin',
    'team-round-robin': 'team_round_robin',
    swiss: 'swiss',
    'team-swiss': 'team_swiss',
    'group-stage': 'group_stage',
    'double-round-robin': 'double_round_robin',
  })[format] as SwissFormat;

/// Build the exact tie-break context for a desktop tournament. Round-robin
/// schedules are often generated in full before round one, so the withdrawal
/// horizon is the latest round with an entered result rather than the maximum
/// scheduled match round.
export const swissTiebreakContext = (
  tournament: import('@/types').Tournament,
  matches: AppMatch[],
  teamMatchPoints: SwissTeamPointScoring = false
): SwissTiebreakContext => {
  const format = tournamentSwissFormat(tournament.format);
  const teamBasis = normalizeTeamPointScoring(teamMatchPoints);
  const rules = normalizeTiebreakRules(tournament.tiebreakRules);
  const resultRound = matches.reduce(
    (max, match) =>
      match.status === 'completed' || match.status === 'walkover'
        ? Math.max(max, match.round)
        : max,
    0
  );
  const scheduledRound = matches.reduce(
    (max, match) => Math.max(max, match.round),
    0
  );
  const gamePointScale = Math.max(1, tournament.boardCount ?? 1);
  const defaultWin =
    teamBasis === 'matchpoints'
      ? 2
      : teamBasis === 'gamepoints'
        ? gamePointScale
        : 1;
  const defaultDraw =
    teamBasis === 'matchpoints'
      ? 1
      : teamBasis === 'gamepoints'
        ? gamePointScale / 2
        : 0.5;
  let winPoints = rules.win_points ?? defaultWin;
  let drawPoints = rules.draw_points ?? defaultDraw;
  if (drawPoints > winPoints) {
    if (rules.draw_points !== undefined) drawPoints = defaultDraw;
    if (drawPoints > winPoints) {
      winPoints = defaultWin;
      drawPoints = defaultDraw;
    }
  }
  const normalizedRules: SwissTiebreakRules = {
    ...rules,
    ...(rules.win_points !== undefined ? { win_points: winPoints } : {}),
    ...(rules.draw_points !== undefined ? { draw_points: drawPoints } : {}),
  };
  return {
    pairing_scheme:
      format === 'round_robin' ||
      format === 'team_round_robin' ||
      format === 'double_round_robin'
        ? 'round_robin'
        : 'swiss',
    rules: normalizedRules,
    standings_round: resultRound,
    scheduled_rounds: tournament.rounds ?? scheduledRound,
    win_points: winPoints,
    draw_points: drawPoints,
  };
};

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
  teamMatchPoints: SwissTeamPointScoring = false,
  tournament?: import('@/types').Tournament
): Promise<SwissStanding[]> => {
  await ensureWasm();
  const playerJson = playersJson(
    participants,
    matches,
    groupName,
    teamMatchPoints,
    scoringScaleForTournament(tournament)
  );
  const orderJson = JSON.stringify(normalizeTiebreakers(tiebreakers));
  if (!tournament) {
    return JSON.parse(
      standings_config_json(playerJson, orderJson)
    ) as SwissStanding[];
  }
  return JSON.parse(
    standings_context_json(
      playerJson,
      orderJson,
      JSON.stringify(swissTiebreakContext(tournament, matches, teamMatchPoints))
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

/// Generate the exact TRF(x) interchange input consumed by bbpPairings or
/// JaVaFo. `unavailableIds` uses the temporary core player ids (one-based
/// positions in `participants` when `playersJson` was built).
export const swissExternalPairingInput = async (
  metaJson: string,
  playerJson: string,
  targetRound: number,
  unavailableIds: number[],
  engine: 'bbp' | 'javafo'
): Promise<string> => {
  await ensureWasm();
  return external_pairing_input_json(
    metaJson,
    playerJson,
    targetRound,
    JSON.stringify(unavailableIds),
    engine
  );
};

/// Validate an external engine's pairing output and translate its TRF(x)
/// starting numbers back into the temporary core player ids.
export const swissExternalPairingParse = async (
  output: string,
  playerJson: string,
  targetRound: number
): Promise<SwissPairing[]> => {
  await ensureWasm();
  return JSON.parse(
    external_pairing_parse_json(output, playerJson, targetRound)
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
    teamPointScoring(format, opts?.team_points),
    scoringScaleForSchedule(format, opts)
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
    teamPointScoring(format, opts?.team_points),
    scoringScaleForSchedule(format, opts)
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

const cleanList = (values?: string[]): string[] | undefined => {
  const cleaned = values?.map((value) => value.trim()).filter(Boolean);
  return cleaned?.length ? cleaned : undefined;
};

const normalizePrizeTiePolicy = (
  prize: MoneyPrize
): SwissPrizeTiePolicy | null => {
  const policy = prize.tiePolicy ?? prize.ties;
  switch (policy) {
    case 'share':
    case 'share_equally':
      return 'share_equally';
    case 'tiebreak':
    case 'tiebreak_order':
      return 'tiebreak_order';
    case 'manual':
      return 'manual';
    case 'share_adjacent_places':
      return 'share_adjacent_places';
    default:
      return null;
  }
};

const normalizePrizeRedistribution = (
  value?: PrizeRules['redistribution']
): SwissPrizeRedistribution | null =>
  value === 'share_among_tied' || value === 'unassigned'
    ? value
    : value === 'next_eligible'
      ? 'next_eligible'
      : null;

const prizeEligibilityToSwiss = (
  prize: MoneyPrize
): SwissPrizeEligibility | undefined => {
  const eligibility = prize.eligibility;
  if (!eligibility) return undefined;
  return {
    overall_places: eligibility.overallPlaces?.length
      ? eligibility.overallPlaces
      : undefined,
    min_overall_place: eligibility.minOverallPlace ?? null,
    max_overall_place: eligibility.maxOverallPlace ?? null,
    category_place: eligibility.categoryPlace ?? null,
    category: eligibility.category || null,
    min_rating: eligibility.minRating ?? null,
    max_rating: eligibility.maxRating ?? null,
    include_unrated: eligibility.includeUnrated,
    player_types: cleanList(eligibility.playerTypes),
    sexes: cleanList(eligibility.sexes),
    groups: cleanList(eligibility.groups),
    federations: cleanList(eligibility.federations),
    clubs: cleanList(eligibility.clubs),
  };
};

const prizeToSwiss = (prize: MoneyPrize): SwissMoneyPrize => ({
  name: prize.name,
  amount: prize.amount,
  category: prize.category || null,
  place: prize.place ?? null,
  ties: prize.tiePolicy ? null : (prize.ties ?? null),
  kind: prize.kind ?? 'money',
  award: prize.award || null,
  currency: prize.currency || null,
  priority: prize.priority ?? null,
  series: prize.series || null,
  tie_policy: normalizePrizeTiePolicy(prize),
  eligibility: prizeEligibilityToSwiss(prize),
  one_per_player: prize.onePerPlayer ?? null,
  redistribution: normalizePrizeRedistribution(prize.redistribution),
  manual_allocations: prize.manualAllocations?.map((allocation) => ({
    player: allocation.player,
    amount: allocation.amount ?? null,
  })),
  manual_winners: cleanList(prize.manualWinners),
});

const prizeRulesToSwiss = (
  rules?: PrizeRules
): {
  one_prize_per_player: boolean;
  redistribution: SwissPrizeRedistribution;
} => ({
  one_prize_per_player: rules?.onePrizePerPlayer ?? false,
  redistribution:
    normalizePrizeRedistribution(rules?.redistribution) ?? 'next_eligible',
});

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
  tiebreaks: normalizeTiebreakers(
    tiebreakersForFormat(
      tournament.format,
      tournament.tiebreakers?.length
        ? tournament.tiebreakers
        : defaultTiebreakersForFormat(tournament.format)
    )
  ),
  tiebreak_rules: normalizeTiebreakRules(tournament.tiebreakRules),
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
  board_count: tournament.boardCount ?? null,
  statusline: tournament.statusline ?? null,
  min_games_board_list: tournament.minGamesBoardList ?? 0,
  rating_categories: tournament.ratingCategories ?? [],
  money_prizes: (tournament.moneyPrizes ?? []).map(prizeToSwiss),
  prize_rules: prizeRulesToSwiss(tournament.prizeRules),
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
      teamPointScoring(format, tournament.teamPoints),
      scoringScaleForTournament(tournament)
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
      teamPointScoring(format, tournament.teamPoints),
      scoringScaleForTournament(tournament)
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
      teamPointScoring(format, tournament.teamPoints),
      scoringScaleForTournament(tournament)
    ),
    JSON.stringify(options)
  );
};

export interface SwissKnsbReportOptions {
  contact: string;
}

export interface SwissIcuReportOptions {
  website: string;
}

export interface SwissUscfReportOptions {
  eventId: string;
  affiliateId: string;
  state: string;
  zipCode: string;
  country: string;
  sendCrosstable?: string;
  chiefTdId: string;
  assistantTdId?: string;
  otherTdIds?: string;
  sectionName?: string;
  ratingSystem: 'R' | 'D' | 'Q';
  sectionType?: 'N' | 'P' | 'J' | 'S';
  grandPrixStatus?: 'N' | 'G' | 'E';
  grandPrixPoints?: string;
  fideRated?: boolean;
  fideChiefArbiterId?: string;
  fideDeputyArbiterId?: string;
}

const federationPlayersJson = (
  participants: AppParticipant[],
  matches: AppMatch[],
  format: SwissFormat,
  tournament: import('@/types').Tournament,
  groupName?: (groupId: string) => string | undefined
): string =>
  playersJson(
    participants,
    matches,
    groupName,
    teamPointScoring(format, tournament.teamPoints),
    scoringScaleForTournament(tournament)
  );

/// Dutch KNSB fixed-width national rating report generated and validated by swiss-core.
export const swissKnsbReport = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  options: SwissKnsbReportOptions,
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return knsb_report_json(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    federationPlayersJson(participants, matches, format, tournament, groupName),
    JSON.stringify(options)
  );
};

/// Irish Chess Union foreign-tournament CSV generated and validated by swiss-core.
export const swissIcuReport = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  options: SwissIcuReportOptions,
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return icu_report_json(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    federationPlayersJson(participants, matches, format, tournament, groupName),
    JSON.stringify(options)
  );
};

/// ZIP archive containing THEXPORT.DBF, TSEXPORT.DBF, and TDEXPORT.DBF in the
/// US Chess draft-2C upload format, generated and validated by swiss-core.
export const swissUscfReportZip = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  options: SwissUscfReportOptions,
  groupName?: (groupId: string) => string | undefined
): Promise<Uint8Array> => {
  await ensureWasm();
  return uscf_report_zip(
    JSON.stringify(swissTournamentMeta(tournament, format)),
    federationPlayersJson(participants, matches, format, tournament, groupName),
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
      teamPointScoring(format, tournament.teamPoints),
      scoringScaleForTournament(tournament)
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
        teamPointScoring(format, tournament.teamPoints),
        scoringScaleForTournament(tournament)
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
      teamPointScoring(format, tournament.teamPoints),
      scoringScaleForTournament(tournament)
    ),
    kind
  );
};

/// Structured deterministic prize allocation and audit document.
export const swissPrizeAllocation = async (
  tournament: import('@/types').Tournament,
  format: SwissFormat,
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined
): Promise<SwissPrizeAllocationReport> => {
  await ensureWasm();
  return JSON.parse(
    prize_allocation_json(
      JSON.stringify(swissTournamentMeta(tournament, format)),
      playersJson(
        participants,
        matches,
        groupName,
        teamPointScoring(format, tournament.teamPoints),
        scoringScaleForTournament(tournament)
      )
    )
  ) as SwissPrizeAllocationReport;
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
  | 'prize-audit'
  | 'prize-certificates'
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
      teamPointScoring(format, tournament.teamPoints),
      scoringScaleForTournament(tournament)
    ),
    round
  );
};

/// Parse PGN into normalized JSON games for inspection/import workflows.
export const swissParsePgn = async (input: string): Promise<unknown[]> => {
  await ensureWasm();
  return JSON.parse(pgn_parse_json(input)) as unknown[];
};

/// Validate standalone movetext entered in the desktop UI. Empty input is
/// valid and produces no diagnostics.
export const swissValidateMovetext = async (
  input: string,
  expectedResult?: '1-0' | '0-1' | '1/2-1/2' | '*'
): Promise<SwissValidatedMovetext> => {
  if (!input.trim()) {
    return {
      tags: {},
      movetext: '',
      result: expectedResult ?? '*',
      diagnostics: [],
      valid: true,
    };
  }
  await ensureWasm();
  const raw = expectedResult
    ? pgn_validate_movetext_for_result_json(input, expectedResult)
    : pgn_validate_movetext_json(input);
  const parsed = JSON.parse(raw) as
    | (Partial<SwissValidatedMovetext> &
        Pick<SwissValidatedMovetext, 'movetext'>)
    | null;
  return {
    tags: parsed?.tags ?? {},
    movetext: parsed?.movetext ?? input,
    result: parsed?.result ?? expectedResult ?? '*',
    diagnostics: parsed?.diagnostics ?? [],
    valid: parsed?.valid ?? true,
  };
};

/// Validate PGN and build a non-mutating tournament import plan. The WASM
/// ids are one-based positions in the supplied participant array.
export const swissPlanPgnImport = async (
  participants: AppParticipant[],
  matches: AppMatch[],
  input: string,
  lenient = false,
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints: SwissTeamPointScoring = false,
  scoringScale?: SwissScoringScale
): Promise<SwissPgnImportPlan> => {
  await ensureWasm();
  return JSON.parse(
    pgn_import_plan_json(
      playersJsonWithPending(
        participants,
        matches,
        groupName,
        teamMatchPoints,
        scoringScale
      ),
      input,
      lenient
    )
  ) as SwissPgnImportPlan;
};

/// Validate a structured print template using the same rules as swiss-core.
export const swissValidatePrintTemplate = async (
  template: SwissPrintTemplate
): Promise<SwissPrintTemplateValidation> => {
  await ensureWasm();
  return JSON.parse(
    print_template_validate_json(JSON.stringify(template))
  ) as SwissPrintTemplateValidation;
};

/// Fetch the standard template whose visual output matches the pre-template
/// report layout. It is also the migration default for existing users.
export const swissDefaultPrintTemplate =
  async (): Promise<SwissPrintTemplate> => {
    await ensureWasm();
    return JSON.parse(print_template_default_json()) as SwissPrintTemplate;
  };

/// Apply a structured print template to generated report HTML. User text is
/// escaped by the Rust renderer; arbitrary HTML/CSS is intentionally not part
/// of the template model.
export const swissApplyPrintTemplate = async (
  html: string,
  template: SwissPrintTemplate,
  context: SwissPrintTemplateContext
): Promise<string> => {
  await ensureWasm();
  return print_template_apply_json(
    html,
    JSON.stringify(template),
    JSON.stringify(context)
  );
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
    playersJsonWithPending(
      participants,
      matches,
      groupName,
      teamPointScoring(format, tournament.teamPoints),
      scoringScaleForTournament(tournament)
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
    teamPointScoring(format, tournament.teamPoints),
    scoringScaleForTournament(tournament)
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
const singleWasmPlayer = (participant: AppParticipant): unknown =>
  toWasmPlayers([participant], [])[0]?.player;

/// Validate one desktop team roster using the same swiss-core rules as CLI
/// tournaments and generated reports.
export const swissValidateTeamRoster = async (
  participant: AppParticipant,
  boardCount?: number,
  enforceBoardOrder = false
): Promise<string[]> => {
  await ensureWasm();
  const player = singleWasmPlayer(participant);
  return JSON.parse(
    team_rosters_validate_json(
      JSON.stringify([{ player, points: 0, games: [] }]),
      boardCount,
      enforceBoardOrder
    )
  ) as string[];
};

/// Validate a color-accurate independent board-result sheet using swiss-core.
export const swissValidateTeamBoardMatch = async (
  participant1: AppParticipant,
  participant2: AppParticipant,
  boards: SwissTeamBoardGame[],
  boardCount?: number,
  enforceBoardOrder = false,
  expectedTotals?: { first: number; second: number }
): Promise<string[]> => {
  await ensureWasm();
  return JSON.parse(
    team_board_match_validate_json(
      JSON.stringify(singleWasmPlayer(participant1)),
      JSON.stringify(singleWasmPlayer(participant2)),
      JSON.stringify(boards),
      boardCount,
      enforceBoardOrder,
      expectedTotals?.first,
      expectedTotals?.second
    )
  ) as string[];
};

export const swissTeamBoardTotals = async (
  boards: SwissTeamBoardGame[]
): Promise<[number, number]> => {
  await ensureWasm();
  return JSON.parse(team_board_totals_json(JSON.stringify(boards))) as [
    number,
    number,
  ];
};

export const swissTeamBoardLevelPlayers = async (
  participants: AppParticipant[],
  matches: AppMatch[],
  teamMatchPoints: SwissTeamPointScoring = 'matchpoints',
  scoringScale?: SwissScoringScale
): Promise<SwissTournamentPlayer[]> => {
  await ensureWasm();
  const players = toWasmPlayers(
    participants,
    matches,
    undefined,
    teamMatchPoints,
    scoringScale
  );
  return JSON.parse(
    team_board_level_players_json(JSON.stringify(players))
  ) as SwissTournamentPlayer[];
};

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
