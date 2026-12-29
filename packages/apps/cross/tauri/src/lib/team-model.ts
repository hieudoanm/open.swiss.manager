import type { Match, MatchSet, Participant, TeamPlayer } from '@/types';
import type {
  SwissGameResultKind,
  SwissTeamBoardGame,
  SwissTeamPlayer,
} from '@/lib/swiss-types';

export const legacyTeamPlayerId = (
  participantId: string,
  board: number
): string => `legacy-${participantId}-${board}`;

const byBoard = (a: TeamPlayer, b: TeamPlayer): number =>
  (a.boardNumber ?? Number.MAX_SAFE_INTEGER) -
    (b.boardNumber ?? Number.MAX_SAFE_INTEGER) ||
  a.name.localeCompare(b.name) ||
  a.id.localeCompare(b.id);

/// Structured roster for a team participant. Legacy one-line-name rosters are
/// migrated as deterministic stable identities without requiring a destructive
/// storage migration; saving the participant persists the structured form.
export const teamRoster = (participant: Participant): TeamPlayer[] => {
  if (participant.rosterPlayers?.length) {
    return participant.rosterPlayers
      .map((player, index) => ({
        ...player,
        boardNumber: player.boardNumber ?? index + 1,
        active: player.active ?? true,
      }))
      .sort(byBoard);
  }
  return (participant.roster ?? [])
    .map((name, index) => ({
      id: legacyTeamPlayerId(participant.id, index + 1),
      name,
      boardNumber: index + 1,
      active: true,
    }))
    .sort(byBoard);
};

export const withTeamRoster = (
  participant: Participant,
  roster: TeamPlayer[]
): Participant => {
  const normalized = roster
    .filter((player) => player.name.trim() || player.id.trim())
    .map((player, index) => ({
      ...player,
      id: player.id.trim() || legacyTeamPlayerId(participant.id, index + 1),
      name: player.name.trim(),
      boardNumber: player.boardNumber ?? index + 1,
      active: player.active ?? true,
    }))
    .sort(byBoard);
  return {
    ...participant,
    rosterPlayers: normalized.length > 0 ? normalized : undefined,
    // Keep the legacy string mirror for backwards compatibility with older
    // exports and lightweight display paths.
    roster:
      normalized.length > 0
        ? normalized.map((player) => player.name)
        : undefined,
  };
};

const mergeTeamPlayerMetadata = (
  local: TeamPlayer,
  remote: TeamPlayer
): TeamPlayer => ({
  ...local,
  title: local.title ?? remote.title,
  rating: local.rating ?? remote.rating,
  nationalRating: local.nationalRating ?? remote.nationalRating,
  fideId: local.fideId ?? remote.fideId,
  federation: local.federation ?? remote.federation,
  sex: local.sex ?? remote.sex,
  birthDate: local.birthDate ?? remote.birthDate,
  club: local.club ?? remote.club,
  nationalId: local.nationalId ?? remote.nationalId,
  region: local.region ?? remote.region,
  chessResultsUid: local.chessResultsUid ?? remote.chessResultsUid,
  familyName: local.familyName ?? remote.familyName,
  givenName: local.givenName ?? remote.givenName,
  boardNumber: local.boardNumber ?? remote.boardNumber,
  active: local.active ?? remote.active,
});

/// Union structured rosters by stable id, falling back to a unique normalized
/// name match for roster identities written before stable ids existed or by an
/// offline copy with different local participant UUIDs. Local corrections win;
/// remote-only substitute players are preserved.
export const mergeTeamRosters = (
  local: TeamPlayer[],
  remote: TeamPlayer[]
): TeamPlayer[] => {
  const merged = local.map((player) => ({ ...player }));
  for (const remotePlayer of remote) {
    let index = merged.findIndex((player) => player.id === remotePlayer.id);
    if (index < 0 && remotePlayer.name.trim()) {
      const wanted = normalizeName(remotePlayer.name);
      const matches = merged
        .map((player, playerIndex) => ({ player, playerIndex }))
        .filter(({ player }) => normalizeName(player.name) === wanted);
      if (matches.length === 1) index = matches[0].playerIndex;
    }
    if (index >= 0) {
      merged[index] = mergeTeamPlayerMetadata(merged[index], remotePlayer);
    } else {
      merged.push({ ...remotePlayer });
    }
  }
  return merged.sort(byBoard);
};

