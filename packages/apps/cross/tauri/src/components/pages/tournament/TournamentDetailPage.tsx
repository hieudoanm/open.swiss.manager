'use client';

import type { FC } from 'react';
import { Suspense, useEffect, useMemo, useState } from 'react';
import { useRouter, useSearchParams } from 'next/navigation';
import Link from 'next/link';
import { useData } from '@/providers/DataProvider';
import {
  previewSwissPairings,
  syncSchedule,
  tournamentStandings,
  type PairingPreview,
  type SchedulePlan,
} from '@/lib/schedule';
import { useI18n } from '@/lib/i18n';
import { PairingsView } from './PairingsView';
import { PairingPreviewModal } from './PairingPreviewModal';
import type { Standing } from '@/types';
import { OverviewView } from './OverviewView';
import { BracketView } from './BracketView';
import { StandingsView } from './StandingsView';
import { MatchesView } from './MatchesView';
import { ParticipantsView } from './ParticipantsView';
import { ReportsView } from './ReportsView';

type Tab =
  | 'pairings'
  | 'standings'
  | 'bracket'
  | 'matches'
  | 'participants'
  | 'reports'
  | 'overview';

const TAB_KEYS: {
  key: Parameters<ReturnType<typeof useI18n>['t']>[0];
  value: Tab;
}[] = [
  { key: 'nav.players', value: 'participants' },
  { key: 'nav.pairings', value: 'pairings' },
  { key: 'nav.standings', value: 'standings' },
  { key: 'nav.matches', value: 'matches' },
  { key: 'nav.bracket', value: 'bracket' },
  { key: 'tournament.reports', value: 'reports' },
  { key: 'nav.info', value: 'overview' },
];

