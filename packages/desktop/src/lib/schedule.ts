import {
  playersJson,
  resolveSwissSlot,
  swissSchedule,
  swissStandingsConfigured,
  swissTournamentMeta,
  scoringScaleForTournament,
  type SwissFormat,
  normalizeTiebreakRules,
  type SwissPairing,
  type SwissPlannedPair,
  type SwissSchedule,
  type SwissScheduleOpts,
  type SwissSlot,
} from './swiss';
import type { Group, Match, Participant, Standing, Tournament } from '@/types';
import { db } from './db';
import {
  exactEngineAvailable,
  exactEngineDetail,
  executeExactPairing,
  probeExternalPairing,
  type ExactPairingEngine,
  type PairingProbeResponse,
} from '@/lib/external-pairing';
import {
  loadPairingSettings,
  type PairingEnginePreference,
} from '@/lib/pairing-settings';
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

export interface SyncPairingInfo {
  requested: PairingEnginePreference;
  engine: 'builtin' | ExactPairingEngine;
  exact: boolean;
  warning?: string;
  path?: string;
}

export interface SyncResult {
  created: number;
  updated: number;
  pairing?: SyncPairingInfo;
}

const exactPairingError = (message: string): Error => new Error(message);

const exactPairingConfigurationError = (message: string): Error =>
  exactPairingError(
    `${message}. Configure the exact pairing engine in Settings or choose the built-in/automatic engine.`
  );

const validateExactCoverage = (
  pairings: SwissPairing[],
  participants: Participant[]
): void => {
  const expected = new Set(
    participants
      .map((participant, index) => ({ participant, id: index + 1 }))
      .filter(({ participant }) => participant.active ?? true)
      .map(({ id }) => id)
  );
  const seen = new Set<number>();
  for (const pairing of pairings) {
    for (const id of [pairing.white_id, pairing.black_id]) {
      if (id == null) continue;
      if (!expected.has(id)) {
        throw exactPairingError(
          `Exact pairing output included inactive or unknown player ${id}`
        );
      }
      if (seen.has(id)) {
        throw exactPairingError(
          `Exact pairing output paired player ${id} more than once`
        );
      }
      seen.add(id);
    }
  }
  const missing = [...expected].filter((id) => !seen.has(id));
  if (missing.length) {
    throw exactPairingError(
      `Exact pairing output omitted active player${missing.length === 1 ? '' : 's'} ${missing.join(', ')}`
    );
  }
};

const targetRoundIsLocked = (matches: Match[], round: number): boolean =>
  matches.some(
    (match) =>
      match.round === round &&
      (match.manual === true ||
        match.status === 'completed' ||
        match.status === 'walkover')
  );

const slotFromMatchSide = (
  participantId: string | null,
  rawSlot: string | undefined,
  participants: Participant[]
): SwissPlannedPair['white'] | null => {
  if (participantId) {
    const index = participants.findIndex(
      (participant) => participant.id === participantId
    );
    if (index >= 0) return { kind: 'player', index };
  }
  if (!rawSlot) return null;
  try {
    return JSON.parse(rawSlot) as SwissPlannedPair['white'];
  } catch {
    return null;
  }
};

