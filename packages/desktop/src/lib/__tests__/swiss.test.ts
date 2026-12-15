import {
  swissChessResultsXml,
  swissImportPlayers,
  swissPgn,
  swissReport,
  swissTournamentMeta,
  toWasmPlayers,
  swissTrf16,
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
