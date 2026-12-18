import { autoAssignTables, displayOrder, tableConflicts } from '@/lib/venue';
import type { Match } from '@/types';

const match = (
  id: string,
  round: number,
  slotIndex?: number,
  table?: number,
  p1 = `w${id}`,
  p2 = `b${id}`
): Match => ({
  id,
  tournamentId: 't',
  round,
  participant1Id: p1,
  participant2Id: p2,
  participant1Score: null,
  participant2Score: null,
  winnerId: null,
  status: 'scheduled',
  slotIndex,
  table,
});

describe('venue table assignment', () => {
  it('assigns consecutive tables in pairing-board order without overwriting manual assignments', () => {
    const matches = [
      match('m3', 1, 2),
      match('m1', 1, 0, 5),
      match('m2', 1, 1),
    ];
    const assignments = autoAssignTables(matches, 1, { startTable: 1 });
    // m1 keeps manual table 5; m2/m3 receive 1 and 2 in board order.
    expect(assignments).toEqual([
      { matchId: 'm2', table: 1 },
      { matchId: 'm3', table: 2 },
    ]);
  });

  it('skips table numbers already occupied by manual assignments', () => {
    const matches = [
      match('m1', 1, 0, 1),
      match('m2', 1, 1),
      match('m3', 1, 2),
    ];
    const assignments = autoAssignTables(matches, 1, { startTable: 1 });
    expect(assignments).toEqual([
      { matchId: 'm2', table: 2 },
      { matchId: 'm3', table: 3 },
    ]);
  });

  it('honours a configurable starting table for multi-section venues', () => {
    const matches = [match('m1', 2, 0), match('m2', 2, 1)];
    expect(autoAssignTables(matches, 2, { startTable: 21 })).toEqual([
      { matchId: 'm1', table: 21 },
      { matchId: 'm2', table: 22 },
    ]);
  });

  it('reports duplicate, out-of-range, unassigned, and double-booked rows', () => {
    const matches = [
      match('m1', 1, 0, 1),
      match('m2', 1, 1, 1),
      match('m3', 1, 2, 99),
      match('m4', 1, 3),
      match('m5', 1, 4, 3, 'shared', 'x'),
      match('m6', 1, 5, 4, 'shared', 'y'),
    ];
    const report = tableConflicts(matches, 1, 50);
    expect(report.duplicates).toEqual([{ table: 1, matchIds: ['m1', 'm2'] }]);
    expect(report.outOfRange).toEqual([{ matchId: 'm3', table: 99 }]);
    expect(report.unassigned).toEqual(['m4']);
    expect(report.doubleBooked).toEqual([
      { participantId: 'shared', matchIds: ['m5', 'm6'] },
    ]);
  });

  it('orders the projector display by table number with unassigned boards last', () => {
    const matches = [
      match('m1', 1, 0),
      match('m2', 1, 1, 7),
      match('m3', 1, 2, 3),
    ];
    expect(displayOrder(matches, 1).map((m) => m.id)).toEqual([
      'm3',
      'm2',
      'm1',
    ]);
  });

  it('ignores matches from other rounds entirely', () => {
    const matches = [match('m1', 1, 0, 1), match('m2', 2, 0, 1)];
    const report = tableConflicts(matches, 1);
    expect(report.duplicates).toEqual([]);
    expect(autoAssignTables(matches, 2, {})).toEqual([]);
  });
});