/// Once a round has a played result or an arbiter manual override, its
/// published pairings must remain stable. swiss-core schedules are otherwise
/// regenerated deterministically from results, so copy the stored target-round
/// rows back into the planned round before the normal upsert pass. This is
/// especially important for exact external pairings: recomputing them after a
/// manual correction would otherwise duplicate or overwrite the correction.
const preserveLockedRound = (
  schedule: SwissSchedule,
  round: number,
  matches: Match[],
  participants: Participant[]
): SwissSchedule => {
  const locked = matches
    .filter((match) => match.round === round && match.slotIndex !== undefined)
    .sort((a, b) => (a.slotIndex ?? 0) - (b.slotIndex ?? 0));
  if (!locked.length) return schedule;
  return {
    ...schedule,
    rounds: schedule.rounds.map((planned) => {
      if (planned.round !== round) return planned;
      const length = Math.max(
        planned.pairs.length,
        ...locked.map((match) => (match.slotIndex ?? 0) + 1)
      );
      const pairs = Array.from(
        { length },
        (_, index) => planned.pairs[index]
      ) as Array<SwissPlannedPair | undefined>;
      for (const match of locked) {
        const white = slotFromMatchSide(
          match.participant1Id,
          match.slotW,
          participants
        );
        if (!white) continue;
        const black = slotFromMatchSide(
          match.participant2Id,
          match.slotB,
          participants
        );
        pairs[match.slotIndex ?? 0] = {
          white,
          black,
          bye: match.participant2Id == null,
        };
      }
      return {
        ...planned,
        pairs: pairs.filter((pair): pair is SwissPlannedPair => Boolean(pair)),
      };
    }),
  };
};

const replaceRoundWithExactPairings = (
  schedule: SwissSchedule,
  round: number,
  pairings: SwissPairing[]
): SwissSchedule => ({
  ...schedule,
  rounds: schedule.rounds.map((planned) => {
    if (planned.round !== round) return planned;
    return {
      ...planned,
      pairs: [...pairings]
        .sort((a, b) => Number(a.bye) - Number(b.bye))
        .flatMap((pairing) => {
          if (pairing.white_id == null) return [];
          return [
            {
              white: {
                kind: 'player' as const,
                index: pairing.white_id - 1,
              },
              black:
                pairing.black_id == null
                  ? null
                  : {
                      kind: 'player' as const,
                      index: pairing.black_id - 1,
                    },
              bye: pairing.bye,
            },
          ];
        }),
    };
  }),
});

const applyExactPairingEngine = async (
  schedule: SwissSchedule,
  tournament: Tournament,
  format: SwissFormat,
  participants: Participant[],
  matches: Match[],
  targetRound: number,
  groupName?: (groupId: string) => string | undefined,
  preloadedProbe?: PairingProbeResponse
): Promise<{ schedule: SwissSchedule; pairing?: SyncPairingInfo }> => {
  const settings = loadPairingSettings();
  if (settings.engine === 'builtin' || format !== 'swiss') {
    if (format === 'team_swiss' && settings.engine !== 'builtin') {
      return {
        schedule,
        pairing: {
          requested: settings.engine,
          engine: 'builtin',
          exact: false,
          warning:
            'Exact FIDE Dutch engines pair individual Swiss tournaments only; this team Swiss event uses the built-in team pairing engine.',
        },
      };
    }
    return {
      schedule,
      pairing:
        format === 'swiss'
          ? {
              requested: settings.engine,
              engine: 'builtin',
              exact: false,
            }
          : undefined,
    };
  }
  if (!schedule.rounds.some((planned) => planned.round === targetRound)) {
    return { schedule };
  }
  if (targetRoundIsLocked(matches, targetRound)) {
    return {
      schedule: preserveLockedRound(
        schedule,
        targetRound,
        matches,
        participants
      ),
    };
  }

  const probe = preloadedProbe ?? (await probeExternalPairing(settings));
  const explicit = settings.engine === 'bbp' || settings.engine === 'javafo';
  let selected: ExactPairingEngine | null = null;
  if (explicit) {
    const requestedExact: ExactPairingEngine =
      settings.engine === 'bbp' ? 'bbp' : 'javafo';
    if (!exactEngineAvailable(probe, requestedExact)) {
      throw exactPairingConfigurationError(
        exactEngineDetail(probe, requestedExact)
      );
    }
    selected = requestedExact;
  } else {
    selected = probe.autoEngine ?? null;
  }

  if (!selected) {
    return {
      schedule,
      pairing: {
        requested: settings.engine,
        engine: 'builtin',
        exact: false,
        warning: probe.autoDetail,
      },
    };
  }

  const playerJson = playersJson(
    participants,
    matches,
    groupName,
    false,
    scoringScaleForTournament(tournament)
  );
  const unavailableIds = participants
    .map((participant, index) => ({ participant, id: index + 1 }))
    .filter(({ participant }) => !(participant.active ?? true))
    .map(({ id }) => id);
  try {
    const exact = await executeExactPairing({
      engine: selected,
      settings,
      metaJson: JSON.stringify(swissTournamentMeta(tournament, format)),
      playerJson,
      targetRound,
      unavailableIds,
    });
    validateExactCoverage(exact.pairings, participants);
    return {
      schedule: replaceRoundWithExactPairings(
        schedule,
        targetRound,
        exact.pairings
      ),
      pairing: {
        requested: settings.engine,
        engine: exact.engine,
        exact: true,
        path: exact.path,
      },
    };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (explicit) {
      throw exactPairingError(
        `${selected} could not pair round ${targetRound}: ${message}`
      );
    }
    return {
      schedule,
      pairing: {
        requested: settings.engine,
        engine: 'builtin',
        exact: false,
        warning: `${selected} could not pair round ${targetRound}; the built-in Dutch-style approximation was used instead. ${message}`,
      },
    };
  }
};

