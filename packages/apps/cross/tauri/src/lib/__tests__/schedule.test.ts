import { clearAll, db } from '@/lib/db';
import {
  resolvePendingMatches,
  syncSchedule,
  toSwissFormat,
  tournamentStandings,
} from '@/lib/schedule';
import type { Group, Match, Participant, Tournament } from '@/types';

const tournament = (format: Tournament['format']): Tournament => ({
  id: 't1',
  name: 'Cup',
  description: '',
  format,
  status: 'in-progress',
  maxParticipants: 16,
  createdAt: 1,
  updatedAt: 1,
});

const players = (n: number): Participant[] =>
  Array.from({ length: n }, (_, i) => ({
    id: `p${i + 1}`,
    tournamentId: 't1',
    name: `Player ${i + 1}`,
    seed: i + 1,
  }));

const completed = (m: Match, p1: number, p2: number): Match => ({
  ...m,
  participant1Score: p1,
  participant2Score: p2,
  winnerId: p1 > p2 ? m.participant1Id : p1 < p2 ? m.participant2Id : null,
  status: 'completed',
});

describe('toSwissFormat', () => {
  it.each([
    ['single-elimination', 'single_elimination'],
    ['double-elimination', 'double_elimination'],
    ['round-robin', 'round_robin'],
    ['team-round-robin', 'team_round_robin'],
    ['swiss', 'swiss'],
    ['team-swiss', 'team_swiss'],
    ['group-stage', 'group_stage'],
    ['double-round-robin', 'double_round_robin'],
  ] as const)('maps %s', (app, core) => {
    expect(toSwissFormat(app)).toBe(core);
  });
});

describe('syncSchedule', () => {
  beforeEach(async () => {
    await clearAll();
  });

  it('creates round-robin matches for every pairing', async () => {
    const t = tournament('round-robin');
    const ps = players(4);
    const groups: Group[] = [];
    const res = await syncSchedule(t, ps, [], groups);
    expect(res.created).toBeGreaterThan(0);
    const matches = await db.getMatches('t1');
    expect(matches.length).toBe(res.created);
    expect(new Set(matches.map((m) => m.round)).size).toBe(3);
    expect(matches.every((m) => m.slotIndex !== undefined)).toBe(true);
    expect(
      new Set(matches.flatMap((m) => [m.participant1Id, m.participant2Id])).size
    ).toBe(4);
  });

  it('creates a single-elimination bracket and resolves winners', async () => {
    const t = tournament('single-elimination');
    const ps = players(4);
    const groups: Group[] = [];
    await syncSchedule(t, ps, [], groups);
    let matches = await db.getMatches('t1');
    expect(matches.filter((m) => m.round === 1)).toHaveLength(2);
    // round 2 exists with pending slots
    expect(matches.some((m) => m.round === 2)).toBe(true);

    // complete round 1: p1 beats p2, p3 beats p4
    const r1 = matches.filter((m) => m.round === 1);
    const done = r1.map((m, i) =>
      completed(m, i === 0 ? 2 : 0, i === 0 ? 0 : 2)
    );
    for (const m of done) await db.updateMatch(m);
    matches = await db.getMatches('t1');

    await resolvePendingMatches(t, ps, matches, groups);
    await syncSchedule(t, ps, matches, groups);
    matches = await db.getMatches('t1');
    const final = matches.find((m) => m.round === 2);
    expect(final?.participant1Id).not.toBeNull();
    expect(final?.participant2Id).not.toBeNull();
  });

  it('creates and links group-stage groups and members', async () => {
    const t = { ...tournament('group-stage'), groups: 2 };
    const ps = players(4);
    const groups: Group[] = [];
    await syncSchedule(t, ps, [], groups);

    expect(groups).toHaveLength(2);
    expect(groups[0].participantIds.length).toBeGreaterThan(0);
    expect(groups[1].participantIds.length).toBeGreaterThan(0);
    expect(ps.every((p) => p.groupId)).toBe(true);
    const matches = await db.getMatches('t1');
    expect(matches.length).toBeGreaterThan(0);
    expect(matches.some((m) => m.round > 1)).toBe(true);
  });

  it('does not pair withdrawn participants in Swiss events', async () => {
    const t = tournament('swiss');
    const ps = players(4).map((p, i) =>
      i === 3 ? { ...p, active: false, withdrawnRound: 1 } : p
    );
    const groups: Group[] = [];
    await syncSchedule(t, ps, [], groups);
    const matches = await db.getMatches('t1');
    expect(
      matches.flatMap((m) => [m.participant1Id, m.participant2Id])
    ).not.toContain('p4');
  });

  it('uses Baku acceleration for the first Swiss round when configured', async () => {
    const t = {
      ...tournament('swiss'),
      acceleration: 'baku' as const,
      rounds: 9,
    };
    const ps = players(8);
    const groups: Group[] = [];
    await syncSchedule(t, ps, [], groups);
    const matches = await db.getMatches('t1');
    const firstRound = matches.filter((m) => m.round === 1);
    const pairIds = firstRound
      .map((m) => [m.participant1Id, m.participant2Id].sort().join('-'))
      .sort();
    expect(pairIds).toEqual(['p1-p3', 'p2-p4', 'p5-p7', 'p6-p8']);
  });

  it('emits the next swiss round only after the current one completes', async () => {
    const t = tournament('swiss');
    const ps = players(4);
    const groups: Group[] = [];
    await syncSchedule(t, ps, [], groups);
    let matches = await db.getMatches('t1');
    const r1 = matches.filter((m) => m.round === 1);
    expect(r1).toHaveLength(2);

    for (const m of r1) await db.updateMatch(completed(m, 1, 0));
    matches = await db.getMatches('t1');
    await syncSchedule(t, ps, matches, groups);
    const all = await db.getMatches('t1');
    expect(all.filter((m) => m.round === 2)).toHaveLength(2);
  });

  it('uses configured individual bye points for automatic byes', async () => {
    const t = { ...tournament('swiss'), byePoints: 0.5 };
    const ps = players(3);
    const groups: Group[] = [];
    await syncSchedule(t, ps, [], groups);
    const matches = await db.getMatches('t1');
    const bye = matches.find((m) => m.participant2Id == null);
    expect(bye).toMatchObject({
      participant1Score: 0.5,
      participant2Score: 0,
      status: 'completed',
    });
  });

  it('uses configured team bye points for automatic team byes', async () => {
    const t = {
      ...tournament('team-swiss'),
      teamByePoints: 3.5,
      rounds: 1,
    };
    const ps = players(3);
    const groups: Group[] = [];
    await syncSchedule(t, ps, [], groups);
    const matches = await db.getMatches('t1');
    const bye = matches.find((m) => m.participant2Id == null);
    expect(bye).toMatchObject({
      participant1Score: 3.5,
      participant2Score: 0,
      status: 'completed',
    });
  });
});

