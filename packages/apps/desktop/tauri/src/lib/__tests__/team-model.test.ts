import {
  boardGamesFromMatch,
  boardGamesFromSets,
  boardKindFromSideKind,
  legacyTeamPlayerId,
  mergeBoardSets,
  sideKindFromBoardKind,
  setsFromBoardGames,
  teamRoster,
  withTeamRoster,
} from '@/lib/team-model';
import { toWasmPlayers } from '@/lib/swiss';
import type { Match, Participant } from '@/types';

const participant = (
  id: string,
  name: string,
  roster: string[]
): Participant => ({
  id,
  tournamentId: 't1',
  name,
  roster,
});

const teamMatch = (overrides: Partial<Match> = {}): Match => ({
  id: 'm1',
  tournamentId: 't1',
  round: 1,
  participant1Id: 'p1',
  participant2Id: 'p2',
  participant1Score: 1.5,
  participant2Score: 0.5,
  winnerId: 'p1',
  status: 'completed',
  ...overrides,
});

describe('independent board-level team-player desktop model', () => {
  it('migrates legacy name-only rosters to deterministic stable identities', () => {
    const team = participant('p1', 'Alpha', ['Anna', 'Boris']);
    const roster = teamRoster(team);
    expect(roster).toEqual([
      expect.objectContaining({
        id: legacyTeamPlayerId('p1', 1),
        name: 'Anna',
        boardNumber: 1,
        active: true,
      }),
      expect.objectContaining({
        id: legacyTeamPlayerId('p1', 2),
        name: 'Boris',
        boardNumber: 2,
        active: true,
      }),
    ]);

    const structured = withTeamRoster(team, [
      { ...roster[0], name: 'Anna Corrected' },
      roster[1],
    ]);
    expect(structured.rosterPlayers?.[0].id).toBe(roster[0].id);
    expect(structured.roster).toEqual(['Anna Corrected', 'Boris']);
  });

  it('converts side-oriented sheets into color-accurate board games', () => {
    const first = participant('p1', 'Alpha', ['Anna', 'Boris']);
    const second = participant('p2', 'Beta', ['Carla', 'David']);
    const boards = boardGamesFromSets(
      [
        {
          board: 1,
          p1PlayerId: legacyTeamPlayerId('p1', 1),
          p2PlayerId: legacyTeamPlayerId('p2', 1),
          p1Score: 1,
          p2Score: 0,
        },
        {
          board: 2,
          p1PlayerId: legacyTeamPlayerId('p1', 2),
          p2PlayerId: legacyTeamPlayerId('p2', 2),
          p1Score: 0.5,
          p2Score: 0.5,
        },
      ],
      first,
      second
    );

    expect(boards[0]).toEqual(
      expect.objectContaining({
        white_player_id: legacyTeamPlayerId('p1', 1),
        black_player_id: legacyTeamPlayerId('p2', 1),
        white_points: 1,
        black_points: 0,
      })
    );
    expect(boards[1]).toEqual(
      expect.objectContaining({
        white_player_id: legacyTeamPlayerId('p2', 2),
        black_player_id: legacyTeamPlayerId('p1', 2),
        white_points: 0.5,
        black_points: 0.5,
      })
    );
  });

  it('translates side-oriented forfeit results into color-accurate board kinds', () => {
    expect(boardKindFromSideKind(1, 'p1_forfeit_win')).toBe(
      'white_forfeit_win'
    );
    expect(boardKindFromSideKind(2, 'p1_forfeit_win')).toBe(
      'black_forfeit_win'
    );
    expect(boardKindFromSideKind(2, 'p2_forfeit_win')).toBe(
      'white_forfeit_win'
    );
    expect(sideKindFromBoardKind(2, 'black_forfeit_win')).toBe(
      'p1_forfeit_win'
    );
    expect(sideKindFromBoardKind(1, 'double_forfeit')).toBe('double_forfeit');
  });

  it('round-trips board games without losing stable player identities', () => {
    const first = participant('p1', 'Alpha', ['Anna', 'Boris']);
    const second = participant('p2', 'Beta', ['Carla', 'David']);
    const original = boardGamesFromSets(
      [
        {
          board: 1,
          p1PlayerId: legacyTeamPlayerId('p1', 1),
          p2PlayerId: legacyTeamPlayerId('p2', 1),
          p1Score: 1,
          p2Score: 0,
          movesPgn: '1. e4 e5',
        },
        {
          board: 2,
          p1PlayerId: legacyTeamPlayerId('p1', 1),
          p2PlayerId: legacyTeamPlayerId('p2', 1),
          p1Score: 0,
          p2Score: 0,
          kind: 'double_forfeit',
        },
      ],
      first,
      second
    );
    const sets = setsFromBoardGames(original, first, second);
    expect(sets[0]).toEqual(
      expect.objectContaining({
        board: 1,
        p1PlayerId: legacyTeamPlayerId('p1', 1),
        p2PlayerId: legacyTeamPlayerId('p2', 1),
        p1Player: 'Anna',
        p2Player: 'Carla',
        p1Score: 1,
        p2Score: 0,
        movesPgn: '1. e4 e5',
      })
    );
    expect(sets[1]).toEqual(
      expect.objectContaining({
        board: 2,
        kind: 'double_forfeit',
        p1Score: 0,
        p2Score: 0,
      })
    );
    expect(boardGamesFromSets(sets, first, second)).toEqual(original);
  });

  it('fills legacy board rows with remote stable identities without overriding local scores', () => {
    const first = participant('p1', 'Alpha', ['Anna', 'Boris']);
    const second = participant('p2', 'Beta', ['Carla', 'David']);
    const remote = [
      {
        board: 1,
        white_player_id: legacyTeamPlayerId('p1', 1),
        black_player_id: legacyTeamPlayerId('p2', 1),
        white_player_name: 'Anna',
        black_player_name: 'Carla',
        white_points: 1,
        black_points: 0,
        kind: 'played' as const,
      },
      {
        board: 2,
        white_player_id: legacyTeamPlayerId('p2', 2),
        black_player_id: legacyTeamPlayerId('p1', 2),
        white_player_name: 'David',
        black_player_name: 'Boris',
        white_points: 0,
        black_points: 0,
        kind: 'double_forfeit' as const,
      },
    ];
    const merged = mergeBoardSets(
      [{ board: 1, p1Score: 0.5, p2Score: 0.5 }],
      remote,
      first,
      second
    );
    expect(merged).toHaveLength(2);
    expect(merged[0]).toEqual(
      expect.objectContaining({
        board: 1,
        p1Score: 0.5,
        p2Score: 0.5,
        p1PlayerId: legacyTeamPlayerId('p1', 1),
        p2PlayerId: legacyTeamPlayerId('p2', 1),
        kind: 'played',
      })
    );
    expect(merged[1]).toEqual(
      expect.objectContaining({
        board: 2,
        kind: 'double_forfeit',
        p1PlayerId: legacyTeamPlayerId('p1', 2),
        p2PlayerId: legacyTeamPlayerId('p2', 2),
      })
    );
  });

  it('serializes board games into both reciprocal wasm team histories', () => {
    const first = participant('p1', 'Alpha', ['Anna', 'Boris']);
    const second = participant('p2', 'Beta', ['Carla', 'David']);
    const sets = setsFromBoardGames(
      [
        {
          board: 1,
          white_player_id: legacyTeamPlayerId('p1', 1),
          black_player_id: legacyTeamPlayerId('p2', 1),
          white_player_name: 'Anna',
          black_player_name: 'Carla',
          white_points: 1,
          black_points: 0,
          kind: 'played',
        },
        {
          board: 2,
          white_player_id: legacyTeamPlayerId('p2', 2),
          black_player_id: legacyTeamPlayerId('p1', 2),
          white_player_name: 'David',
          black_player_name: 'Boris',
          white_points: 0,
          black_points: 1,
          kind: 'played',
        },
      ],
      first,
      second
    );
    const players = toWasmPlayers(
      [first, second],
      [teamMatch({ sets })],
      undefined,
      'gamepoints'
    );

    expect(players[0].games[0].board_games).toHaveLength(2);
    expect(players[1].games[0].board_games).toHaveLength(2);
    expect(players[0].player.roster).toEqual([
      expect.objectContaining({ id: legacyTeamPlayerId('p1', 1) }),
      expect.objectContaining({ id: legacyTeamPlayerId('p1', 2) }),
    ]);
    expect(players[0].games[0].points).toBe(1.5);
    expect(players[1].games[0].points).toBe(0.5);
  });

  it('preserves board games through match conversion', () => {
    const first = participant('p1', 'Alpha', ['Anna']);
    const second = participant('p2', 'Beta', ['Carla']);
    const match = teamMatch({
      participant1Score: 1,
      participant2Score: 0,
      sets: [
        {
          board: 1,
          p1PlayerId: legacyTeamPlayerId('p1', 1),
          p2PlayerId: legacyTeamPlayerId('p2', 1),
          p1Score: 1,
          p2Score: 0,
        },
      ],
    });
    expect(boardGamesFromMatch(match, first, second)).toEqual([
      expect.objectContaining({
        board: 1,
        white_player_id: legacyTeamPlayerId('p1', 1),
        black_player_id: legacyTeamPlayerId('p2', 1),
      }),
    ]);
  });
});