export interface SchedulePlan {
  schedule: SwissSchedule;
  opts: SwissScheduleOpts;
  targetRound: number;
  pairing?: SyncPairingInfo;
  format: SwissFormat;
  isSwiss: boolean;
  /// Conservative snapshot of the state used to calculate the plan. Exact
  /// pairings are immutable engine input, so a stale preview must never be
  /// published after another window or operation changes the tournament.
  stateFingerprint: string;
}

const scheduleStateFingerprint = (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[]
): string =>
  JSON.stringify({
    tournament,
    participants,
    matches,
    groups,
  });

const planSchedule = async (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[],
  useExactPairing = true,
  preloadedProbe?: PairingProbeResponse
): Promise<SchedulePlan> => {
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
  const builtinSchedule = await swissSchedule(
    format,
    participants,
    matches,
    opts,
    groupName
  );
  const targetRound = isSwiss
    ? Math.min((opts.current_round ?? 0) + 1, Math.max(1, opts.rounds ?? 1))
    : 0;
  const exactSchedule = useExactPairing
    ? await applyExactPairingEngine(
        builtinSchedule,
        tournament,
        format,
        participants,
        matches,
        targetRound,
        groupName,
        preloadedProbe
      )
    : { schedule: builtinSchedule, pairing: undefined };
  return {
    schedule: exactSchedule.schedule,
    opts,
    targetRound,
    pairing: exactSchedule.pairing,
    format,
    isSwiss,
    stateFingerprint: scheduleStateFingerprint(
      tournament,
      participants,
      matches,
      groups
    ),
  };
};

export interface PairingPreviewRow {
  board: number;
  whiteParticipantId: string | null;
  blackParticipantId: string | null;
  bye: boolean;
}

export interface PairingPreview {
  round: number;
  rows: PairingPreviewRow[];
  pairing?: SyncPairingInfo;
  /// Read-only planning snapshot consumed only if the arbiter publishes this
  /// exact preview. It avoids invoking an external engine a second time.
  plan: SchedulePlan;
}