export const swissTeamPlayer = (player: TeamPlayer): SwissTeamPlayer => ({
  id: player.id,
  name: player.name,
  title: player.title ?? null,
  rating: player.rating ?? null,
  national_rating: player.nationalRating ?? null,
  fide_id: player.fideId ?? null,
  federation: player.federation ?? null,
  sex: player.sex ?? null,
  birth_date: player.birthDate ?? null,
  club: player.club ?? null,
  national_id: player.nationalId ?? null,
  region: player.region ?? null,
  chess_results_uid: player.chessResultsUid ?? null,
  family_name: player.familyName ?? null,
  given_name: player.givenName ?? null,
  board_number: player.boardNumber ?? null,
  active: player.active ?? true,
});

export const teamPlayerFromSwiss = (player: SwissTeamPlayer): TeamPlayer => ({
  id: player.id,
  name: player.name,
  title: player.title ?? undefined,
  rating: player.rating ?? undefined,
  nationalRating: player.national_rating ?? undefined,
  fideId: player.fide_id ?? undefined,
  federation: player.federation ?? undefined,
  sex: player.sex ?? undefined,
  birthDate: player.birth_date ?? undefined,
  club: player.club ?? undefined,
  nationalId: player.national_id ?? undefined,
  region: player.region ?? undefined,
  chessResultsUid: player.chess_results_uid ?? undefined,
  familyName: player.family_name ?? undefined,
  givenName: player.given_name ?? undefined,
  boardNumber: player.board_number ?? undefined,
  active: player.active ?? true,
});

const normalizeName = (value: string): string =>
  value.trim().replace(/\s+/g, ' ').toLocaleLowerCase();

export const findTeamPlayer = (
  roster: TeamPlayer[],
  id?: string,
  name?: string
): TeamPlayer | undefined => {
  if (id?.trim()) {
    const byId = roster.find((player) => player.id === id.trim());
    if (byId) return byId;
  }
  if (!name?.trim()) return undefined;
  const wanted = normalizeName(name);
  const matches = roster.filter(
    (player) => normalizeName(player.name) === wanted
  );
  return matches.length === 1 ? matches[0] : undefined;
};

const resolveSidePlayer = (
  roster: TeamPlayer[],
  id: string | undefined,
  legacyName: string | undefined
): { id: string; name: string } => {
  const player = findTeamPlayer(roster, id, legacyName);
  return {
    id: player?.id ?? id?.trim() ?? legacyName?.trim() ?? '',
    name: player?.name ?? legacyName?.trim() ?? '',
  };
};

/** Side-oriented board result used by the match-sheet editor. */
export type SideBoardResultKind =
  'played' | 'p1_forfeit_win' | 'p2_forfeit_win' | 'double_forfeit';

export const boardKindFromSideKind = (
  board: number,
  kind: SideBoardResultKind = 'played'
): SwissGameResultKind => {
  const firstIsWhite = board % 2 === 1;
  if (kind === 'p1_forfeit_win') {
    return firstIsWhite ? 'white_forfeit_win' : 'black_forfeit_win';
  }
  if (kind === 'p2_forfeit_win') {
    return firstIsWhite ? 'black_forfeit_win' : 'white_forfeit_win';
  }
  return kind === 'double_forfeit' ? 'double_forfeit' : 'played';
};

export const sideKindFromBoardKind = (
  board: number,
  kind: SwissGameResultKind | undefined = 'played'
): SideBoardResultKind => {
  const firstIsWhite = board % 2 === 1;
  if (kind === 'white_forfeit_win') {
    return firstIsWhite ? 'p1_forfeit_win' : 'p2_forfeit_win';
  }
  if (kind === 'black_forfeit_win') {
    return firstIsWhite ? 'p2_forfeit_win' : 'p1_forfeit_win';
  }
  return kind === 'double_forfeit' ? 'double_forfeit' : 'played';
};

/// Convert side-oriented desktop board rows into swiss-core's color-accurate
/// independent board games. The first/aggregate-white team has White on odd
/// boards and Black on even boards, matching standard team-match color
/// alternation.
export const boardGamesFromSets = (
  sets: MatchSet[],
  participant1: Participant,
  participant2: Participant
): SwissTeamBoardGame[] => {
  const roster1 = teamRoster(participant1);
  const roster2 = teamRoster(participant2);
  return sets.map((set, index) => {
    const board = set.board ?? index + 1;
    const side1 = resolveSidePlayer(roster1, set.p1PlayerId, set.p1Player);
    const side2 = resolveSidePlayer(roster2, set.p2PlayerId, set.p2Player);
    const firstIsWhite = board % 2 === 1;
    const white = firstIsWhite ? side1 : side2;
    const black = firstIsWhite ? side2 : side1;
    return {
      board,
      white_player_id: white.id,
      black_player_id: black.id,
      white_player_name: white.name,
      black_player_name: black.name,
      white_points: firstIsWhite ? set.p1Score : set.p2Score,
      black_points: firstIsWhite ? set.p2Score : set.p1Score,
      kind: set.kind ?? 'played',
      moves: set.movesPgn?.trim() || null,
    };
  });
};

