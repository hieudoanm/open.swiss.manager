import {
  resolveSwissSlot,
  swissSchedule,
  swissStandingsConfigured,
  type SwissFormat,
  normalizeTiebreakRules,
  type SwissScheduleOpts,
  type SwissSlot,
} from './swiss';
import type { Group, Match, Participant, Standing, Tournament } from '@/types';
import { db } from './db';
import {
  defaultTiebreakersForFormat,
  tiebreakersForFormat,
} from '@/lib/match-rules';

export const toSwissFormat = (f: Tournament['format']): SwissFormat =>
  ({
    'single-elimination': 'single_elimination',
    'double-elimination': 'double_elimination',
    'round-robin': 'round_robin',
    'team-round-robin': 'team_round_robin',
    swiss: 'swiss',
    'team-swiss': 'team_swiss',
    'group-stage': 'group_stage',
    'double-round-robin': 'double_round_robin',
  })[f] as SwissFormat;

/// Highest round whose matches are all completed/walkover — the Swiss
/// schedule emits up to current_round + 1.
const completedRounds = (matches: Match[]): number => {
  const byRound = new Map<number, Match[]>();
  for (const m of matches) {
    byRound.set(m.round, [...(byRound.get(m.round) ?? []), m]);
  }
  let current = 0;
  for (const [round, ms] of [...byRound.entries()].sort(
    (a, b) => a[0] - b[0]
  )) {
    const done = ms.every(
      (m) => m.status === 'completed' || m.status === 'walkover'
    );
    if (!done) break;
    current = round;
  }
  return current;
};

const defaultSwissRounds = (n: number): number =>
  Math.max(1, Math.ceil(Math.log2(Math.max(n, 2))));

export interface SyncResult {
  created: number;
  updated: number;
}

