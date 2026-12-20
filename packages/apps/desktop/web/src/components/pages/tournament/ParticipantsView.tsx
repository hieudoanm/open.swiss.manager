import type { FC } from 'react';
import { Fragment, useEffect, useMemo, useRef, useState } from 'react';
import { useData } from '@/providers/DataProvider';
import { importParticipantsFromCSV, readFileAsText } from '@/lib/import';
import { useI18n } from '@/lib/i18n';
import { swissImportPlayers, swissValidateTeamRoster } from '@/lib/swiss';
import {
  bestRatingEntryForIdentity,
  getRatingEntryCount,
  getRatingLists,
  importRatingListFile,
  queryRatingEntries,
  planParticipantsRatingRefresh,
  ratingEntryParticipantPatch,
  ratingEntryToParticipant,
  setRatingListOrder,
  subscribeRatingLibraryChanges,
} from '@/lib/rating-library';
import type { RatingParticipantRefreshRow } from '@/lib/rating-library';
import type {
  Participant,
  RatingLibraryEntry,
  RatingList,
  TeamPlayer,
} from '@/types';
import { ratingNameKey } from '@/lib/rating-index';
import { teamRoster, withTeamRoster } from '@/lib/team-model';
import { RatingLibraryManager } from './RatingLibraryManager';
import { RatingRefreshPreviewModal } from './RatingRefreshPreviewModal';
import { TeamRosterEditor } from './TeamRosterEditor';

interface ParticipantsViewProps {
  tournament: ReturnType<typeof useData>['tournaments'][number];
  participants: ReturnType<typeof useData>['participants'];
  matches?: ReturnType<typeof useData>['matches'];
}

interface ParticipantDraft {
  name: string;
  rating: string;
  title: string;
  fideId: string;
  federation: string;
  sex: string;
  birthDate: string;
  club: string;
  nationalId: string;
  chessResultsUid: string;
  familyName: string;
  givenName: string;
  shortName: string;
  nationalRating: string;
  kFactor: string;
  playerType: string;
  clubNumber: string;
  clubName: string;
  region: string;
  boardNumber: string;
  teamNumber: string;
  rankCorrection: string;
  additionalPoints: string;
  pairingOrder: string;
  playerStatus: string;
  source: string;
}

const draftFromParticipant = (
  participant: ReturnType<typeof useData>['participants'][number]
): ParticipantDraft => ({
  name: participant.name,
  rating: participant.rating?.toString() ?? '',
  title: participant.title ?? '',
  fideId: participant.fideId?.toString() ?? '',
  federation: participant.federation ?? '',
  sex: participant.sex ?? '',
  birthDate: participant.birthDate ?? '',
  club: participant.club ?? '',
  nationalId: participant.nationalId ?? '',
  chessResultsUid: participant.chessResultsUid?.toString() ?? '',
  familyName: participant.familyName ?? '',
  givenName: participant.givenName ?? '',
  shortName: participant.shortName ?? '',
  nationalRating: participant.nationalRating?.toString() ?? '',
  kFactor: participant.kFactor?.toString() ?? '',
  playerType: participant.playerType ?? '',
  clubNumber: participant.clubNumber ?? '',
  clubName: participant.clubName ?? '',
  region: participant.region ?? '',
  boardNumber: participant.boardNumber?.toString() ?? '',
  teamNumber: participant.teamNumber?.toString() ?? '',
  rankCorrection: participant.rankCorrection?.toString() ?? '',
  additionalPoints: participant.additionalPoints?.toString() ?? '',
  pairingOrder: participant.pairingOrder?.toString() ?? '',
  playerStatus: participant.playerStatus ?? '',
  source: participant.source ?? '',
});

const optionalNumber = (value: string): number | undefined => {
  const parsed = Number.parseInt(value, 10);
  return value.trim() && Number.isFinite(parsed) && parsed >= 0
    ? parsed
    : undefined;
};

const optionalDecimal = (value: string): number | undefined => {
  const parsed = Number(value);
  return value.trim() && Number.isFinite(parsed) ? parsed : undefined;
};

const optionalText = (value: string): string | undefined =>
  value.trim() || undefined;

const parseDateParts = (
  input?: string
): { year: number; month: number; day: number } | undefined => {
  if (!input) return undefined;
  const [year = '', month = '1', day = '1'] = input
    .trim()
    .replace(/[/.]+/g, '-')
    .split('-');
  const parsed = {
    year: Number(year),
    month: Number(month),
    day: Number(day),
  };
  return Number.isFinite(parsed.year) && parsed.year > 0 ? parsed : undefined;
};

const inferPlayerType = (
  birthDate: string | undefined,
  cutoffDate: string | undefined,
  ageGroups: string[] | undefined
): string | undefined => {
  const birth = parseDateParts(birthDate);
  const cutoff = parseDateParts(cutoffDate);
  if (!birth || !cutoff || !ageGroups?.length) return undefined;
  let age = cutoff.year - birth.year;
  if (
    cutoff.month < birth.month ||
    (cutoff.month === birth.month && cutoff.day < birth.day)
  ) {
    age -= 1;
  }
  for (const group of ageGroups) {
    const label = group.trim();
    const match = /^([US])(\d+)$/i.exec(label);
    if (!match) continue;
    const limit = Number(match[2]);
    if (match[1].toUpperCase() === 'U' && age <= limit) return label;
    if (match[1].toUpperCase() === 'S' && age >= limit) return label;
  }
  return undefined;
};