/// Calculate the next individual Swiss round without writing any matches.
/// The same planning path is used by the committing sync, so exact-engine
/// validation/fallback behavior in the preview is the behavior the arbiter
/// will get when publishing. This is intentionally read-only: group upserts,
/// match upserts, bye result creation, and tournament status changes happen
/// only after confirmation.
export const previewSwissPairings = async (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[]
): Promise<PairingPreview> => {
  const plan = await planSchedule(tournament, participants, matches, groups);
  if (plan.format !== 'swiss') {
    throw new Error(
      'Pairing preview is available for individual Swiss tournaments'
    );
  }
  const groupName = (gid: string) => groups.find((g) => g.id === gid)?.name;
  const planned = plan.schedule.rounds.find(
    (round) => round.round === plan.targetRound
  );
  const rows: PairingPreviewRow[] = [];
  for (const [index, pair] of (planned?.pairs ?? []).entries()) {
    const whiteIndex = await resolveSwissSlot(
      pair.white,
      plan.format,
      participants,
      matches,
      plan.opts,
      groupName
    );
    const blackIndex = pair.black
      ? await resolveSwissSlot(
          pair.black,
          plan.format,
          participants,
          matches,
          plan.opts,
          groupName
        )
      : null;
    rows.push({
      board: index + 1,
      whiteParticipantId:
        whiteIndex != null ? (participants[whiteIndex]?.id ?? null) : null,
      blackParticipantId:
        blackIndex != null ? (participants[blackIndex]?.id ?? null) : null,
      bye: pair.bye,
    });
  }
  return {
    round: plan.targetRound,
    rows,
    pairing: plan.pairing,
    plan,
  };
};

/// Regenerate the tournament's match structure from swiss-core and upsert
/// it into the db. Matches are keyed by (round, slotIndex); pending slots
/// stay null and carry their Slot JSON in slotW/slotB for later resolution.
/// Also upserts Group records for group-stage.
export const syncSchedule = async (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[],
  preplanned?: SchedulePlan
): Promise<SyncResult> => {
  // Exact external pairings are published explicitly. Once the current round
  // is complete, an ordinary result-entry sync must not invoke the engine and
  // immediately commit the next round; PairingsView instead offers a read-only
  // preview and passes that preview back through `preplanned` on confirmation.
  // Built-in-only operation keeps the historical automatic advancement.
  let preloadedProbe: PairingProbeResponse | undefined;
  let holdNextRoundForPreview = false;
  let inferredTargetRound = 0;
  if (!preplanned && tournament.format === 'swiss') {
    const settings = loadPairingSettings();
    const totalRounds = Math.max(
      1,
      tournament.rounds ?? defaultSwissRounds(participants.length)
    );
    inferredTargetRound = Math.min(completedRounds(matches) + 1, totalRounds);
    const targetRoundExists = matches.some(
      (match) =>
        match.tournamentId === tournament.id &&
        match.round === inferredTargetRound
    );
    if (
      settings.engine !== 'builtin' &&
      inferredTargetRound > 1 &&
      !targetRoundExists
    ) {
      preloadedProbe = await probeExternalPairing(settings);
      holdNextRoundForPreview =
        settings.engine === 'bbp' ||
        settings.engine === 'javafo' ||
        Boolean(preloadedProbe.autoEngine);
    }
  }

  if (
    preplanned &&
    preplanned.stateFingerprint !==
      scheduleStateFingerprint(tournament, participants, matches, groups)
  ) {
    throw new Error(
      'The pairing preview is stale because tournament, participant, or match data changed; calculate and review the pairings again before publishing'
    );
  }
  const plan =
    preplanned ??
    (await planSchedule(
      tournament,
      participants,
      matches,
      groups,
      !holdNextRoundForPreview,
      preloadedProbe
    ));
  const { format, isSwiss, opts } = plan;
  const groupName = (gid: string) => groups.find((g) => g.id === gid)?.name;
  const sched = holdNextRoundForPreview
    ? {
        ...plan.schedule,
        rounds: plan.schedule.rounds.filter(
          (round) => round.round !== inferredTargetRound
        ),
      }
    : plan.schedule;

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
  return { created, updated, pairing: plan.pairing };
};

/// After a match result is saved: resolve pending bracket slots, then
/// regenerate the schedule (Swiss emits the next round once the current one
/// completes). `matches` must already include the updated match.
export const resyncAfterResult = async (
  tournament: Tournament,
  participants: Participant[],
  matches: Match[],
  groups: Group[]
): Promise<SyncResult> => {
  await resolvePendingMatches(tournament, participants, matches, groups);
  return syncSchedule(tournament, participants, matches, groups);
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