/// Regenerate the tournament's match structure from swiss-core and upsert
/// it into the db. Matches are keyed by (round, slotIndex); pending slots
/// stay null and carry their Slot JSON in slotW/slotB for later resolution.
/// Also upserts Group records for group-stage.
export const syncSchedule = async (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[]
): Promise<SyncResult> => {
  const format = toSwissFormat(tournament.format);
  const isSwiss = format === 'swiss' || format === 'team_swiss';
  const opts: SwissScheduleOpts = {
    rounds: isSwiss
      ? (tournament.rounds ?? defaultSwissRounds(participants.length))
      : 0,
    acceleration: tournament.acceleration ?? 'none',
    groups: tournament.groups ?? 4,
    third_place: tournament.thirdPlacePlayoff ?? false,
    legs: tournament.legs ?? (format === 'double_round_robin' ? 2 : 1),
    current_round: isSwiss ? completedRounds(matches) : 0,
    team_points: tournament.teamPoints ?? 'matchpoints',
    board_count: tournament.boardCount ?? null,
    tiebreak_rules: tournament.tiebreakRules
      ? normalizeTiebreakRules(tournament.tiebreakRules)
      : undefined,
  };
  const groupName = (gid: string) => groups.find((g) => g.id === gid)?.name;
  const sched = await swissSchedule(
    format,
    participants,
    matches,
    opts,
    groupName
  );

  // upsert groups from the plan (group-stage only)
  for (const gp of sched.groups) {
    const name = `Group ${gp.name}`;
    let group = groups.find((g) => g.name === name);
    if (!group) {
      group = await db.createGroup({
        id: crypto.randomUUID(),
        tournamentId: tournament.id,
        name,
        participantIds: [],
      });
      groups.push(group);
    }
    const memberIds = gp.members
      .map((i) => participants[i]?.id)
      .filter(Boolean) as string[];
    if (JSON.stringify(group.participantIds) !== JSON.stringify(memberIds)) {
      group = await db.updateGroup({ ...group, participantIds: memberIds });
      const gi = groups.findIndex((g) => g.id === group!.id);
      if (gi >= 0) groups[gi] = group;
    }
    // point members at the group
    for (const pid of memberIds) {
      const p = participants.find((x) => x.id === pid);
      if (p && p.groupId !== group.id) {
        await db.updateParticipant({ ...p, groupId: group.id });
        p.groupId = group.id;
      }
    }
  }

  let created = 0;
  let updated = 0;
  const byKey = new Map(
    matches.map((m) => [`${m.round}:${m.slotIndex ?? -1}`, m])
  );

  for (const pr of sched.rounds) {
    for (let i = 0; i < pr.pairs.length; i++) {
      const pair = pr.pairs[i];
      const key = `${pr.round}:${i}`;
      const wIdx = await resolveSwissSlot(
        pair.white,
        format,
        participants,
        matches,
        opts,
        groupName
      );
      const bIdx = pair.black
        ? await resolveSwissSlot(
            pair.black,
            format,
            participants,
            matches,
            opts,
            groupName
          )
        : null;
      const p1 = wIdx != null ? (participants[wIdx]?.id ?? null) : null;
      const p2 = bIdx != null ? (participants[bIdx]?.id ?? null) : null;
      const slotW = p1 ? undefined : JSON.stringify(pair.white);
      const slotB = p2 || pair.bye ? undefined : JSON.stringify(pair.black);

      // Bye pairs are completed immediately. Individual events normally use
      // 0/0.5/1 points, while team events may configure arbitrary match or
      // board points according to the tournament's scoring basis.
      const isByeWin = pair.bye && p1 != null;
      const isTeam = format === 'team_swiss' || format === 'team_round_robin';
      const byePoints = isTeam
        ? (tournament.teamByePoints ?? 2)
        : (tournament.byePoints ?? 1);
      const byeWinner = byePoints > 0 ? p1 : null;

      const existing = byKey.get(key);
      if (existing) {
        const changed =
          existing.participant1Id !== p1 ||
          existing.participant2Id !== (isByeWin ? null : p2) ||
          existing.slotW !== slotW ||
          existing.slotB !== slotB;
        if (changed && existing.status === 'scheduled' && !existing.manual) {
          await db.updateMatch({
            ...existing,
            participant1Id: p1,
            participant2Id: isByeWin ? null : p2,
            byeType: isByeWin ? 'pairing_allocated' : undefined,
            status: isByeWin ? 'completed' : existing.status,
            winnerId: isByeWin ? byeWinner : existing.winnerId,
            participant1Score: isByeWin
              ? byePoints
              : existing.participant1Score,
            participant2Score: isByeWin ? 0 : existing.participant2Score,
            slotIndex: i,
            slotW,
            slotB,
          });
          updated++;
        }
        continue;
      }

      // adopt a legacy match (pre-slotIndex) in the same round with the
      // same pairing instead of creating a duplicate
      const legacy = matches.find(
        (m) =>
          m.tournamentId === tournament.id &&
          m.round === pr.round &&
          m.slotIndex === undefined &&
          ((m.participant1Id === p1 &&
            m.participant2Id === (isByeWin ? null : p2)) ||
            (m.participant1Id === (isByeWin ? null : p2) &&
              m.participant2Id === p1))
      );
      if (legacy) {
        if (legacy.slotIndex === undefined || legacy.status === 'scheduled') {
          await db.updateMatch({
            ...legacy,
            slotIndex: i,
            slotW: legacy.slotW ?? slotW,
            slotB: legacy.slotB ?? slotB,
          });
          updated++;
        }
        continue;
      }

      const match: Match = {
        id: crypto.randomUUID(),
        tournamentId: tournament.id,
        round: pr.round,
        bracket: pr.bracket ?? undefined,
        participant1Id: p1,
        participant2Id: isByeWin ? null : p2,
        byeType: isByeWin ? 'pairing_allocated' : undefined,
        participant1Score: isByeWin ? byePoints : null,
        participant2Score: isByeWin ? 0 : null,
        winnerId: isByeWin ? byeWinner : null,
        status: isByeWin ? 'completed' : 'scheduled',
        slotIndex: i,
        slotW,
        slotB,
        isThirdPlaceMatch: pair.third_place || undefined,
      };
      await db.createMatch(match);
      matches.push(match);
      byKey.set(key, match);
      created++;
    }
  }
  return { created, updated };
};

