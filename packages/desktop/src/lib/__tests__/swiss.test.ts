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
  swissPlanPgnImport,
  swissValidateMovetext,
  swissPrintLayout,
  swissPrizeAllocation,
  swissStandingsConfigured,
  swissTiebreakContext,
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
    expect(toWasmPlayers(participants, [zeroBye])[2].games[0].bye_type).toBe(
      'pairing_allocated'
    );
    expect(
      toWasmPlayers(participants, [{ ...zeroBye, byeType: 'requested' }])[2]
        .games[0].bye_type
    ).toBe('requested');
  });

  it('removes Buchholz-family tiebreakers from round-robin report metadata', () => {
    const meta = swissTournamentMeta(
      tournament({
        format: 'round-robin',
        tiebreakers: ['buchholz', 'sonneborn-berger', 'average'],
      }),
      'round_robin'
    );
    expect(meta.tiebreaks).toEqual(['points', 'sonneborn_berger']);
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
        tournament({
          format: 'team-swiss',
          teamPoints: 'gamepoints',
          boardCount: 6,
        }),
        'team_swiss'
      )
    ).toMatchObject({ board_count: 6, team_points: 'gamepoints' });
    expect(
      swissTournamentMeta(
        tournament({ city: undefined, venue: 'Hall A', startDate: undefined }),
        'swiss'
      )
    ).toMatchObject({ city: 'Hall A', start_date: null });
  });

  it('maps structured prize rules into swiss-core metadata', () => {
    const meta = swissTournamentMeta(
      tournament({
        prizeRules: {
          onePrizePerPlayer: true,
          redistribution: 'share_among_tied',
        },
        moneyPrizes: [
          {
            name: 'Best junior',
            amount: 150,
            currency: 'EUR',
            priority: 2,
            series: 'junior-series',
            tiePolicy: 'share_adjacent_places',
            eligibility: {
              overallPlaces: [1, 2],
              category: 'U2000',
              minRating: 1200,
              maxRating: 2000,
              includeUnrated: false,
              playerTypes: ['U20'],
              sexes: ['F'],
            },
            manualAllocations: [{ player: '1', amount: 75 }],
          },
        ],
      }),
      'swiss'
    );
    expect(meta.prize_rules).toEqual({
      one_prize_per_player: true,
      redistribution: 'share_among_tied',
    });
    expect(meta.money_prizes?.[0]).toMatchObject({
      name: 'Best junior',
      currency: 'EUR',
      priority: 2,
      series: 'junior-series',
      tie_policy: 'share_adjacent_places',
      eligibility: {
        overall_places: [1, 2],
        category: 'U2000',
        min_rating: 1200,
        max_rating: 2000,
        include_unrated: false,
        player_types: ['U20'],
        sexes: ['F'],
      },
      manual_allocations: [{ player: '1', amount: 75 }],
    });
  });

  it('returns structured prize allocations and audit rows', async () => {
    const richTournament = tournament({
      moneyPrizes: [
        {
          name: 'First',
          amount: 100,
          place: 1,
          currency: 'EUR',
        },
      ],
    });
    const report = await swissPrizeAllocation(
      richTournament,
      'swiss',
      participants,
      matches
    );
    expect(report.allocations.length).toBeGreaterThan(0);
    expect(report.allocations[0]).toMatchObject({
      prize_name: 'First',
      status: 'awarded',
      currency: 'EUR',
    });
    expect(report.audit.length).toBeGreaterThan(0);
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
      'prize-audit',
      'prize-certificates',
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

  it('validates standalone movetext and preserves annotation structure', async () => {
    const valid = await swissValidateMovetext(
      '1. e4! {best} e5 (1... c5 $1) 2. Nf3 Nc6'
    );
    expect(valid.valid).toBe(true);
    expect(valid.movetext).toContain('{best}');
    expect(valid.movetext).toContain('c5 $1');
    expect(valid.diagnostics).toEqual([]);

    const invalid = await swissValidateMovetext('1. e4 e5 2. Ke3');
    expect(invalid.valid).toBe(false);
    expect(invalid.diagnostics).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          severity: 'error',
          message: expect.stringContaining("illegal SAN move 'Ke3'"),
        }),
      ])
    );
  });

  it('builds a strict PGN import plan with annotations and mismatch details', async () => {
    const pendingMatch: Match = {
      ...matches[0],
      participant1Score: null,
      participant2Score: null,
      winnerId: null,
      status: 'scheduled',
      movesPgn: undefined,
    };
    const input =
      '[White "Alice"]\n[Black "Bob"]\n[Round "1"]\n[Result "*"]\n\n1. e4! {annotated} e5 *\n';
    const plan = await swissPlanPgnImport(
      participants,
      [pendingMatch],
      input,
      false
    );
    expect(plan.ready).toBe(1);
    expect(plan.items[0]).toMatchObject({
      white_id: 1,
      black_id: 2,
      target_round: 1,
      status: 'ready',
    });
    expect(plan.items[0].movetext).toContain('e4! {annotated}');

    const badInput =
      '[White "Alice"]\n[Black "Bob"]\n[Round "1"]\n[Result "*"]\n\n1. e4 e5 2. Ke3 *\n';
    const strict = await swissPlanPgnImport(
      participants,
      [pendingMatch],
      badInput,
      false
    );
    expect(strict.rejected_invalid).toBe(1);
    expect(strict.items[0].diagnostics[0].message).toContain('illegal SAN');

    const lenient = await swissPlanPgnImport(
      participants,
      [pendingMatch],
      badInput,
      true
    );
    expect(lenient.ready).toBe(1);

    const existingMoves = await swissPlanPgnImport(
      participants,
      [{ ...pendingMatch, movesPgn: '1. d4! {existing}' }],
      input,
      false
    );
    expect(existingMoves.items[0].overwrite_existing).toBe(true);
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

  it('serializes federation tie-break rules into tournament metadata and context', () => {
    const configured = tournament({
      format: 'team-swiss',
      teamPoints: 'matchpoints',
      tiebreakRules: {
        unplayed: {
          buchholz: 'actual_opponent_score',
          sonneborn_berger: 'exclude_unplayed',
          average_opponent_buchholz: 'fide2026',
        },
        direct_encounter_forfeits: 'include',
        round_robin_withdrawals: 'count_normally',
        win_points: 3,
        draw_points: 1,
      },
    });
    expect(
      swissTournamentMeta(configured, 'team_swiss').tiebreak_rules
    ).toMatchObject({
      unplayed: {
        buchholz: 'actual_opponent_score',
        sonneborn_berger: 'exclude_unplayed',
        average_opponent_buchholz: 'fide2026',
      },
      direct_encounter_forfeits: 'include',
      round_robin_withdrawals: 'count_normally',
      win_points: 3,
      draw_points: 1,
    });
    const context = swissTiebreakContext(configured, matches, 'matchpoints');
    expect(context).toMatchObject({
      pairing_scheme: 'swiss',
      standings_round: 1,
      scheduled_rounds: 5,
      win_points: 3,
      draw_points: 1,
    });

    const gamePointContext = swissTiebreakContext(
      tournament({
        format: 'team-swiss',
        teamPoints: 'gamepoints',
        boardCount: 8,
      }),
      matches,
      'gamepoints'
    );
    expect(gamePointContext.win_points).toBe(8);
    expect(gamePointContext.draw_points).toBe(4);
  });

  it('normalizes invalid tie-break scoring overrides back to the tournament scale', () => {
    const context = swissTiebreakContext(
      tournament({
        format: 'swiss',
        tiebreakRules: { win_points: 0, draw_points: 2 },
      }),
      matches
    );
    expect(context.win_points).toBe(1);
    expect(context.draw_points).toBe(0.5);
    expect(context.rules.win_points).toBeUndefined();
    expect(context.rules.draw_points).toBe(0.5);
  });

  it('discards a win override that is incompatible with the implicit draw scale', () => {
    const context = swissTiebreakContext(
      tournament({ tiebreakRules: { win_points: 0.25 } }),
      matches
    );
    expect(context.win_points).toBe(1);
    expect(context.draw_points).toBe(0.5);

    const explicitDraw = swissTiebreakContext(
      tournament({ tiebreakRules: { win_points: 0.25, draw_points: 0.1 } }),
      matches
    );
    expect(explicitDraw.win_points).toBe(0.25);
    expect(explicitDraw.draw_points).toBe(0.1);
  });

  it('uses entered results rather than pre-generated round-robin rounds as the withdrawal horizon', () => {
    const futureMatch: Match = {
      ...matches[0],
      id: 'future',
      round: 9,
      status: 'scheduled',
      winnerId: null,
      participant1Score: null,
      participant2Score: null,
    };
    const context = swissTiebreakContext(
      tournament({ format: 'round-robin', rounds: undefined }),
      [...matches, futureMatch]
    );
    expect(context.pairing_scheme).toBe('round_robin');
    expect(context.standings_round).toBe(1);
    expect(context.scheduled_rounds).toBe(9);
  });

  it('applies configured team scoring scale to materialized match results', async () => {
    const table = await swissStandingsConfigured(
      [
        { id: 'p1', tournamentId: 't1', name: 'Team A', seed: 1 },
        { id: 'p2', tournamentId: 't1', name: 'Team B', seed: 2 },
      ],
      [
        {
          id: 'm1',
          tournamentId: 't1',
          round: 1,
          participant1Id: 'p1',
          participant2Id: 'p2',
          participant1Score: 3,
          participant2Score: 0,
          winnerId: 'p1',
          status: 'completed',
        },
      ],
      ['points'],
      undefined,
      'matchpoints',
      tournament({
        format: 'team-swiss',
        teamPoints: 'matchpoints',
        tiebreakRules: { win_points: 3, draw_points: 1 },
      })
    );
    expect(table.find((row) => row.player.name === 'Team A')?.points).toBe(3);
  });

  it('applies asymmetric custom draw points to both sides of a drawn match', async () => {
    const table = await swissStandingsConfigured(
      [
        { id: 'p1', tournamentId: 't1', name: 'Team A', seed: 1 },
        { id: 'p2', tournamentId: 't1', name: 'Team B', seed: 2 },
      ],
      [
        {
          id: 'm1',
          tournamentId: 't1',
          round: 1,
          participant1Id: 'p1',
          participant2Id: 'p2',
          participant1Score: 1,
          participant2Score: 1,
          winnerId: null,
          status: 'completed',
        },
      ],
      ['points'],
      undefined,
      'matchpoints',
      tournament({
        format: 'team-swiss',
        teamPoints: 'matchpoints',
        tiebreakRules: { win_points: 3, draw_points: 1 },
      })
    );
    expect(table.find((row) => row.player.name === 'Team A')?.points).toBe(1);
    expect(table.find((row) => row.player.name === 'Team B')?.points).toBe(1);
  });

  it('uses board count as the fallback game-points scale for incomplete aggregate input', async () => {
    const table = await swissStandingsConfigured(
      [
        { id: 'p1', tournamentId: 't1', name: 'Team A', seed: 1 },
        { id: 'p2', tournamentId: 't1', name: 'Team B', seed: 2 },
      ],
      [
        {
          id: 'm1',
          tournamentId: 't1',
          round: 1,
          participant1Id: 'p1',
          participant2Id: 'p2',
          participant1Score: null,
          participant2Score: null,
          winnerId: null,
          status: 'completed',
        },
      ],
      ['points'],
      undefined,
      'gamepoints',
      tournament({
        format: 'team-swiss',
        teamPoints: 'gamepoints',
        boardCount: 8,
      })
    );
    expect(table.find((row) => row.player.name === 'Team A')?.points).toBe(4);
    expect(table.find((row) => row.player.name === 'Team B')?.points).toBe(4);
  });

  it('passes FIDE withdrawal adjustment through the WASM standings path', async () => {
    const withdrawalParticipants: Participant[] = [
      { id: 'p1', tournamentId: 't1', name: 'Alice', seed: 1 },
      { id: 'p2', tournamentId: 't1', name: 'Bob', seed: 2 },
      {
        id: 'p3',
        tournamentId: 't1',
        name: 'Carol',
        seed: 3,
        active: false,
        withdrawnRound: 3,
      },
    ];
    const withdrawalMatches: Match[] = [
      {
        id: 'w1',
        tournamentId: 't1',
        round: 1,
        participant1Id: 'p1',
        participant2Id: 'p3',
        participant1Score: 0.5,
        participant2Score: 0.5,
        winnerId: null,
        status: 'completed',
      },
      {
        id: 'w2',
        tournamentId: 't1',
        round: 2,
        participant1Id: 'p2',
        participant2Id: 'p3',
        participant1Score: 0,
        participant2Score: 1,
        winnerId: 'p3',
        status: 'completed',
      },
      {
        id: 'w3',
        tournamentId: 't1',
        round: 3,
        participant1Id: 'p1',
        participant2Id: 'p2',
        participant1Score: 0.5,
        participant2Score: 0.5,
        winnerId: null,
        status: 'completed',
      },
    ];
    const table = await swissStandingsConfigured(
      withdrawalParticipants,
      withdrawalMatches,
      ['points', 'buchholz'],
      undefined,
      false,
      tournament({ rounds: 3 })
    );
    const alice = table.find((row) => row.player.name === 'Alice');
    const bob = table.find((row) => row.player.name === 'Bob');
    // Carol scored 1.5 before withdrawing. Her unplayed round-three zero-point
    // bye is evaluated as a draw for opponents, so she contributes 2.0 rather
    // than her literal 1.5. Bob's literal score is 0.5; Alice's resulting
    // Buchholz is 2.5 rather than the 2.0 produced without the adjustment.
    // Bob first appears in round two, so round one is also a zero-point
    // requested bye under the late-entrant rule. His own dummy opponent adds
    // his capped 0.5 score, making his Buchholz 2.0 + 1.0 + 0.5 = 3.5.
    expect(alice?.buchholz).toBeCloseTo(2.5);
    expect(bob?.buchholz).toBeCloseTo(3.5);
  });
});
