import type { Match } from '@/types';

export interface TableAssignment {
  matchId: string;
  table: number;
}

export interface TableConflictReport {
  /** Table numbers assigned to more than one match in the same round. */
  duplicates: Array<{ table: number; matchIds: string[] }>;
  /** Assigned table numbers outside the configured venue capacity. */
  outOfRange: Array<{ matchId: string; table: number }>;
  /** Round matches without any table assignment. */
  unassigned: string[];
  /** Participants appearing in more than one match of the round. */
  doubleBooked: Array<{ participantId: string; matchIds: string[] }>;
}

const orderedRoundMatches = (matches: Match[], round: number): Match[] =>
  matches
    .filter((match) => match.round === round)
    .sort(
      (a, b) =>
        (a.slotIndex ?? Number.MAX_SAFE_INTEGER) -
          (b.slotIndex ?? Number.MAX_SAFE_INTEGER) || a.id.localeCompare(b.id)
    );

/** Detect duplicate table numbers, over-capacity assignments, missing
 * assignments, and participant double-booking within one round. The check is
 * purely computational so the same report can drive pairings-board warnings,
 * the projector display, and printouts. */
export const tableConflicts = (
  matches: Match[],
  round: number,
  tableCount?: number
): TableConflictReport => {
  const roundMatches = orderedRoundMatches(matches, round);
  const byTable = new Map<number, string[]>();
  const outOfRange: TableConflictReport['outOfRange'] = [];
  const unassigned: string[] = [];
  for (const match of roundMatches) {
    if (match.table == null) {
      unassigned.push(match.id);
      continue;
    }
    const ids = byTable.get(match.table) ?? [];
    ids.push(match.id);
    byTable.set(match.table, ids);
    if (tableCount != null && (match.table < 1 || match.table > tableCount)) {
      outOfRange.push({ matchId: match.id, table: match.table });
    }
  }
  const duplicates = [...byTable.entries()]
    .filter(([, ids]) => ids.length > 1)
    .map(([table, matchIds]) => ({ table, matchIds }))
    .sort((a, b) => a.table - b.table);

  const byParticipant = new Map<string, string[]>();
  for (const match of roundMatches) {
    for (const participantId of [match.participant1Id, match.participant2Id]) {
      if (!participantId) continue;
      const ids = byParticipant.get(participantId) ?? [];
      ids.push(match.id);
      byParticipant.set(participantId, ids);
    }
  }
  const doubleBooked = [...byParticipant.entries()]
    .filter(([, ids]) => ids.length > 1)
    .map(([participantId, matchIds]) => ({ participantId, matchIds }));

  return { duplicates, outOfRange, unassigned, doubleBooked };
};

/** Assign consecutive table numbers to the round matches that do not have one
 * yet, in pairing-board order. Existing assignments are never overwritten and
 * their table numbers are skipped, so manual corrections survive a later
 * automatic pass. Returns only the new assignments; unchanged matches are not
 * included. */
export const autoAssignTables = (
  matches: Match[],
  round: number,
  options: { startTable?: number; tableCount?: number } = {}
): TableAssignment[] => {
  const start = Math.max(1, Math.floor(options.startTable ?? 1));
  const roundMatches = orderedRoundMatches(matches, round);
  const used = new Set(
    roundMatches
      .map((match) => match.table)
      .filter((table): table is number => table != null)
  );
  const assignments: TableAssignment[] = [];
  let candidate = start;
  for (const match of roundMatches) {
    if (match.table != null) continue;
    while (used.has(candidate)) candidate += 1;
    // Over-capacity assignments are still produced: the conflict report
    // surfaces them explicitly rather than silently leaving boards unassigned.
    assignments.push({ matchId: match.id, table: candidate });
    used.add(candidate);
    candidate += 1;
  }
  return assignments;
};

/** Projector/board-display ordering: assigned tables first in numeric order,
 * then unassigned boards in pairing order. */
export const displayOrder = (matches: Match[], round: number): Match[] =>
  orderedRoundMatches(matches, round).sort((a, b) => {
    if (a.table != null && b.table != null) return a.table - b.table;
    if (a.table != null) return -1;
    if (b.table != null) return 1;
    return 0;
  });
