'use client';

import type { FC } from 'react';
import { Suspense, useState, useMemo, useEffect } from 'react';
import { useSearchParams } from 'next/navigation';
import Link from 'next/link';
import { useData } from '@/providers/DataProvider';
import { resolvePendingMatches, syncSchedule } from '@/lib/schedule';
import { getAggregateScores, resolveMatchResult } from '@/lib/match-rules';
import { swissValidateMovetext } from '@/lib/swiss';
import type { Match, MatchSet } from '@/types';
import type { SwissPgnDiagnostic } from '@/lib/swiss-types';
import { MatchParticipants } from './MatchParticipants';
import { ScoreEditor } from './ScoreEditor';
import { SetEditor, type SetRow } from './SetEditor';
import { WinnerSelector } from './WinnerSelector';
import { WalkoverSelector } from './WalkoverSelector';
import { useI18n } from '@/lib/i18n';

type MatchPatch = Partial<
  Omit<
    Match,
    'id' | 'tournamentId' | 'round' | 'participant1Id' | 'participant2Id'
  >
>;

const parseOptionalNumber = (value: string): number | null =>
  value === '' ? null : Number(value);

const resultForScores = (
  score1: string,
  score2: string
): '1-0' | '0-1' | '1/2-1/2' | undefined => {
  const p1 = parseOptionalNumber(score1);
  const p2 = parseOptionalNumber(score2);
  if (p1 === null || p2 === null) return undefined;
  if (p1 > p2) return '1-0';
  if (p2 > p1) return '0-1';
  return '1/2-1/2';
};

