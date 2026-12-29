'use client';

import type { FC } from 'react';
import { Suspense, useEffect, useMemo, useRef, useState } from 'react';
import { useSearchParams } from 'next/navigation';
import Link from 'next/link';
import { useData } from '@/providers/DataProvider';
import { useI18n } from '@/lib/i18n';
import { tournamentStandings } from '@/lib/schedule';
import { displayOrder } from '@/lib/venue';
import type { Standing } from '@/types';

type ProjectorMode = 'pairings' | 'standings';

const ROTATE_MS = 15_000;

const ProjectorContent: FC = () => {
  const { t } = useI18n();
  const searchParams = useSearchParams();
  const id = searchParams.get('id');
  const { tournaments, participants, matches, groups } = useData();
  const [mode, setMode] = useState<ProjectorMode>('pairings');
  const [rotate, setRotate] = useState(false);
  const [standings, setStandings] = useState<Standing[]>([]);
  const rootRef = useRef<HTMLDivElement | null>(null);

  const tournament = useMemo(
    () => tournaments.find((item) => item.id === id),
    [tournaments, id]
  );
  const tournamentMatches = useMemo(
    () => matches.filter((match) => match.tournamentId === id),
    [matches, id]
  );
  const tournamentParticipants = useMemo(
    () => participants.filter((participant) => participant.tournamentId === id),
    [participants, id]
  );

  const latestRound = useMemo(
    () =>
      tournamentMatches.reduce((max, match) => Math.max(max, match.round), 0),
    [tournamentMatches]
  );
  const boardMatches = useMemo(
    () => displayOrder(tournamentMatches, latestRound),
    [tournamentMatches, latestRound]
  );
  const names = useMemo(
    () =>
      new Map(
        tournamentParticipants.map((participant) => [
          participant.id,
          participant,
        ])
      ),
    [tournamentParticipants]
  );

  useEffect(() => {
    if (!tournament) {
      setStandings([]);
      return;
    }
    let live = true;
    tournamentStandings(
      tournament,
      tournamentParticipants,
      tournamentMatches,
      groups
    ).then((rows) => {
      if (live) setStandings(rows);
    });
    return () => {
      live = false;
    };
  }, [tournament, tournamentParticipants, tournamentMatches, groups]);

  useEffect(() => {
    if (!rotate) return;
    const timer = setInterval(() => {
      setMode((current) => (current === 'pairings' ? 'standings' : 'pairings'));
    }, ROTATE_MS);
    return () => clearInterval(timer);
  }, [rotate]);

  if (!id || !tournament) {
    return (
      <div className="flex min-h-dvh flex-col items-center justify-center px-6">
        <h2 className="text-base-content/50 mb-2">
          {t('tournament.notFound')}
        </h2>
        <Link href="/" className="btn btn-primary btn-sm mt-4">
          {t('match.goDashboard')}
        </Link>
      </div>
    );
  }

  const fullscreen = (): void => {
    if (document.fullscreenElement) {
      void document.exitFullscreen();
    } else {
      void rootRef.current?.requestFullscreen?.();
    }
  };

  const participantName = (participantId: string | null): string =>
    (participantId && names.get(participantId)?.name) || t('common.tbd');

  const scoreText = (
    white: number | null,
    black: number | null,
    status: string
  ): string => {
    if (status !== 'completed' && status !== 'walkover') return '–';
    if (white == null || black == null) return '–';
    return `${white} : ${black}`;
  };

  return (
    <div
      ref={rootRef}
      className="bg-base-300 text-base-content flex min-h-dvh flex-col px-8 py-6">
      <header className="mb-6 flex flex-wrap items-center gap-4">
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-3xl font-bold tracking-tight">
            {tournament.name}
          </h1>
          <p className="text-base-content/60 text-lg">
            {mode === 'pairings'
              ? t('projector.roundPairings', { round: String(latestRound) })
              : t('projector.liveStandings')}
          </p>
        </div>
        <div className="flex items-center gap-2 print:hidden">
          <button
            type="button"
            className={`btn btn-sm ${mode === 'pairings' ? 'btn-primary' : 'btn-ghost'}`}
            onClick={() => setMode('pairings')}>
            {t('projector.pairings')}
          </button>
          <button
            type="button"
            className={`btn btn-sm ${mode === 'standings' ? 'btn-primary' : 'btn-ghost'}`}
            onClick={() => setMode('standings')}>
            {t('projector.standings')}
          </button>
          <label className="btn btn-ghost btn-sm cursor-pointer gap-2">
            <input
              type="checkbox"
              className="checkbox checkbox-xs"
              checked={rotate}
              onChange={(event) => setRotate(event.target.checked)}
            />
            {t('projector.rotate')}
          </label>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={fullscreen}>
            {t('projector.fullscreen')}
          </button>
        </div>
      </header>

      {mode === 'pairings' ? (
        <main className="flex-1 overflow-hidden">
          <table className="table-lg table w-full">
            <thead>
              <tr className="text-base-content/60 text-lg">
                <th className="w-24">{t('projector.table')}</th>
                <th>{t('projector.white')}</th>
                <th className="w-40 text-center">{t('projector.result')}</th>
                <th>{t('projector.black')}</th>
              </tr>
            </thead>
            <tbody>
              {boardMatches.map((match) => {
                const finished =
                  match.status === 'completed' || match.status === 'walkover';
                return (
                  <tr
                    key={match.id}
                    className={`text-2xl ${finished ? 'text-base-content/45' : ''}`}>
                    <td className="font-mono text-3xl font-bold">
                      {match.table ?? '–'}
                    </td>
                    <td className="max-w-0 truncate">
                      {participantName(match.participant1Id)}
                    </td>
                    <td className="text-center font-mono text-3xl font-bold">
                      {scoreText(
                        match.participant1Score,
                        match.participant2Score,
                        match.status
                      )}
                    </td>
                    <td className="max-w-0 truncate">
                      {participantName(match.participant2Id)}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          {boardMatches.length === 0 && (
            <p className="text-base-content/50 mt-10 text-center text-2xl">
              {t('projector.noPairings')}
            </p>
          )}
        </main>
      ) : (
        <main className="flex-1 overflow-hidden">
          <table className="table-lg table w-full">
            <thead>
              <tr className="text-base-content/60 text-lg">
                <th className="w-20">{t('projector.rank')}</th>
                <th>{t('projector.player')}</th>
                <th className="w-32 text-right">{t('projector.points')}</th>
              </tr>
            </thead>
            <tbody>
              {standings.slice(0, 20).map((row) => (
                <tr key={row.participantId} className="text-2xl">
                  <td className="font-mono text-3xl font-bold">
                    {row.position}
                  </td>
                  <td className="max-w-0 truncate">
                    {participantName(row.participantId)}
                  </td>
                  <td className="text-right font-mono text-3xl font-bold">
                    {row.points}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </main>
      )}

      <footer className="text-base-content/40 mt-4 flex items-center justify-between text-sm print:hidden">
        <span>{t('projector.liveHint')}</span>
        <span>{tournament.venue ?? tournament.city ?? ''}</span>
      </footer>
    </div>
  );
};

export const ProjectorPage: FC = () => (
  <Suspense>
    <ProjectorContent />
  </Suspense>
);