/// After a match result is saved: resolve pending bracket slots, then
/// regenerate the schedule (Swiss emits the next round once the current one
/// completes). `matches` must already include the updated match.
export const resyncAfterResult = async (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[]
): Promise<void> => {
  await resolvePendingMatches(tournament, participants, matches, groups);
  await syncSchedule(tournament, participants, matches, groups);
};

/// swiss-core standings (points + Buchholz/S-B/avg tiebreaks) mapped onto
/// the app's Standing shape. position = swiss-core rank.
export const tournamentStandings = async (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[]
): Promise<Standing[]> => {
  const table = await swissStandingsConfigured(
    participants,
    matches,
    tiebreakersForFormat(
      tournament.format,
      tournament.tiebreakers?.length
        ? tournament.tiebreakers
        : defaultTiebreakersForFormat(tournament.format)
    ),
    (gid) => groups.find((g) => g.id === gid)?.name,
    tournament.format === 'team-swiss' ||
      tournament.format === 'team-round-robin'
      ? (tournament.teamPoints ?? 'matchpoints')
      : false,
    tournament
  );
  // swiss-core applies the complete arbiter-selected tie-break sequence.
  // wasm player.id is the 1-based index into `participants`.
  return table.map((s, index) => ({
    participantId: participants[s.player.id - 1]?.id ?? '',
    tournamentId: tournament.id,
    played: s.played,
    won: s.won,
    drawn: s.drawn,
    lost: s.lost,
    points: s.points,
    position: index + 1,
    buchholz: s.buchholz,
    sonnebornBerger: s.sonneborn_berger,
    averageScore: s.average,
    progress: s.progress,
    rankingDisposition: s.ranking_disposition ?? null,
  }));
};

/// Fill pending participant slots on scheduled matches whose feeders have
/// since completed. Returns number of matches updated.
export const resolvePendingMatches = async (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[]
): Promise<number> => {
  const format = toSwissFormat(tournament.format);
  const opts: SwissScheduleOpts = {
    rounds:
      tournament.format === 'swiss' || tournament.format === 'team-swiss'
        ? (tournament.rounds ?? defaultSwissRounds(participants.length))
        : 0,
    acceleration: tournament.acceleration ?? 'none',
    groups: tournament.groups ?? 4,
    third_place: tournament.thirdPlacePlayoff ?? false,
    legs: tournament.legs ?? (format === 'double_round_robin' ? 2 : 1),
    current_round: 0,
    team_points: tournament.teamPoints ?? 'matchpoints',
  };
  const groupName = (gid: string) => groups.find((g) => g.id === gid)?.name;
  let n = 0;
  for (const m of matches) {
    if (m.status !== 'scheduled') continue;
    let changed = false;
    const next = { ...m };
    for (const side of ['slotW', 'slotB'] as const) {
      const raw = m[side];
      if (!raw) continue;
      const slot = JSON.parse(raw) as SwissSlot;
      const idx = await resolveSwissSlot(
        slot,
        format,
        participants,
        matches,
        opts,
        groupName
      );
      if (idx != null) {
        const pid = participants[idx]?.id ?? null;
        if (side === 'slotW') {
          next.participant1Id = pid;
          next.slotW = undefined;
        } else {
          next.participant2Id = pid;
          next.slotB = undefined;
        }
        changed = true;
      }
    }
    if (changed) {
      await db.updateMatch(next);
      Object.assign(m, next);
      n++;
    }
  }
  return n;
};