describe('tournamentStandings', () => {
  beforeEach(async () => {
    await clearAll();
  });

  it('returns ranked standings from swiss-core', async () => {
    const t = tournament('swiss');
    const ps = players(4);
    const groups: Group[] = [];
    await syncSchedule(t, ps, [], groups);
    const initial = await db.getMatches('t1');
    for (const m of initial.filter((x) => x.round === 1)) {
      await db.updateMatch(completed(m, 1, 0));
    }
    const matches = await db.getMatches('t1');
    const standings = await tournamentStandings(t, ps, matches, groups);
    expect(standings).toHaveLength(4);
    expect(standings.some((s) => s.points === 1)).toBe(true);
    expect(new Set(standings.map((s) => s.position)).size).toBe(4);
  });

  it('uses match points or aggregate game points for team standings', async () => {
    const ps = players(2);
    const groups: Group[] = [];
    const teamMatch: Match = {
      id: 'tm1',
      tournamentId: 't1',
      round: 1,
      participant1Id: 'p1',
      participant2Id: 'p2',
      participant1Score: 2.5,
      participant2Score: 1.5,
      winnerId: 'p1',
      status: 'completed',
    };

    const matchPointStandings = await tournamentStandings(
      tournament('team-swiss'),
      ps,
      [teamMatch],
      groups
    );
    expect(
      matchPointStandings.find((s) => s.participantId === 'p1')?.points
    ).toBe(2);

    const gamePointStandings = await tournamentStandings(
      { ...tournament('team-swiss'), teamPoints: 'gamepoints' },
      ps,
      [teamMatch],
      groups
    );
    expect(
      gamePointStandings.find((s) => s.participantId === 'p1')?.points
    ).toBe(2.5);
    expect(
      gamePointStandings.find((s) => s.participantId === 'p2')?.points
    ).toBe(1.5);
  });
});