/// Aggregate first/second team points from color-accurate board games using
/// alternating colors down the sheet. This mirrors swiss-core team_board_totals.
export const teamBoardTotals = (
  boards: SwissTeamBoardGame[]
): { first: number; second: number } =>
  boards.reduce(
    (totals, board) => {
      if (board.board % 2 === 1) {
        return {
          first: totals.first + board.white_points,
          second: totals.second + board.black_points,
        };
      }
      return {
        first: totals.first + board.black_points,
        second: totals.second + board.white_points,
      };
    },
    { first: 0, second: 0 }
  );

/// Merge an authoritative remote board sheet into local side-oriented rows.
/// Existing local scores/player corrections win; stable identities, result
/// kinds, movetext, and boards absent locally are filled from the remote sheet.
export const mergeBoardSets = (
  localSets: MatchSet[] | undefined,
  remoteBoards: SwissTeamBoardGame[],
  participant1: Participant,
  participant2: Participant
): MatchSet[] => {
  const remoteSets = setsFromBoardGames(
    remoteBoards,
    participant1,
    participant2
  );
  if (!localSets?.length) return remoteSets;
  const merged: MatchSet[] = localSets.map((local, index) => ({
    ...local,
    board: local.board ?? index + 1,
  }));
  for (const remote of remoteSets) {
    const index = merged.findIndex((local) => local.board === remote.board);
    if (index < 0) {
      merged.push({ ...remote });
      continue;
    }
    const local = merged[index];
    merged[index] = {
      ...remote,
      ...local,
      p1PlayerId: local.p1PlayerId ?? remote.p1PlayerId,
      p2PlayerId: local.p2PlayerId ?? remote.p2PlayerId,
      p1Player: local.p1Player ?? remote.p1Player,
      p2Player: local.p2Player ?? remote.p2Player,
      kind: local.kind ?? remote.kind,
      movesPgn: local.movesPgn ?? remote.movesPgn,
    };
  }
  return merged.sort((a, b) => (a.board ?? 0) - (b.board ?? 0));
};

export const boardGamesFromMatch = (
  match: Match,
  participant1: Participant | undefined,
  participant2: Participant | undefined
): SwissTeamBoardGame[] => {
  if (
    !participant1 ||
    !participant2 ||
    !match.sets?.length ||
    !match.sets.some((set) => set.board != null)
  ) {
    return [];
  }
  return boardGamesFromSets(match.sets, participant1, participant2);
};

/// Convert color-accurate board games (usually from an offline swiss-core
/// package) back into side-oriented desktop sheet rows for the first/second
/// team in a pairing.
export const setsFromBoardGames = (
  boards: SwissTeamBoardGame[],
  participant1: Participant,
  participant2: Participant
): MatchSet[] =>
  boards.map((board, index) => {
    const firstIsWhite = board.board % 2 === 1;
    const side1Id = firstIsWhite
      ? board.white_player_id
      : board.black_player_id;
    const side2Id = firstIsWhite
      ? board.black_player_id
      : board.white_player_id;
    const side1Name = firstIsWhite
      ? board.white_player_name
      : board.black_player_name;
    const side2Name = firstIsWhite
      ? board.black_player_name
      : board.white_player_name;
    const side1 = findTeamPlayer(teamRoster(participant1), side1Id, side1Name);
    const side2 = findTeamPlayer(teamRoster(participant2), side2Id, side2Name);
    return {
      board: board.board ?? index + 1,
      p1PlayerId: side1?.id ?? side1Id,
      p2PlayerId: side2?.id ?? side2Id,
      p1Player: side1?.name ?? side1Name,
      p2Player: side2?.name ?? side2Name,
      p1Score: firstIsWhite ? board.white_points : board.black_points,
      p2Score: firstIsWhite ? board.black_points : board.white_points,
      kind: board.kind ?? 'played',
      movesPgn: board.moves ?? undefined,
    };
  });