const TournamentDetailPageContent: FC = () => {
  const router = useRouter();
  const searchParams = useSearchParams();
  const id = searchParams.get('id');

  const {
    tournaments,
    participants,
    matches,
    groups,
    updateTournament,
    deleteTournament,
    cloneTournament,
    refresh,
  } = useData();

  const { t } = useI18n();
  const [activeTab, setActiveTab] = useState<Tab | null>(null);
  const [showDeleteConfirm, setShowDeleteConfirm] = useState(false);
  const [pairingNotice, setPairingNotice] = useState<string | null>(null);
  const [pairingError, setPairingError] = useState<string | null>(null);
  const [pairingPreview, setPairingPreview] = useState<PairingPreview | null>(
    null
  );
  const [previewLoading, setPreviewLoading] = useState(false);

  const tournament = useMemo(
    () => tournaments.find((t) => t.id === id),
    [tournaments, id]
  );

  const tournamentParticipants = useMemo(
    () => participants.filter((p) => p.tournamentId === id),
    [participants, id]
  );

  const tournamentMatches = useMemo(
    () => matches.filter((m) => m.tournamentId === id),
    [matches, id]
  );

  const participantNames = useMemo(
    () =>
      new Map(
        tournamentParticipants.map((participant) => [
          participant.id,
          participant.name,
        ])
      ),
    [tournamentParticipants]
  );

  const [standings, setStandings] = useState<Standing[]>([]);
  useEffect(() => {
    if (!tournament || tournamentParticipants.length === 0) {
      setStandings([]);
      return;
    }
    let live = true;
    tournamentStandings(
      tournament,
      tournamentParticipants,
      tournamentMatches,
      groups
    ).then((s) => {
      if (live) setStandings(s);
    });
    return () => {
      live = false;
    };
  }, [tournament, tournamentParticipants, tournamentMatches, groups]);

  const publishStart = async (plan?: SchedulePlan): Promise<void> => {
    if (!tournament) return;
    if (tournamentParticipants.length < 2) return;
    setPairingNotice(null);
    setPairingError(null);
    try {
      const sync = await syncSchedule(
        tournament,
        tournamentParticipants,
        tournamentMatches,
        groups,
        plan
      );
      setPairingNotice(sync.pairing?.warning ?? null);
      await refresh();
      await updateTournament({ ...tournament, status: 'in-progress' });
    } catch (error) {
      setPairingError(error instanceof Error ? error.message : String(error));
    }
  };

  const handleStart = async (): Promise<void> => {
    if (!tournament) return;
    if (tournament.format !== 'swiss') {
      await publishStart();
      return;
    }
    setPairingNotice(null);
    setPairingError(null);
    setPreviewLoading(true);
    try {
      const preview = await previewSwissPairings(
        tournament,
        tournamentParticipants,
        tournamentMatches,
        groups
      );
      setPairingPreview(preview);
    } catch (error) {
      setPairingError(error instanceof Error ? error.message : String(error));
    } finally {
      setPreviewLoading(false);
    }
  };

  const confirmPairingPreview = async (): Promise<void> => {
    const preview = pairingPreview;
    setPairingPreview(null);
    if (preview) await publishStart(preview.plan);
  };

  const handleDelete = async () => {
    if (!tournament) return;
    await deleteTournament(tournament.id);
    router.push('/');
  };

  const handleClone = async () => {
    if (!tournament) return;
    const cloned = await cloneTournament(tournament.id);
    if (cloned) router.push(`/tournament?id=${cloned.id}`);
  };

  const tab: Tab =
    activeTab ?? (tournamentMatches.length > 0 ? 'pairings' : 'participants');

  if (!id) {
    return (
      <div className="flex min-h-dvh flex-col items-center justify-center px-6">
        <p className="mb-4 text-6xl">⚠️</p>
        <h2 className="text-base-content/50 mb-2">No tournament selected</h2>
        <Link href="/" className="btn btn-primary btn-sm mt-4">
          Go to Dashboard
        </Link>
      </div>
    );
  }

  if (!tournament) {
    return (
      <div className="flex min-h-dvh flex-col items-center justify-center px-6">
        <span className="loading loading-spinner loading-lg" />
      </div>
    );
  }

  return (
    <div className="flex min-h-dvh flex-col">
      <div className="border-base-300 bg-base-100 sticky top-14 z-10 border-b">
        <div className="mx-auto w-full max-w-6xl px-4 sm:px-6">
          <div role="tablist" className="tabs tabs-border sm-menustrip w-full">
            {TAB_KEYS.map((tb) => (
              <button
                key={tb.value}
                role="tab"
                onClick={() => setActiveTab(tb.value)}
                className={`tab ${tab === tb.value ? 'tab-active' : ''}`}>
                {t(tb.key)}
              </button>
            ))}
          </div>
        </div>
      </div>

      <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col px-4 py-6 sm:px-6">
        {pairingNotice && (
          <div className="alert alert-warning mb-4 py-2 text-xs" role="status">
            <span>{pairingNotice}</span>
          </div>
        )}
        {pairingError && (
          <div className="alert alert-error mb-4 py-2 text-xs" role="alert">
            <span>{pairingError}</span>
          </div>
        )}
        {tab === 'overview' && (
          <OverviewView
            tournament={tournament}
            participants={tournamentParticipants}
            matches={tournamentMatches}
            onStart={handleStart}
            starting={previewLoading}
            onDelete={() => setShowDeleteConfirm(true)}
            onClone={handleClone}
          />
        )}

        {tab === 'pairings' && (
          <PairingsView
            tournament={tournament}
            matches={tournamentMatches}
            participants={tournamentParticipants}
          />
        )}

        {tab === 'bracket' && (
          <BracketView
            matches={tournamentMatches}
            participants={tournamentParticipants}
            format={tournament.format}
          />
        )}

        {tab === 'standings' && (
          <StandingsView
            standings={standings}
            participants={tournamentParticipants}
          />
        )}

        {tab === 'matches' && (
          <MatchesView
            matches={tournamentMatches}
            participants={tournamentParticipants}
            tournamentId={tournament.id}
          />
        )}

        {tab === 'participants' && (
          <ParticipantsView
            tournament={tournament}
            participants={tournamentParticipants}
            matches={tournamentMatches}
          />
        )}

        {tab === 'reports' && (
          <ReportsView
            tournament={tournament}
            participants={tournamentParticipants}
            matches={tournamentMatches}
            groups={groups.filter((g) => g.tournamentId === tournament.id)}
          />
        )}
      </main>

      {pairingPreview && (
        <PairingPreviewModal
          preview={pairingPreview}
          participantNames={participantNames}
          onCancel={() => setPairingPreview(null)}
          onPublish={() => void confirmPairingPreview()}
        />
      )}

      {showDeleteConfirm && (
        <dialog className="modal modal-open">
          <div className="modal-box">
            <h3 className="text-lg font-bold">Delete Tournament?</h3>
            <p className="py-4">
              This action cannot be undone. All data will be lost.
            </p>
            <div className="modal-action">
              <button
                onClick={() => setShowDeleteConfirm(false)}
                className="btn btn-neutral">
                Cancel
              </button>
              <button onClick={handleDelete} className="btn btn-error">
                Delete
              </button>
            </div>
          </div>
          <form method="dialog" className="modal-backdrop">
            <button onClick={() => setShowDeleteConfirm(false)}>close</button>
          </form>
        </dialog>
      )}
    </div>
  );
};

export const TournamentDetailPage: FC = () => (
  <Suspense>
    <TournamentDetailPageContent />
  </Suspense>
);
