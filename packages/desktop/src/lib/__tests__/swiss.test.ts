import {
  swissChessResultsXml,
  swissImportPlayers,
  swissPgn,
  swissReport,
  swissTournamentMeta,
  toWasmPlayers,
  swissTrf16,
  normalizeTiebreakers,
  swissAdjustPgn,
  swissAdminReport,
  swissOfflineDiff,
  swissOfflineMerge,
  swissOfflinePackage,
  swissParsePgn,
  swissPrintLayout,
} from '@/lib/swiss';
import type { Match, Participant, Tournament } from '@/types';

const tournament = (overrides: Partial<Tournament> = {}): Tournament => ({
  id: 't1',
  name: 'Open Championship',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 16,
  createdAt: 1,
  updatedAt: 1,
  startDate: Date.UTC(2025, 5, 1),
  endDate: Date.UTC(2025, 5, 3),
  city: 'Vienna',
  federation: 'AUT',
  chiefArbiter: 'IA Test',
  deputyArbiter: 'FA Deputy',
  timeControl: '90+30',
  rounds: 5,
  ...overrides,
});

const participants: Participant[] = [
  {
    id: 'p1',
    tournamentId: 't1',
    name: 'Alice',
    seed: 1,
    rating: 2100,
    title: 'FM',
    fideId: 123456,
    federation: 'AUT',
    sex: 'f',
    birthDate: '1990/01/01',
    club: 'Wien',
    chessResultsUid: 101,
  },
  {
    id: 'p2',
    tournamentId: 't1',
    name: 'Bob',
    seed: 2,
    rating: 2000,
    active: true,
  },
  {
    id: 'p3',
    tournamentId: 't1',
    name: 'Carol',
    seed: 3,
    active: false,
    withdrawnRound: 2,
  },
];

const matches: Match[] = [
  {
    id: 'm1',
    tournamentId: 't1',
    round: 1,
    participant1Id: 'p1',
    participant2Id: 'p2',
    participant1Score: 1,
    participant2Score: 0,
    winnerId: 'p1',
    status: 'completed',
    movesPgn: '1. e4 e5 2. Nf3 Nc6',
  },
  {
    id: 'm2',
    tournamentId: 't1',
    round: 1,
    participant1Id: 'p3',
    participant2Id: null,
    participant1Score: 1,
    participant2Score: 0,
    winnerId: 'p3',
    status: 'completed',
  },
];