const MatchDetailPageContent: FC = () => {
  const { t } = useI18n();
  const searchParams = useSearchParams();
  const id = searchParams.get('id');

  const { tournaments, participants, matches, groups, updateMatch, refresh } =
    useData();

  const match = useMemo(() => matches.find((m) => m.id === id), [matches, id]);

  const tournament = useMemo(
    () => tournaments.find((t) => t.id === match?.tournamentId),
    [tournaments, match]
  );

  const bestOf = tournament?.bestOf ?? 1;
  const scoringRule = tournament?.scoringRule ?? 'standard';
  const isTeamMatch =
    tournament?.format === 'team-swiss' ||
    tournament?.format === 'team-round-robin';
  const boardCount = tournament?.boardCount ?? 4;
  const useSetsEntry = bestOf > 1 || scoringRule === 'sets' || isTeamMatch;

  const participant1 = useMemo(
    () =>
      match?.participant1Id
        ? participants.find((p) => p.id === match.participant1Id)
        : undefined,
    [participants, match]
  );

  const participant2 = useMemo(
    () =>
      match?.participant2Id
        ? participants.find((p) => p.id === match.participant2Id)
        : undefined,
    [participants, match]
  );

  const [score1, setScore1] = useState<string>('');
  const [score2, setScore2] = useState<string>('');
  const [movesPgn, setMovesPgn] = useState<string>('');
  const [movesDiagnostics, setMovesDiagnostics] = useState<
    SwissPgnDiagnostic[]
  >([]);
  const [sets, setSets] = useState<SetRow[]>([]);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!match) return;
    setScore1(match.participant1Score?.toString() ?? '');
    setScore2(match.participant2Score?.toString() ?? '');
    setMovesPgn(match.movesPgn ?? '');
    const existing = (match.sets ?? []).map((s) => ({
      p1Score: String(s.p1Score),
      p2Score: String(s.p2Score),
      p1Player: s.p1Player ?? '',
      p2Player: s.p2Player ?? '',
    }));
    if (existing.length === 0 && isTeamMatch) {
      setSets(
        Array.from({ length: boardCount }, () => ({
          p1Score: '',
          p2Score: '',
          p1Player: '',
          p2Player: '',
        }))
      );
    } else {
      setSets(existing);
    }
  }, [match, isTeamMatch, boardCount]);

  useEffect(() => {
    if (!movesPgn.trim()) {
      setMovesDiagnostics([]);
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      void swissValidateMovetext(movesPgn, resultForScores(score1, score2))
        .then((validation) => {
          if (!cancelled) setMovesDiagnostics(validation.diagnostics);
        })
        .catch(() => {
          if (!cancelled) {
            setMovesDiagnostics([
              {
                severity: 'warning',
                message: 'PGN validation is temporarily unavailable',
                line: 1,
                column: 1,
              },
            ]);
          }
        });
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [movesPgn, score1, score2]);

  const advanceAndPersist = async (patch: MatchPatch): Promise<void> => {
    if (!match) return;
    const updatedMatch: Match = { ...match, ...patch };
    await updateMatch(updatedMatch);

    if (!tournament) return;
    const merged = matches.map((m) =>
      m.id === updatedMatch.id ? updatedMatch : m
    );
    const scoped = merged.filter((m) => m.tournamentId === match.tournamentId);
    const scopedParticipants = participants.filter(
      (p) => p.tournamentId === match.tournamentId
    );
    const scopedGroups = groups.filter(
      (g) => g.tournamentId === match.tournamentId
    );
    // fill pending bracket slots, then regenerate (swiss emits the next
    // round once the current one is complete)
    await resolvePendingMatches(
      tournament,
      scopedParticipants,
      scoped,
      scopedGroups
    );
    await syncSchedule(tournament, scopedParticipants, scoped, scopedGroups);
    await refresh();
  };

  const buildSetsPatch = (): MatchPatch => {
    // Player names alone do not constitute a board result; otherwise a
    // partially filled sheet would be saved as an unintended 0-0 board.
    const rows = sets.filter(
      (s) => s.p1Score.trim() !== '' || s.p2Score.trim() !== ''
    );
    const parsedSets: MatchSet[] = rows.map((s, index) => ({
      p1Score: Number(s.p1Score) || 0,
      p2Score: Number(s.p2Score) || 0,
      ...(isTeamMatch
        ? {
            board: index + 1,
            p1Player: s.p1Player?.trim() || undefined,
            p2Player: s.p2Player?.trim() || undefined,
          }
        : {}),
    }));
    const aggregate = getAggregateScores({
      sets: parsedSets,
      participant1Score: null,
      participant2Score: null,
    });
    const resolved = resolveMatchResult(
      {
        participant1Id: match!.participant1Id,
        participant2Id: match!.participant2Id,
        sets: parsedSets,
        participant1Score: aggregate.p1Score,
        participant2Score: aggregate.p2Score,
      },
      { scoringRule }
    );

    return {
      status: 'completed',
      winnerId: resolved.winnerId,
      participant1Score: aggregate.p1Score,
      participant2Score: aggregate.p2Score,
      sets: parsedSets.length > 0 ? parsedSets : undefined,
    };
  };

  const buildStandardPatch = (): MatchPatch => {
    const p1Score = parseOptionalNumber(score1);
    const p2Score = parseOptionalNumber(score2);
    const resolved = resolveMatchResult(
      {
        participant1Id: match!.participant1Id,
        participant2Id: match!.participant2Id,
        sets: undefined,
        participant1Score: p1Score,
        participant2Score: p2Score,
      },
      { scoringRule }
    );

    return {
      status: 'completed',
      winnerId: resolved.winnerId,
      participant1Score: p1Score,
      participant2Score: p2Score,
      movesPgn: movesPgn.trim() || undefined,
      sets: undefined,
    };
  };

  const handleSaveScore = async (): Promise<void> => {
    if (!match) return;
    setSaving(true);
    if (!useSetsEntry && movesPgn.trim()) {
      const validation = await swissValidateMovetext(
        movesPgn,
        resultForScores(score1, score2)
      ).catch(() => ({
        tags: {},
        movetext: movesPgn,
        result: '*',
        valid: false,
        diagnostics: [
          {
            severity: 'error' as const,
            message: 'PGN validation is unavailable; movetext was not saved',
            line: 1,
            column: 1,
          },
        ],
      }));
      setMovesDiagnostics(validation?.diagnostics ?? []);
      if (
        validation?.diagnostics.some(
          (diagnostic) => diagnostic.severity === 'error'
        )
      ) {
        setSaving(false);
        return;
      }
    } else {
      setMovesDiagnostics([]);
    }
    await advanceAndPersist(
      useSetsEntry ? buildSetsPatch() : buildStandardPatch()
    );
    setSaving(false);
  };

  const handleSetWinner = async (winnerId: string): Promise<void> => {
    if (!match) return;
    await advanceAndPersist({
      winnerId,
      status: 'completed',
      participant1Score: null,
      participant2Score: null,
    });
  };

  const handleWalkover = async (winnerId: string): Promise<void> => {
    if (!match) return;
    setSaving(true);
    await advanceAndPersist({
      winnerId,
      status: 'walkover',
      participant1Score: null,
      participant2Score: null,
      movesPgn: undefined,
      sets: undefined,
    });
    setSaving(false);
  };

  const handleDoubleForfeit = async (): Promise<void> => {
    if (!match) return;
    setSaving(true);
    await advanceAndPersist({
      winnerId: null,
      status: 'walkover',
      participant1Score: 0,
      participant2Score: 0,
      movesPgn: undefined,
      sets: undefined,
    });
    setSaving(false);
  };

  const handleReset = async (): Promise<void> => {
    if (!match) return;
    setSaving(true);
    await advanceAndPersist({
      winnerId: null,
      status: 'scheduled',
      participant1Score: null,
      participant2Score: null,
      movesPgn: undefined,
      sets: undefined,
    });
    setSaving(false);
  };

  if (!id || !match) {
    return (
      <div className="flex min-h-dvh flex-col items-center justify-center px-6">
        <p className="mb-4 text-6xl">⚠️</p>
        <h2 className="text-base-content/50 mb-2">{t('match.notFound')}</h2>
        <Link href="/" className="btn btn-primary btn-sm mt-4">
          {t('match.goDashboard')}
        </Link>
      </div>
    );
  }

  const canReset = match.status === 'completed' || match.status === 'walkover';

  return (
    <div className="flex min-h-dvh flex-col">
      <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-6 px-4 py-6 sm:px-6">
        <MatchParticipants
          participant1Name={participant1?.name ?? t('common.tbd')}
          participant2Name={participant2?.name ?? t('common.tbd')}
          winnerId={match.winnerId}
          participant1Id={match.participant1Id}
          participant2Id={match.participant2Id}
        />

        {useSetsEntry ? (
          <SetEditor
            sets={sets}
            maxSets={isTeamMatch ? boardCount : bestOf}
            onSetsChange={setSets}
            onSave={handleSaveScore}
            saving={saving}
            boardMode={isTeamMatch}
            participant1Roster={participant1?.roster ?? []}
            participant2Roster={participant2?.roster ?? []}
          />
        ) : (
          <ScoreEditor
            score1={score1}
            score2={score2}
            movesPgn={movesPgn}
            onScore1Change={setScore1}
            onScore2Change={setScore2}
            onMovesPgnChange={setMovesPgn}
            onSave={handleSaveScore}
            saving={saving}
            diagnostics={movesDiagnostics}
          />
        )}

        {match.participant1Id && match.participant2Id && (
          <>
            <WinnerSelector
              participant1Id={match.participant1Id}
              participant2Id={match.participant2Id}
              participant1Name={participant1?.name ?? t('common.player1')}
              participant2Name={participant2?.name ?? t('common.player2')}
              winnerId={match.winnerId}
              onSelect={handleSetWinner}
            />
            <WalkoverSelector
              participant1Id={match.participant1Id}
              participant2Id={match.participant2Id}
              participant1Name={participant1?.name ?? t('common.player1')}
              participant2Name={participant2?.name ?? t('common.player2')}
              onWalkover={handleWalkover}
              onDoubleForfeit={handleDoubleForfeit}
            />
          </>
        )}

        {canReset && (
          <button
            onClick={handleReset}
            className="btn btn-neutral btn-sm w-full"
            disabled={saving}>
            {t('match.reset')}
          </button>
        )}

        <Link
          href={`/matches?id=${match.tournamentId}`}
          className="btn btn-neutral btn-sm w-full">
          {t('match.backToMatches')}
        </Link>
      </main>
    </div>
  );
};

export const MatchDetailPage: FC = () => (
  <Suspense>
    <MatchDetailPageContent />
  </Suspense>
);