const withInferredPlayerType = <
  T extends {
    birthDate?: string;
    playerType?: string;
  },
>(
  participant: T,
  tournament: { cutoffDate?: string; ageGroups?: string[] }
): T => ({
  ...participant,
  playerType:
    participant.playerType ??
    inferPlayerType(
      participant.birthDate,
      tournament.cutoffDate,
      tournament.ageGroups
    ),
});

export const ParticipantsView: FC<ParticipantsViewProps> = ({
  tournament,
  participants,
  matches = [],
}) => {
  const { t } = useI18n();
  const {
    createTournament,
    createParticipant,
    createParticipants,
    updateParticipant,
    updateParticipants,
    deleteParticipant,
  } = useData();
  const csvInputRef = useRef<HTMLInputElement>(null);
  const ratingInputRef = useRef<HTMLInputElement>(null);
  const ratingLibraryInputRef = useRef<HTMLInputElement>(null);

  const [newName, setNewName] = useState('');
  const [batchText, setBatchText] = useState('');
  const [showBatch, setShowBatch] = useState(false);
  const [showSplit, setShowSplit] = useState(false);
  const [splitCount, setSplitCount] = useState(2);
  const [splitMethod, setSplitMethod] = useState<'sequential' | 'snake'>(
    'sequential'
  );
  const [splitting, setSplitting] = useState(false);
  const [splitMessage, setSplitMessage] = useState('');
  const [rosterEditingId, setRosterEditingId] = useState<string | null>(null);
  const [rosterDraft, setRosterDraft] = useState<TeamPlayer[]>([]);
  const [rosterErrors, setRosterErrors] = useState<string[]>([]);
  const [rosterSaving, setRosterSaving] = useState(false);
  const [detailsEditingId, setDetailsEditingId] = useState<string | null>(null);
  const [detailsDraft, setDetailsDraft] = useState<ParticipantDraft | null>(
    null
  );
  const [showRatingLibrary, setShowRatingLibrary] = useState(false);
  const [ratingResults, setRatingResults] = useState<RatingLibraryEntry[]>([]);
  const [ratingLists, setRatingLists] = useState<RatingList[]>([]);
  const [ratingEntryCount, setRatingEntryCount] = useState(0);
  const [ratingSearching, setRatingSearching] = useState(false);
  const [ratingImporting, setRatingImporting] = useState(false);
  const [ratingRefreshing, setRatingRefreshing] = useState(false);
  const [ratingImportProgress, setRatingImportProgress] = useState<{
    bytesRead: number;
    totalBytes: number;
    playersImported: number;
  } | null>(null);
  const ratingImportControllerRef = useRef<AbortController | null>(null);
  const [ratingQuery, setRatingQuery] = useState('');
  const [ratingMin, setRatingMin] = useState('');
  const [ratingMax, setRatingMax] = useState('');
  const [ratingFederation, setRatingFederation] = useState('');
  const [ratingNotice, setRatingNotice] = useState('');
  const [ratingRefreshRows, setRatingRefreshRows] = useState<
    RatingParticipantRefreshRow<Participant>[] | null
  >(null);
  const [ratingRefreshOverwrite, setRatingRefreshOverwrite] = useState(false);
  const [ratingRefreshApplying, setRatingRefreshApplying] = useState(false);
  const [ratingRefreshReplanning, setRatingRefreshReplanning] = useState(false);

  const reloadRatingLibraryMetadata = async (): Promise<void> => {
    const [lists, count] = await Promise.all([
      getRatingLists(),
      getRatingEntryCount(),
    ]);
    setRatingLists(lists);
    setRatingEntryCount(count);
  };

  useEffect(() => {
    void reloadRatingLibraryMetadata().catch(() => undefined);
    return subscribeRatingLibraryChanges(() => {
      void reloadRatingLibraryMetadata().catch(() => undefined);
    });
  }, []);

  const ratingFilters = useMemo(
    () => ({
      minRating: optionalNumber(ratingMin),
      maxRating: optionalNumber(ratingMax),
      federation: ratingFederation.trim() || undefined,
    }),
    [ratingMin, ratingMax, ratingFederation]
  );
  const hasRatingSearch = !!(
    ratingQuery.trim() ||
    ratingMin.trim() ||
    ratingMax.trim() ||
    ratingFederation.trim()
  );

  useEffect(() => {
    if (!showRatingLibrary || !hasRatingSearch) {
      setRatingResults([]);
      setRatingSearching(false);
      return;
    }
    let stale = false;
    setRatingSearching(true);
    const timer = window.setTimeout(() => {
      void queryRatingEntries(ratingQuery, 25, ratingFilters)
        .then((results) => {
          if (!stale) setRatingResults(results);
        })
        .catch(() => {
          if (!stale) setRatingResults([]);
        })
        .finally(() => {
          if (!stale) setRatingSearching(false);
        });
    }, 150);
    return () => {
      stale = true;
      window.clearTimeout(timer);
    };
  }, [showRatingLibrary, hasRatingSearch, ratingQuery, ratingFilters]);

  const handleAdd = async () => {
    if (!newName.trim()) return;
    await createParticipant({
      tournamentId: tournament.id,
      name: newName.trim(),
      seed: participants.length + 1,
    });
    setNewName('');
  };

  const handleBatchAdd = async () => {
    const names = batchText
      .split('\n')
      .map((n) => n.trim())
      .filter(Boolean);
    if (names.length === 0) return;
    await createParticipants(
      names.map((name, i) => ({
        tournamentId: tournament.id,
        name,
        seed: participants.length + i + 1,
      }))
    );
    setBatchText('');
    setShowBatch(false);
  };

  const handleRemove = async (id: string) => {
    await deleteParticipant(id);
  };

  const currentRound = matches.reduce((max, m) => Math.max(max, m.round), 0);

  const handleToggleWithdrawn = async (
    participant: ReturnType<typeof useData>['participants'][number]
  ) => {
    const active = participant.active ?? true;
    await updateParticipant({
      ...participant,
      active: !active,
      // withdrawnRound is the first round the player does not play. If the
      // latest generated round is already complete, that is the next round;
      // otherwise it is the round currently in progress. Reactivation keeps the
      // first withdrawal round as history so already-missed rounds still count
      // as voluntary zero-point unplayed rounds in tie-breaks.
      withdrawnRound: active
        ? (() => {
            let firstMissed = 1;
            if (currentRound > 0) {
              const latest = matches.filter(
                (match) => match.round === currentRound
              );
              const latestComplete =
                latest.length > 0 &&
                latest.every(
                  (match) =>
                    match.status === 'completed' || match.status === 'walkover'
                );
              firstMissed = latestComplete ? currentRound + 1 : currentRound;
            }
            return participant.withdrawnRound != null
              ? Math.min(participant.withdrawnRound, firstMissed)
              : firstMissed;
          })()
        : participant.withdrawnRound,
    });
  };

  const applyRatingEntry = async (entry: RatingLibraryEntry): Promise<void> => {
    const existing =
      (entry.fideId != null
        ? participants.find((candidate) => candidate.fideId === entry.fideId)
        : undefined) ??
      (entry.chessResultsUid != null
        ? participants.find(
            (candidate) => candidate.chessResultsUid === entry.chessResultsUid
          )
        : undefined) ??
      participants.find(
        (candidate) =>
          ratingNameKey(candidate.name) === ratingNameKey(entry.name)
      );
    if (existing) {
      await updateParticipant({
        ...existing,
        ...ratingEntryParticipantPatch(entry),
      });
    } else {
      await createParticipant(
        withInferredPlayerType(
          ratingEntryToParticipant(
            entry,
            tournament.id,
            participants.length + 1
          ),
          tournament
        )
      );
    }
    setRatingNotice(t('players.ratingEntryApplied', { name: entry.name }));
  };

  const planRatingRefresh = async (
    overwriteIdentifiers: boolean
  ): Promise<RatingParticipantRefreshRow<Participant>[]> =>
    planParticipantsRatingRefresh(participants, { overwriteIdentifiers });

  const refreshParticipants = async (): Promise<void> => {
    if (ratingRefreshing) return;
    setRatingRefreshing(true);
    setRatingNotice('');
    try {
      const rows = await planRatingRefresh(ratingRefreshOverwrite);
      setRatingRefreshRows(rows);
    } catch {
      setRatingNotice(t('players.ratingRefreshFailed'));
    } finally {
      setRatingRefreshing(false);
    }
  };

  const changeRatingRefreshOverwrite = async (
    overwriteIdentifiers: boolean
  ): Promise<void> => {
    setRatingRefreshOverwrite(overwriteIdentifiers);
    setRatingRefreshReplanning(true);
    try {
      setRatingRefreshRows(await planRatingRefresh(overwriteIdentifiers));
    } catch {
      setRatingNotice(t('players.ratingRefreshFailed'));
    } finally {
      setRatingRefreshReplanning(false);
    }
  };

  const applyRatingRefresh = async (): Promise<void> => {
    if (!ratingRefreshRows || ratingRefreshApplying) return;
    setRatingRefreshApplying(true);
    try {
      const updated = ratingRefreshRows
        .filter((row) => row.status === 'updated' && row.updatedParticipant)
        .map((row) => row.updatedParticipant!);
      await updateParticipants(updated);
      setRatingNotice(
        t('players.ratingRefreshDone', { count: String(updated.length) })
      );
      setRatingRefreshRows(null);
    } catch {
      setRatingNotice(t('players.ratingRefreshFailed'));
    } finally {
      setRatingRefreshApplying(false);
    }
  };

  const moveRatingList = async (
    listId: string,
    direction: -1 | 1
  ): Promise<void> => {
    const ids = ratingLists.map((list) => list.id);
    const index = ids.indexOf(listId);
    const target = index + direction;
    if (index < 0 || target < 0 || target >= ids.length) return;
    [ids[index], ids[target]] = [ids[target], ids[index]];
    await setRatingListOrder(ids);
    await reloadRatingLibraryMetadata();
  };

  const handleImportIntoRatingLibrary = async (
    e: React.ChangeEvent<HTMLInputElement>
  ): Promise<void> => {
    const file = e.target.files?.[0];
    if (!file || ratingImporting) return;
    const controller = new AbortController();
    ratingImportControllerRef.current = controller;
    setRatingImporting(true);
    setRatingImportProgress(null);
    setRatingNotice('');
    try {
      const count = await importRatingListFile(file, {
        signal: controller.signal,
        onProgress: setRatingImportProgress,
      });
      setRatingNotice(
        t('players.ratingLibraryImported', { count: String(count) })
      );
    } catch (error) {
      setRatingNotice(
        error instanceof Error && error.name === 'AbortError'
          ? t('players.ratingImportCancelled')
          : t('players.ratingImportFailed')
      );
    } finally {
      ratingImportControllerRef.current = null;
      setRatingImporting(false);
      setRatingImportProgress(null);
      await reloadRatingLibraryMetadata().catch(() => undefined);
      if (ratingLibraryInputRef.current) {
        ratingLibraryInputRef.current.value = '';
      }
    }
  };

  const handleImportRatingList = async (
    e: React.ChangeEvent<HTMLInputElement>
  ) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const text = await readFileAsText(file);
    const imported = await swissImportPlayers(text);
    if (imported.length > 0) {
      // Rating/chess-results lists are often imported after players were
      // already registered. Merge by explicit starting rank or normalized
      // name instead of duplicating those players; this is especially
      // important for chess-results.com Uids.
      const additions: Parameters<typeof createParticipants>[0] = [];
      let nextSeed = participants.length + 1;
      for (const p of imported) {
        const existing =
          (p.seed != null
            ? participants.find((candidate) => candidate.seed === p.seed)
            : undefined) ??
          participants.find(
            (candidate) =>
              ratingNameKey(candidate.name) === ratingNameKey(p.name)
          );
        if (existing) {
          await updateParticipant({
            ...existing,
            seed: p.seed ?? existing.seed,
            rating: p.rating ?? existing.rating,
            title: p.title ?? existing.title,
            fideId: p.fide_id ?? existing.fideId,
            federation: p.federation ?? existing.federation,
            sex: p.sex ?? existing.sex,
            birthDate: p.birth_date ?? existing.birthDate,
            club: p.club ?? existing.club,
            nationalId: p.national_id ?? existing.nationalId,
            chessResultsUid: p.chess_results_uid ?? existing.chessResultsUid,
            familyName: p.family_name ?? existing.familyName,
            givenName: p.given_name ?? existing.givenName,
            shortName: p.short_name ?? existing.shortName,
            nationalRating: p.national_rating ?? existing.nationalRating,
            kFactor: p.k_factor ?? existing.kFactor,
            playerType: p.player_type ?? existing.playerType,
            clubNumber: p.club_number ?? existing.clubNumber,
            clubName: p.club_name ?? existing.clubName,
            region: p.region ?? existing.region,
            boardNumber: p.board_number ?? existing.boardNumber,
            teamNumber: p.team_number ?? existing.teamNumber,
            rankCorrection: p.rank_correction ?? existing.rankCorrection,
            additionalPoints: p.additional_points ?? existing.additionalPoints,
            pairingOrder: p.pairing_order ?? existing.pairingOrder,
            playerStatus: p.status ?? existing.playerStatus,
            source: p.source ?? existing.source,
          });
          continue;
        }
        additions.push({
          tournamentId: tournament.id,
          name: p.name,
          seed: p.seed ?? nextSeed,
          rating: p.rating ?? undefined,
          title: p.title ?? undefined,
          fideId: p.fide_id ?? undefined,
          federation: p.federation ?? undefined,
          sex: p.sex ?? undefined,
          birthDate: p.birth_date ?? undefined,
          club: p.club ?? undefined,
          nationalId: p.national_id ?? undefined,
          chessResultsUid: p.chess_results_uid ?? undefined,
          familyName: p.family_name ?? undefined,
          givenName: p.given_name ?? undefined,
          shortName: p.short_name ?? undefined,
          nationalRating: p.national_rating ?? undefined,
          kFactor: p.k_factor ?? undefined,
          playerType:
            p.player_type ??
            inferPlayerType(
              p.birth_date ?? undefined,
              tournament.cutoffDate,
              tournament.ageGroups
            ),
          clubNumber: p.club_number ?? undefined,
          clubName: p.club_name ?? undefined,
          region: p.region ?? undefined,
          boardNumber: p.board_number ?? undefined,
          teamNumber: p.team_number ?? undefined,
          rankCorrection: p.rank_correction ?? undefined,
          additionalPoints: p.additional_points ?? undefined,
          pairingOrder: p.pairing_order ?? undefined,
          playerStatus: p.status ?? undefined,
          source: p.source ?? undefined,
        });
        nextSeed += 1;
      }
      if (additions.length > 0) await createParticipants(additions);
    }
    if (ratingInputRef.current) ratingInputRef.current.value = '';
  };

  const handleImportCSV = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const text = await readFileAsText(file);
    const imported = importParticipantsFromCSV(text);
    if (imported.length > 0) {
      await createParticipants(
        imported.map((p, i) => ({
          tournamentId: tournament.id,
          name: p.name,
          seed: p.seed ?? participants.length + i + 1,
          rating: p.rating,
        }))
      );
    }
    if (csvInputRef.current) csvInputRef.current.value = '';
  };

  const startDetailsEdit = (
    participant: ReturnType<typeof useData>['participants'][number]
  ): void => {
    setDetailsEditingId(participant.id);
    setDetailsDraft(draftFromParticipant(participant));
  };

  const updateDetailsDraft = (
    field: keyof ParticipantDraft,
    value: string
  ): void => {
    setDetailsDraft((current) =>
      current ? { ...current, [field]: value } : current
    );
  };

  const saveDetailsEdit = async (
    participant: ReturnType<typeof useData>['participants'][number]
  ): Promise<void> => {
    if (!detailsDraft || !detailsDraft.name.trim()) return;
    await updateParticipant({
      ...participant,
      name: detailsDraft.name.trim(),
      rating: optionalNumber(detailsDraft.rating),
      title: optionalText(detailsDraft.title),
      fideId: optionalNumber(detailsDraft.fideId),
      federation: optionalText(detailsDraft.federation),
      sex: optionalText(detailsDraft.sex),
      birthDate: optionalText(detailsDraft.birthDate),
      club: optionalText(detailsDraft.club),
      nationalId: optionalText(detailsDraft.nationalId),
      chessResultsUid: optionalNumber(detailsDraft.chessResultsUid),
      familyName: optionalText(detailsDraft.familyName),
      givenName: optionalText(detailsDraft.givenName),
      shortName: optionalText(detailsDraft.shortName),
      nationalRating: optionalNumber(detailsDraft.nationalRating),
      kFactor: optionalNumber(detailsDraft.kFactor),
      playerType:
        optionalText(detailsDraft.playerType) ??
        inferPlayerType(
          optionalText(detailsDraft.birthDate),
          tournament.cutoffDate,
          tournament.ageGroups
        ),
      clubNumber: optionalText(detailsDraft.clubNumber),
      clubName: optionalText(detailsDraft.clubName),
      region: optionalText(detailsDraft.region),
      boardNumber: optionalNumber(detailsDraft.boardNumber),
      teamNumber: optionalNumber(detailsDraft.teamNumber),
      rankCorrection: optionalNumber(detailsDraft.rankCorrection),
      additionalPoints: optionalDecimal(detailsDraft.additionalPoints),
      pairingOrder: optionalNumber(detailsDraft.pairingOrder),
      playerStatus: optionalText(detailsDraft.playerStatus),
      source: optionalText(detailsDraft.source),
    });
    setDetailsEditingId(null);
    setDetailsDraft(null);
  };

  const cancelDetailsEdit = (): void => {
    setDetailsEditingId(null);
    setDetailsDraft(null);
  };

  const isTeamTournament =
    tournament.format === 'team-swiss' ||
    tournament.format === 'team-round-robin';

  const startRosterEdit = (
    participant: ReturnType<typeof useData>['participants'][number]
  ): void => {
    setRosterEditingId(participant.id);
    setRosterDraft(teamRoster(participant));
    setRosterErrors([]);
  };

  const saveRosterEdit = async (
    participant: ReturnType<typeof useData>['participants'][number]
  ): Promise<void> => {
    setRosterSaving(true);
    const updated = withTeamRoster(participant, rosterDraft);
    const problems = await swissValidateTeamRoster(
      updated,
      tournament.boardCount,
      tournament.checkBoardOrder ?? false
    ).catch((error) => [
      error instanceof Error ? error.message : String(error),
    ]);
    if (problems.length > 0) {
      setRosterErrors(problems);
      setRosterSaving(false);
      return;
    }
    await updateParticipant(updated);
    setRosterEditingId(null);
    setRosterDraft([]);
    setRosterErrors([]);
    setRosterSaving(false);
  };

  const rankedParticipants = [...participants].sort((a, b) => {
    const seedA = a.seed ?? Number.MAX_SAFE_INTEGER;
    const seedB = b.seed ?? Number.MAX_SAFE_INTEGER;
    return (
      seedA - seedB ||
      (b.rating ?? 0) - (a.rating ?? 0) ||
      a.name.localeCompare(b.name)
    );
  });

  const splitSections = (): (typeof participants)[] => {
    const count = Math.max(2, Math.min(16, splitCount));
    const sections: (typeof participants)[] = Array.from(
      { length: count },
      () => []
    );
    if (splitMethod === 'sequential') {
      rankedParticipants.forEach((participant, index) => {
        const section = Math.min(
          count - 1,
          Math.floor((index * count) / rankedParticipants.length)
        );
        sections[section].push(participant);
      });
    } else {
      rankedParticipants.forEach((participant, index) => {
        const cycle = Math.floor(index / count);
        const pos = index % count;
        const section = cycle % 2 === 0 ? pos : count - 1 - pos;
        sections[section].push(participant);
      });
    }
    return sections.filter((section) => section.length > 0);
  };

  const handleSplit = async () => {
    if (matches.length > 0 || rankedParticipants.length < 2 || splitting)
      return;
    setSplitting(true);
    setSplitMessage('');
    try {
      const sections = splitSections();
      let createdCount = 0;
      for (const [index, section] of sections.entries()) {
        const label = String.fromCharCode(65 + index);
        const {
          id: _id,
          createdAt: _createdAt,
          updatedAt: _updatedAt,
          isSample: _isSample,
          ...tournamentData
        } = tournament;
        const created = await createTournament({
          ...tournamentData,
          name: `${tournament.name} — ${label}`,
          status: 'draft',
          maxParticipants: Math.max(tournament.maxParticipants, section.length),
        });
        if (!created) continue;
        await createParticipants(
          section.map((participant, participantIndex) => {
            const {
              id: _participantId,
              tournamentId: _tournamentId,
              groupId: _groupId,
              withdrawnRound: _withdrawnRound,
              ...participantData
            } = participant;
            return {
              ...participantData,
              tournamentId: created.id,
              seed: participantIndex + 1,
              active: true,
            };
          })
        );
        createdCount++;
      }
      setSplitMessage(t('players.splitDone', { count: String(createdCount) }));
      setShowSplit(false);
    } finally {
      setSplitting(false);
    }
  };

  const detailFields: {
    field: keyof ParticipantDraft;
    label: Parameters<typeof t>[0];
    type?: string;
  }[] = [
    { field: 'name', label: 'players.name' },
    { field: 'rating', label: 'players.rating', type: 'number' },
    { field: 'title', label: 'players.title' },
    { field: 'fideId', label: 'players.fideId', type: 'number' },
    { field: 'federation', label: 'create.federation' },
    { field: 'birthDate', label: 'players.birthDate' },
    { field: 'club', label: 'players.club' },
    { field: 'nationalId', label: 'players.nationalId' },
    {
      field: 'chessResultsUid',
      label: 'players.chessResultsUid',
      type: 'number',
    },
    { field: 'familyName', label: 'players.familyName' },
    { field: 'givenName', label: 'players.givenName' },
    { field: 'shortName', label: 'players.shortName' },
    {
      field: 'nationalRating',
      label: 'players.nationalRating',
      type: 'number',
    },
    { field: 'kFactor', label: 'players.kFactor', type: 'number' },
    { field: 'playerType', label: 'players.playerType' },
    { field: 'clubNumber', label: 'players.clubNumber' },
    { field: 'clubName', label: 'players.clubName' },
    { field: 'region', label: 'players.region' },
    { field: 'boardNumber', label: 'players.boardNumber', type: 'number' },
    { field: 'teamNumber', label: 'players.teamNumber', type: 'number' },
    {
      field: 'rankCorrection',
      label: 'players.rankCorrection',
      type: 'number',
    },
    {
      field: 'additionalPoints',
      label: 'players.additionalPoints',
      type: 'number',
    },
    { field: 'pairingOrder', label: 'players.pairingOrder', type: 'number' },
    { field: 'playerStatus', label: 'players.playerStatus' },
    { field: 'source', label: 'players.source' },
  ];

  return (
    <div className="flex flex-col gap-4">
      <div className="border-base-content/10 bg-base-200 flex gap-2 rounded-xl border p-3">
        <input
          type="text"
          value={newName}
          onChange={(e) => setNewName(e.target.value)}
          placeholder={t('players.name')}
          className="input input-bordered input-sm flex-1"
          onKeyDown={(e) => e.key === 'Enter' && handleAdd()}
        />
        <button
          onClick={handleAdd}
          className="btn btn-primary btn-sm"
          disabled={!newName.trim()}>
          {t('common.add')}
        </button>
      </div>

      <div className="flex gap-2">
        <button
          onClick={() => setShowBatch(!showBatch)}
          className="btn btn-ghost btn-sm">
          {t('players.batch')}
        </button>
        <button
          onClick={() => csvInputRef.current?.click()}
          className="btn btn-ghost btn-sm">
          {t('players.import')}
        </button>
        <input
          ref={csvInputRef}
          type="file"
          accept=".csv"
          onChange={handleImportCSV}
          className="hidden"
          aria-label="Import participants CSV"
        />
        <button
          onClick={() => ratingInputRef.current?.click()}
          className="btn btn-ghost btn-sm">
          {t('players.importRating')}
        </button>
        <input
          ref={ratingInputRef}
          type="file"
          accept=".csv,.xml,.trf,.trf16,.txt"
          onChange={handleImportRatingList}
          className="hidden"
          aria-label="Import rating list"
        />
        <button
          onClick={() => setShowRatingLibrary(!showRatingLibrary)}
          className="btn btn-ghost btn-sm">
          {t('players.ratingLibrary')}
        </button>
        {matches.length === 0 && participants.length >= 2 && (
          <button
            onClick={() => setShowSplit(!showSplit)}
            className="btn btn-ghost btn-sm">
            {t('players.split')}
          </button>
        )}
      </div>

      {showRatingLibrary && (
        <div className="border-base-content/10 bg-base-200 flex flex-col gap-3 rounded-xl border p-3">
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={ratingQuery}
              onChange={(event) => setRatingQuery(event.target.value)}
              placeholder={t('players.ratingSearch')}
              className="input input-bordered input-sm min-w-56 flex-1"
            />
            <input
              type="number"
              value={ratingMin}
              onChange={(event) => setRatingMin(event.target.value)}
              placeholder={t('players.ratingMin')}
              aria-label={t('players.ratingMin')}
              className="input input-bordered input-sm w-24"
            />
            <input
              type="number"
              value={ratingMax}
              onChange={(event) => setRatingMax(event.target.value)}
              placeholder={t('players.ratingMax')}
              aria-label={t('players.ratingMax')}
              className="input input-bordered input-sm w-24"
            />
            <input
              type="text"
              value={ratingFederation}
              onChange={(event) => setRatingFederation(event.target.value)}
              placeholder={t('players.ratingFederation')}
              aria-label={t('players.ratingFederation')}
              className="input input-bordered input-sm w-24"
            />
            {ratingImporting ? (
              <button
                onClick={() => ratingImportControllerRef.current?.abort()}
                className="btn btn-warning btn-sm">
                {t('players.cancelRatingImport')}
              </button>
            ) : (
              <button
                onClick={() => ratingLibraryInputRef.current?.click()}
                className="btn btn-outline btn-sm">
                {t('players.importIntoRatingLibrary')}
              </button>
            )}
            <input
              ref={ratingLibraryInputRef}
              type="file"
              accept=".csv,.xml,.trf,.trf16,.txt"
              onChange={(event) => void handleImportIntoRatingLibrary(event)}
              className="hidden"
              aria-label={t('players.importIntoRatingLibrary')}
            />
            <button
              onClick={() => void refreshParticipants()}
              className="btn btn-neutral btn-sm"
              disabled={
                ratingRefreshing ||
                ratingEntryCount === 0 ||
                participants.length === 0
              }>
              {ratingRefreshing
                ? t('players.refreshingFromRatingLibrary')
                : t('players.refreshFromRatingLibrary')}
            </button>
          </div>
          <p className="text-base-content/60 text-xs">
            {t('players.ratingLibraryCount', {
              count: String(ratingEntryCount),
            })}
          </p>
          {ratingImportProgress && (
            <p className="text-base-content/60 text-xs" role="status">
              {t('players.ratingImportProgress', {
                count: String(ratingImportProgress.playersImported),
                percent: ratingImportProgress.totalBytes
                  ? String(
                      Math.round(
                        (ratingImportProgress.bytesRead /
                          ratingImportProgress.totalBytes) *
                          100
                      )
                    )
                  : '0',
              })}
            </p>
          )}
          {ratingNotice && (
            <p className="text-success text-xs" role="status">
              {ratingNotice}
            </p>
          )}
          <RatingLibraryManager
            lists={ratingLists}
            onChanged={reloadRatingLibraryMetadata}
          />
          {ratingLists.length > 0 && (
            <div className="flex flex-col gap-1">
              <div className="text-base-content/60 text-xs font-medium">
                {t('players.ratingListOrder')}
              </div>
              {ratingLists.map((list, index) => (
                <div
                  key={list.id}
                  className="flex items-center justify-between gap-2 text-xs">
                  <span className="min-w-0 truncate">
                    {index + 1}. {list.name} ·{' '}
                    {t('players.ratingListEntries', {
                      count: String(list.entryCount),
                    })}
                  </span>
                  <span className="flex gap-1">
                    <button
                      type="button"
                      aria-label={t('players.ratingListMoveUp', {
                        name: list.name,
                      })}
                      className="btn btn-ghost btn-xs"
                      disabled={index === 0}
                      onClick={() => void moveRatingList(list.id, -1)}>
                      ↑
                    </button>
                    <button
                      type="button"
                      aria-label={t('players.ratingListMoveDown', {
                        name: list.name,
                      })}
                      className="btn btn-ghost btn-xs"
                      disabled={index === ratingLists.length - 1}
                      onClick={() => void moveRatingList(list.id, 1)}>
                      ↓
                    </button>
                  </span>
                </div>
              ))}
            </div>
          )}
          {hasRatingSearch && (
            <div className="border-base-content/10 divide-base-content/10 max-h-64 divide-y overflow-y-auto rounded-lg border">
              {ratingResults.map((entry) => (
                <div
                  key={entry.id}
                  className="flex items-center justify-between gap-2 px-3 py-2 text-sm">
                  <div className="min-w-0">
                    <div className="truncate font-medium">{entry.name}</div>
                    <div className="text-base-content/50 truncate text-xs">
                      {[
                        entry.title,
                        entry.federation,
                        entry.club,
                        entry.listName,
                      ]
                        .filter(Boolean)
                        .join(' · ')}{' '}
                      {entry.rating ?? entry.nationalRating ?? ''}
                    </div>
                  </div>
                  <button
                    onClick={() => void applyRatingEntry(entry)}
                    className="btn btn-primary btn-xs">
                    {t('players.useRatingEntry')}
                  </button>
                </div>
              ))}
              {ratingResults.length === 0 && !ratingSearching && (
                <div className="text-base-content/50 px-3 py-2 text-sm">
                  {t('players.ratingNoResults')}
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {showSplit && (
        <div className="border-base-content/10 bg-base-200 flex flex-col gap-3 rounded-xl border p-3">
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <label className="flex flex-col gap-1 text-sm font-medium">
              {t('players.splitCount')}
              <input
                type="number"
                min={2}
                max={16}
                value={splitCount}
                onChange={(e) =>
                  setSplitCount(
                    Math.min(16, Math.max(2, Number(e.target.value) || 2))
                  )
                }
                className="input input-bordered input-sm"
              />
            </label>
            <label className="flex flex-col gap-1 text-sm font-medium">
              {t('players.splitMethod')}
              <select
                value={splitMethod}
                onChange={(e) =>
                  setSplitMethod(e.target.value as 'sequential' | 'snake')
                }
                className="select select-bordered select-sm">
                <option value="sequential">
                  {t('players.splitSequential')}
                </option>
                <option value="snake">{t('players.splitSnake')}</option>
              </select>
            </label>
          </div>
          <p className="text-base-content/60 text-xs">
            {t('players.splitHint')}
          </p>
          <button
            onClick={handleSplit}
            className="btn btn-primary btn-sm w-fit"
            disabled={splitting}>
            {splitting ? t('common.loading') : t('players.splitCreate')}
          </button>
        </div>
      )}

      {splitMessage && (
        <div className="alert alert-success alert-soft py-2 text-sm">
          {splitMessage}
        </div>
      )}

      {showBatch && (
        <div className="border-base-content/10 bg-base-200 rounded-xl border p-3">
          <textarea
            value={batchText}
            onChange={(e) => setBatchText(e.target.value)}
            placeholder="One name per line"
            className="textarea textarea-bordered w-full"
            rows={4}
          />
          <button
            onClick={handleBatchAdd}
            className="btn btn-primary btn-sm mt-2"
            disabled={!batchText.trim()}>
            {t('players.addAll')}
          </button>
        </div>
      )}

      <div className="border-base-content/15 rounded-box overflow-x-auto border">
        <table className="table w-full">
          <thead>
            <tr>
              <th className="w-12 text-center">{t('players.number')}</th>
              <th>{t('players.name')}</th>
              <th className="w-14 text-center">{t('players.title')}</th>
              <th className="w-16 text-right">{t('players.rating')}</th>
              <th className="w-14 text-center">{t('create.federation')}</th>
              <th>{t('players.club')}</th>
              <th className="w-20 text-center">{t('common.status')}</th>
              <th className="w-52 text-right">{t('players.actions')}</th>
            </tr>
          </thead>
          <tbody>
            {participants.map((p) => (
              <Fragment key={p.id}>
                <tr className={(p.active ?? true) ? '' : 'opacity-60'}>
                  <td className="sm-num text-center">{p.seed ?? '-'}</td>
                  <td
                    className={`font-medium ${
                      (p.active ?? true) ? '' : 'line-through'
                    }`}>
                    {p.name}
                  </td>
                  <td className="text-center">{p.title ?? ''}</td>
                  <td className="sm-num text-right">{p.rating ?? ''}</td>
                  <td className="text-center">{p.federation ?? ''}</td>
                  <td className="text-base-content/70">
                    {p.club ?? p.clubName ?? ''}
                    {isTeamTournament && (
                      <span className="badge badge-xs badge-neutral ml-1">
                        {t('players.rosterCount', {
                          count: String(teamRoster(p).length),
                        })}
                      </span>
                    )}
                  </td>
                  <td className="text-center">
                    {!(p.active ?? true) && (
                      <span className="badge badge-xs badge-error">
                        {t('players.withdrawn')}
                      </span>
                    )}
                  </td>
                  <td>
                    <div className="flex justify-end gap-1">
                      {isTeamTournament && (
                        <button
                          onClick={() => startRosterEdit(p)}
                          className="btn btn-info btn-soft btn-xs">
                          {t('players.roster')}
                        </button>
                      )}
                      <button
                        onClick={() => startDetailsEdit(p)}
                        className="btn btn-neutral btn-soft btn-xs">
                        {t('players.edit')}
                      </button>
                      <button
                        onClick={() => handleToggleWithdrawn(p)}
                        className="btn btn-warning btn-soft btn-xs">
                        {(p.active ?? true)
                          ? t('players.withdraw')
                          : t('players.reenter')}
                      </button>
                      <button
                        onClick={() => handleRemove(p.id)}
                        className="btn btn-error btn-soft btn-xs">
                        {t('players.remove')}
                      </button>
                    </div>
                  </td>
                </tr>
                {detailsEditingId === p.id && detailsDraft && (
                  <tr>
                    <td colSpan={8} className="p-0">
                      <div className="border-base-content/10 bg-base-200 border-t p-3">
                        <h4 className="mb-3 text-sm font-semibold">
                          {t('players.details')}
                        </h4>
                        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                          {detailFields.map(({ field, label, type }) => (
                            <label key={field} className="form-control">
                              <span className="label-text mb-1 text-xs">
                                {t(label)}
                              </span>
                              <input
                                className="input input-bordered input-sm"
                                type={type ?? 'text'}
                                min={type === 'number' ? 0 : undefined}
                                value={detailsDraft[field]}
                                onChange={(event) =>
                                  updateDetailsDraft(field, event.target.value)
                                }
                              />
                            </label>
                          ))}
                          <label className="form-control">
                            <span className="label-text mb-1 text-xs">
                              {t('players.sex')}
                            </span>
                            <select
                              className="select select-bordered select-sm"
                              value={detailsDraft.sex}
                              onChange={(event) =>
                                updateDetailsDraft('sex', event.target.value)
                              }>
                              <option value="">—</option>
                              <option value="m">m</option>
                              <option value="w">w</option>
                            </select>
                          </label>
                        </div>
                        <div className="mt-3 flex gap-2">
                          <button
                            onClick={() => void saveDetailsEdit(p)}
                            className="btn btn-primary btn-xs"
                            disabled={!detailsDraft.name.trim()}>
                            {t('common.save')}
                          </button>
                          <button
                            onClick={cancelDetailsEdit}
                            className="btn btn-ghost btn-xs">
                            {t('common.cancel')}
                          </button>
                        </div>
                      </div>
                    </td>
                  </tr>
                )}
                {rosterEditingId === p.id && (
                  <tr>
                    <td colSpan={8} className="p-0">
                      <TeamRosterEditor
                        participantId={p.id}
                        roster={rosterDraft}
                        boardCount={tournament.boardCount ?? 4}
                        errors={rosterErrors}
                        saving={rosterSaving}
                        onChange={setRosterDraft}
                        onSave={() => void saveRosterEdit(p)}
                        onCancel={() => {
                          setRosterEditingId(null);
                          setRosterDraft([]);
                          setRosterErrors([]);
                        }}
                      />
                    </td>
                  </tr>
                )}
              </Fragment>
            ))}
          </tbody>
        </table>
      </div>

      {participants.length === 0 && (
        <div className="text-base-content/50 py-8 text-center text-sm">
          {t('players.empty')}
        </div>
      )}
      {ratingRefreshRows && (
        <RatingRefreshPreviewModal
          rows={ratingRefreshRows}
          overwriteIdentifiers={ratingRefreshOverwrite}
          applying={ratingRefreshApplying}
          replanning={ratingRefreshReplanning}
          onOverwriteIdentifiersChange={changeRatingRefreshOverwrite}
          onApply={applyRatingRefresh}
          onClose={() => setRatingRefreshRows(null)}
        />
      )}
    </div>
  );
};
