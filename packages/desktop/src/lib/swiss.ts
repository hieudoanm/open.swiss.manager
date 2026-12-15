import type {
  SwissDownloadedResult,
  SwissFormat,
  SwissImportedPlayer,
  SwissSchedule,
  SwissScheduleOpts,
  SwissSlot,
  SwissStanding,
  SwissTournamentMeta,
  SwissTournamentPlayer,
} from './swiss-types';
import type { Match as AppMatch, Participant as AppParticipant } from '@/types';
import init, {
  chess_results_results_json,
  chess_results_xml_json,
  ecf_report_json,
  import_players_json,
  pair_round_json,
  pgn_json,
  print_layout_json,
  resolve_slot_json,
  round_robin_json,
  report_json,
  schedule_json,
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

/// Map the app's Participant/Match model onto swiss-core's TournamentPlayer.
/// participant1 is treated as White; a completed match with equal scores or
/// no winner is a draw (0.5 each), otherwise winner 1 / loser 0.
/// `groupName` resolves a participant's groupId to the Group record name.
export const toWasmPlayers = (
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints = false
): WasmPlayer[] => {
  const winPoints = teamMatchPoints ? 2 : 1;
  const drawPoints = teamMatchPoints ? 1 : 0.5;
  const index = new Map(participants.map((p, i) => [p.id, i + 1]));
  const name = new Map(participants.map((p, i) => [i + 1, p.name]));
  const games = new Map<number, WasmGame[]>();

  for (const m of matches) {
    if (m.status !== 'completed' && m.status !== 'walkover') continue;
    const w = index.get(m.participant1Id!);
    if (w === undefined) continue;
    // bye / walkover-by-null: automatic win, phantom opponent -1
    if (m.participant2Id == null) {
      if (m.winnerId === m.participant1Id || m.status === 'walkover') {
        games.set(w, [
          ...(games.get(w) ?? []),
          {
            round: m.round,
            opponent_id: -1,
            opponent_name: 'BYE',
            color: 'White',
            points: winPoints,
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
    const p1Points = doubleForfeit
      ? 0
      : draw
        ? drawPoints
        : m.winnerId === m.participant1Id
          ? winPoints
          : 0;
    if (b === undefined) continue;
    const p2Points = doubleForfeit
      ? 0
      : draw
        ? drawPoints
        : winPoints - p1Points;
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
        chess_results_uid: p.chessResultsUid ?? null,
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
  teamMatchPoints = false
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
  teamMatchPoints = false
): string =>
  JSON.stringify(
    toWasmPlayers(participants, matches, groupName, teamMatchPoints)
  );

const isTeamFormat = (format: SwissFormat): boolean =>
  format === 'team_swiss' || format === 'team_round_robin';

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

export const swissStandings = async (
  participants: AppParticipant[],
  matches: AppMatch[],
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints = false
): Promise<SwissStanding[]> => {
  await ensureWasm();
  return JSON.parse(
    standings_json(
      playersJson(participants, matches, groupName, teamMatchPoints)
    )
  ) as SwissStanding[];
};

export const swissPairRound = async (
  participants: AppParticipant[],
  matches: AppMatch[],
  round: number,
  groupName?: (groupId: string) => string | undefined,
  teamMatchPoints = false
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
    isTeamFormat(format)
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
    isTeamFormat(format)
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
  void tournament;
  return chess_results_xml_json(
    playersJson(participants, matches, groupName, isTeamFormat(format)),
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
  groupName?: (groupId: string) => string | undefined
): Promise<string> => {
  await ensureWasm();
  return swiss_manager_xml_json(
    playersJson(participants, matches, groupName, isTeamFormat(format)),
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
    playersJson(participants, matches, groupName, isTeamFormat(format))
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
    playersJson(participants, matches, groupName, isTeamFormat(format)),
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
    playersJson(participants, matches, groupName, isTeamFormat(format))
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
        isTeamFormat(format)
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
    playersJson(participants, matches, groupName, isTeamFormat(format)),
    kind
  );
};