describe('swiss import/report wrappers', () => {
  it('parses CSV, XML, and TRF player lists through swiss-core', async () => {
    const csv = await swissImportPlayers(
      'name,title,rating,fide_id,federation\nAlice,FM,2100,123456,AUT\n'
    );
    expect(csv[0]).toMatchObject({
      name: 'Alice',
      title: 'FM',
      rating: 2100,
      fide_id: 123456,
      federation: 'AUT',
    });

    const xml = await swissImportPlayers(
      '<players><player><name>Bob</name><rating>2000</rating><country>GER</country></player></players>'
    );
    expect(xml[0]).toMatchObject({ name: 'Bob', rating: 2000 });
  });

  it('maps walkover wins to the selected winner', () => {
    const walkover: Match = {
      ...matches[0],
      id: 'walkover',
      participant1Score: null,
      participant2Score: null,
      winnerId: 'p2',
      status: 'walkover',
    };
    const players = toWasmPlayers(participants.slice(0, 2), [walkover]);
    expect(players[0].games[0].points).toBe(0);
    expect(players[1].games[0].points).toBe(1);
    expect(players[0].games[0].kind).toBe('black_forfeit_win');
    expect(players[1].games[0].kind).toBe('black_forfeit_win');
  });

  it('maps double forfeits to zero points and a double-forfeit kind', () => {
    const doubleForfeit: Match = {
      ...matches[0],
      participant1Score: 0,
      participant2Score: 0,
      winnerId: null,
      status: 'walkover',
    };
    const players = toWasmPlayers(participants.slice(0, 2), [doubleForfeit]);
    expect(players[0].games[0].points).toBe(0);
    expect(players[1].games[0].points).toBe(0);
    expect(players[0].games[0].kind).toBe('double_forfeit');
  });

  it('serializes national and extended administrative participant metadata', () => {
    const [player] = toWasmPlayers(
      [
        {
          ...participants[0],
          nationalId: 'NAT-42',
          familyName: 'Family',
          givenName: 'Given',
          shortName: 'Short',
          nationalRating: 2050,
          kFactor: 20,
          playerType: 'S50',
          clubNumber: 'CN-7',
          clubName: 'Club Name',
          boardNumber: 2,
          teamNumber: 4,
          rankCorrection: -1,
          additionalPoints: 0.5,
          pairingOrder: 8,
          playerStatus: '+',
          source: 'manual',
        },
      ],
      []
    );
    expect(player.player).toMatchObject({
      national_id: 'NAT-42',
      family_name: 'Family',
      given_name: 'Given',
      short_name: 'Short',
      national_rating: 2050,
      k_factor: 20,
      player_type: 'S50',
      club_number: 'CN-7',
      club_name: 'Club Name',
      board_number: 2,
      team_number: 4,
      rank_correction: -1,
      additional_points: 0.5,
      pairing_order: 8,
      status: '+',
      source: 'manual',
    });
  });

  it('uses 2/1/0 match points for team competitions', () => {
    const players = toWasmPlayers(
      participants.slice(0, 2),
      [matches[0]],
      undefined,
      true
    );
    expect(players[0].games[0].points).toBe(2);
    expect(players[1].games[0].points).toBe(0);
  });

  it('preserves aggregate board scores for game-point team competitions', () => {
    const teamMatch: Match = {
      ...matches[0],
      participant1Score: 2.5,
      participant2Score: 1.5,
      winnerId: 'p1',
      status: 'completed',
    };
    const players = toWasmPlayers(
      participants.slice(0, 2),
      [teamMatch],
      undefined,
      'gamepoints'
    );
    expect(players[0].games[0].points).toBe(2.5);
    expect(players[1].games[0].points).toBe(1.5);
    expect(players[0].points).toBe(2.5);
  });

  it('preserves configured half and zero bye points', () => {
    const halfBye: Match = {
      ...matches[1],
      participant1Score: 0.5,
      participant2Score: 0,
      winnerId: null,
      status: 'completed',
    };
    const zeroBye: Match = {
      ...matches[1],
      participant1Score: 0,
      participant2Score: 0,
      winnerId: null,
      status: 'completed',
    };
    expect(toWasmPlayers(participants, [halfBye])[2].games[0].points).toBe(0.5);
    expect(toWasmPlayers(participants, [zeroBye])[2].games[0].points).toBe(0);
  });

  it('builds report metadata with dates and falls back to venue', () => {
    expect(swissTournamentMeta(tournament(), 'swiss')).toMatchObject({
      city: 'Vienna',
      federation: 'AUT',
      start_date: '2025/06/01',
      end_date: '2025/06/03',
      chief_arbiter: 'IA Test',
      rounds: 5,
      format: 'swiss',
    });
    expect(
      swissTournamentMeta(
        tournament({ city: undefined, venue: 'Hall A', startDate: undefined }),
        'swiss'
      )
    ).toMatchObject({ city: 'Hall A', start_date: null });
  });

  it('generates TRF16 fixed-width output', async () => {
    const trf = await swissTrf16(tournament(), 'swiss', participants, matches);
    expect(trf).toContain('012 Open Championship');
    expect(trf).toContain('022 Vienna');
    expect(trf).toContain('032 AUT');
    expect(trf).toContain('001');
    const roundTrip = await swissImportPlayers(trf);
    expect(roundTrip.some((p) => p.name.includes('Alice'))).toBe(true);
  });

  it('generates PGN with recorded moves for completed games', async () => {
    const pgn = await swissPgn(tournament(), 'swiss', participants, matches);
    expect(pgn).toContain('[Event "Open Championship"]');
    expect(pgn).toContain('[White "Alice"]');
    expect(pgn).toContain('[Black "Bob"]');
    expect(pgn).toContain('[Result "1-0"]');
    expect(pgn).toContain('1. e4 e5 2. Nf3 Nc6 1-0');
    expect(pgn).not.toContain('[Black "BYE"]');
  });

  it('exports chess-results XML with forfeit-aware result codes', async () => {
    const xml = await swissChessResultsXml(
      tournament(),
      'swiss',
      participants,
      matches,
      '27289',
      'security-id',
      1
    );
    expect(xml).toContain('Tournament="27289"');
    expect(xml).toContain('Uid="101"');
    expect(xml).toContain('Result="1"');
  });

  it('exports chess-results forfeit result codes', async () => {
    const walkover: Match = {
      ...matches[0],
      participant1Score: null,
      participant2Score: null,
      status: 'walkover',
      winnerId: 'p1',
    };
    const xml = await swissChessResultsXml(
      tournament(),
      'swiss',
      participants,
      [walkover],
      '27289',
      'security-id',
      1
    );
    expect(xml).toContain('Uid="101"');
    expect(xml).toContain('Result="+"');
  });

  it('exports chess-results double-forfeit result codes', async () => {
    const doubleForfeit: Match = {
      ...matches[0],
      participant1Score: 0,
      participant2Score: 0,
      winnerId: null,
      status: 'walkover',
    };
    const xml = await swissChessResultsXml(
      tournament(),
      'swiss',
      participants,
      [doubleForfeit],
      '27289',
      'security-id',
      1
    );
    expect(xml).toContain('Uid="101"');
    expect(xml).toContain('Result="D"');
  });

  it('normalizes legacy and canonical tie-break keys with points first', () => {
    expect(
      normalizeTiebreakers([
        'sonneborn-berger',
        'head-to-head',
        'average',
        'buchholz',
      ])
    ).toEqual([
      'points',
      'sonneborn_berger',
      'direct_encounter',
      'average_opponent_buchholz',
      'buchholz',
    ]);
    expect(normalizeTiebreakers(['points', 'rating'])).toEqual([
      'points',
      'rating',
    ]);
  });

  it('generates administration reports for configured categories and teams', async () => {
    const richTournament = tournament({
      ageGroups: ['U20', 'S50'],
      cutoffDate: '2026-01-01',
      ratingCategories: [
        {
          name: 'U20',
          types: ['U20'],
          lines: 2,
        },
      ],
      moneyPrizes: [
        {
          name: 'First',
          amount: 100,
          place: 1,
        },
      ],
    });
    const richParticipants = participants.map((participant, index) => ({
      ...participant,
      birthDate: index === 0 ? '2010-01-01' : participant.birthDate,
      boardNumber: index + 1,
      teamNumber: 1,
    }));
    for (const kind of [
      'alphabetical',
      'starting-rank',
      'pairings',
      'results',
      'cross-table',
      'round-robin-cross-table',
      'match-cards',
      'category-prizes',
      'money-prizes',
      'pairing-checklist',
      'team-composition',
      'board-performance',
      'team-validation',
      'title-norms',
    ] as const) {
      const html = await swissAdminReport(
        richTournament,
        'team_swiss',
        richParticipants,
        matches,
        kind,
        1
      );
      expect(html).toContain('<html');
    }
    const categories = await swissAdminReport(
      richTournament,
      'team_swiss',
      richParticipants,
      matches,
      'category-prizes',
      1
    );
    expect(categories).toContain('U20');
  });

  it('includes pending games in professional print layouts', async () => {
    const pending: Match = {
      ...matches[0],
      id: 'pending',
      round: 2,
      participant1Score: null,
      participant2Score: null,
      winnerId: null,
      status: 'scheduled',
    };
    const sheet = await swissPrintLayout(
      tournament(),
      'swiss',
      participants,
      [pending],
      'pairing-sheet',
      2
    );
    expect(sheet).toContain('Alice');
    expect(sheet).toContain('Bob');
    const slips = await swissPrintLayout(
      tournament(),
      'swiss',
      participants,
      [pending],
      'result-slips',
      2
    );
    expect(slips).toContain('result slips');
  });

  it('parses and adjusts external PGN files', async () => {
    const input =
      '[White "Alice"]\n[Black "Bob"]\n[Round "1"]\n\n1. e4 e5 1-0\n';
    const parsed = (await swissParsePgn(input)) as Array<{
      tags: Record<string, string>;
      movetext: string;
    }>;
    expect(parsed).toHaveLength(1);
    expect(parsed[0].tags.White).toBe('Alice');
    expect(parsed[0].movetext).toContain('e4');

    const adjusted = await swissAdjustPgn(
      tournament(),
      'swiss',
      participants,
      matches,
      input,
      true
    );
    expect(adjusted).toContain('[Event "Open Championship"]');
    expect(adjusted).toContain('1. e4 e5');
  });

  it('exports, diffs, and merges implementation-neutral offline state', async () => {
    const packaged = await swissOfflinePackage(
      tournament(),
      'swiss',
      participants,
      matches
    );
    const parsed = JSON.parse(packaged) as {
      format: string;
      players: import('@/lib/swiss-types').SwissTournamentPlayer[];
    };
    expect(parsed.format).toBe('openswissmanager-offline-tournament');
    expect(parsed.players.length).toBe(participants.length);

    const remote = JSON.parse(
      JSON.stringify(parsed.players)
    ) as typeof parsed.players;
    remote[0].games = remote[0].games.map((game) => ({
      ...game,
      moves: '1. d4 d5',
    }));
    const remoteOnly = JSON.parse(
      JSON.stringify(remote[0])
    ) as (typeof remote)[number];
    remoteOnly.player.seed = null;
    remoteOnly.player.fide_id = null;
    remoteOnly.player.national_id = null;
    remoteOnly.player.name = 'Remote Only';
    remoteOnly.games = [];
    remote.push(remoteOnly);

    const differences = await swissOfflineDiff({
      local: parsed.players,
      remote,
    });
    expect(differences.join('\n')).toContain('remote-only player: Remote Only');

    const merged = await swissOfflineMerge({ local: parsed.players, remote });
    expect(merged[0].games[0]?.moves).toBe('1. e4 e5 2. Nf3 Nc6');
    expect(merged.some((player) => player.player.name === 'Remote Only')).toBe(
      true
    );
  });

  it('generates text and HTML/Excel reports', async () => {
    const text = await swissReport(
      tournament(),
      'swiss',
      participants,
      matches,
      'text'
    );
    expect(text).toContain('Open Championship');
    expect(text).toContain('Alice');

    const html = await swissReport(
      tournament(),
      'swiss',
      participants,
      matches,
      'html'
    );
    expect(html).toContain('<table');
    expect(html).toContain('Alice');

    const excel = await swissReport(
      tournament(),
      'swiss',
      participants,
      matches,
      'excel'
    );
    expect(excel).toContain('<table');
  });
});
