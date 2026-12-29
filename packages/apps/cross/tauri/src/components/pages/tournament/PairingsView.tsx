import type { FC, ReactNode } from 'react';
import { useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { FiExternalLink } from 'react-icons/fi';
import { useData } from '@/providers/DataProvider';
import {
  previewSwissPairings,
  resyncAfterResult,
  syncSchedule,
  type PairingPreview,
} from '@/lib/schedule';
import { loadPairingSettings } from '@/lib/pairing-settings';
import { autoAssignTables, tableConflicts } from '@/lib/venue';
import {
  exactEngineAvailable,
  probeExternalPairing,
} from '@/lib/external-pairing';
import { useI18n } from '@/lib/i18n';
import { PairingPreviewModal } from './PairingPreviewModal';
import type { Match, MatchStatus, Participant, Tournament } from '@/types';

interface PairingsViewProps {
  tournament: Tournament;
  matches: Match[];
  participants: Participant[];
}

const statusKey: Record<
  MatchStatus,
  Parameters<ReturnType<typeof useI18n>['t']>[0]
> = {
  scheduled: 'status.scheduled',
  'in-progress': 'status.in-progress',
  completed: 'status.completed',
  postponed: 'status.postponed',
  walkover: 'status.completed',
};

const statusBadge: Record<MatchStatus, string> = {
  scheduled: 'badge-neutral',
  'in-progress': 'badge-warning',
  completed: 'badge-success',
  postponed: 'badge-info',
  walkover: 'badge-error',
};

/// swiss-manager.at-style pairings board: pick a round, tap a result,
/// standings/bracket advance automatically.
export const PairingsView: FC<PairingsViewProps> = ({
  tournament,
  matches,
  participants,
}) => {
  const { groups, updateMatch, refresh } = useData();
  const { t } = useI18n();
  const [round, setRound] = useState<number | null>(null);
  const [saving, setSaving] = useState<string | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draftP1, setDraftP1] = useState('');
  const [draftP2, setDraftP2] = useState('');
  const [pairingEngineText, setPairingEngineText] = useState<string | null>(
    null
  );
  const [pairingEngineExact, setPairingEngineExact] = useState(false);
  const [pairingWarning, setPairingWarning] = useState<string | null>(null);
  const [pairingError, setPairingError] = useState<string | null>(null);
  const [pairingReviewRequired, setPairingReviewRequired] = useState(false);
  const [pairingPreview, setPairingPreview] = useState<PairingPreview | null>(
    null
  );
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewPublishing, setPreviewPublishing] = useState(false);
  const [startTable, setStartTable] = useState(1);
  const [assigningTables, setAssigningTables] = useState(false);
  const [keyboardBoard, setKeyboardBoard] = useState<string | null>(null);
  const roundMatchesRef = useRef<typeof roundMatches>([]);

  useEffect(() => {
    if (tournament.format !== 'swiss') {
      setPairingEngineText(null);
      setPairingReviewRequired(false);
      return;
    }
    let live = true;
    const settings = loadPairingSettings();
    void probeExternalPairing(settings).then((probe) => {
      if (!live) return;
      if (settings.engine === 'builtin') {
        setPairingEngineExact(false);
        setPairingReviewRequired(false);
        setPairingEngineText(t('pairings.engineApprox'));
      } else if (settings.engine === 'bbp' || settings.engine === 'javafo') {
        const available = exactEngineAvailable(probe, settings.engine);
        setPairingEngineExact(available);
        setPairingReviewRequired(true);
        setPairingEngineText(
          available
            ? t('pairings.engineExact', { engine: settings.engine })
            : t('pairings.engineUnavailable', { engine: settings.engine })
        );
      } else if (probe.autoEngine) {
        setPairingEngineExact(true);
        setPairingReviewRequired(true);
        setPairingEngineText(
          t('pairings.engineExact', { engine: probe.autoEngine })
        );
      } else {
        setPairingEngineExact(false);
        setPairingReviewRequired(false);
        setPairingEngineText(t('pairings.engineAutoApprox'));
      }
    });
    return () => {
      live = false;
    };
  }, [t, tournament.format]);

  const rounds = useMemo(
    () => [...new Set(matches.map((m) => m.round))].sort((a, b) => a - b),
    [matches]
  );
  const activeRound = round ?? rounds[rounds.length - 1] ?? 0;

  const roundMatches = useMemo(
    () =>
      matches
        .filter((m) => m.round === activeRound)
        .sort((a, b) => (a.slotIndex ?? 0) - (b.slotIndex ?? 0)),
    [matches, activeRound]
  );

  const participantNames = useMemo(
    () =>
      new Map(
        participants.map((participant) => [participant.id, participant.name])
      ),
    [participants]
  );
  const participantRatings = useMemo(
    () =>
      new Map(
        participants.map((participant) => [
          participant.id,
          participant.rating ?? null,
        ])
      ),
    [participants]
  );
  const activeParticipants = useMemo(
    () => participants.filter((p) => p.active ?? true),
    [participants]
  );
  const totalRounds = useMemo(
    () =>
      Math.max(
        1,
        tournament.rounds ??
          Math.ceil(Math.log2(Math.max(participants.length, 2)))
      ),
    [tournament.rounds, participants.length]
  );
  const latestRound = rounds[rounds.length - 1] ?? 0;
  const activeRoundComplete =
    roundMatches.length > 0 &&
    roundMatches.every(
      (match) => match.status === 'completed' || match.status === 'walkover'
    );
  const nextRoundExists = matches.some(
    (match) => match.round === activeRound + 1
  );
  const canPairNext =
    tournament.format === 'swiss' &&
    pairingReviewRequired &&
    activeRound === latestRound &&
    activeRoundComplete &&
    activeRound < totalRounds &&
    !nextRoundExists;

  const name = (id: string | null) =>
    id ? (participantNames.get(id) ?? t('common.tbd')) : t('common.tbd');

  const nameWithRating = (id: string | null): ReactNode => {
    if (!id) return t('common.tbd');
    const rating = participantRatings.get(id);
    return (
      <>
        {name(id)}
        {rating ? (
          <span className="sm-num text-base-content/50 ml-1 text-xs">
            {rating}
          </span>
        ) : null}
      </>
    );
  };

  const scopedGroups = () =>
    groups.filter((group) => group.tournamentId === tournament.id);

  const openPairingPreview = async (): Promise<void> => {
    setPairingError(null);
    setPairingWarning(null);
    setPreviewLoading(true);
    try {
      setPairingPreview(
        await previewSwissPairings(
          tournament,
          participants,
          matches,
          scopedGroups()
        )
      );
    } catch (error) {
      setPairingError(error instanceof Error ? error.message : String(error));
    } finally {
      setPreviewLoading(false);
    }
  };

  const publishPairingPreview = async (): Promise<void> => {
    if (!pairingPreview) return;
    setPairingError(null);
    setPreviewPublishing(true);
    try {
      const sync = await syncSchedule(
        tournament,
        participants,
        matches,
        scopedGroups(),
        pairingPreview.plan
      );
      setPairingWarning(sync.pairing?.warning ?? null);
      setPairingPreview(null);
      await refresh();
    } catch (error) {
      setPairingError(error instanceof Error ? error.message : String(error));
    } finally {
      setPreviewPublishing(false);
    }
  };

  const persist = async (updated: Match) => {
    setSaving(updated.id);
    setPairingError(null);
    try {
      await updateMatch(updated);
      const merged = matches.map((m) => (m.id === updated.id ? updated : m));
      const scoped = merged.filter((m) => m.tournamentId === tournament.id);
      const sync = await resyncAfterResult(
        tournament,
        participants,
        scoped,
        groups.filter((g) => g.tournamentId === tournament.id)
      );
      setPairingWarning(sync.pairing?.warning ?? null);
      await refresh();
    } catch (error) {
      setPairingError(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(null);
    }
  };

  const assignedElsewhere = (matchId: string): Set<string> =>
    new Set(
      roundMatches
        .filter((m) => m.id !== matchId)
        .flatMap((m) => [m.participant1Id, m.participant2Id])
        .filter((pid): pid is string => Boolean(pid))
    );

  const participantOptions = (
    m: Match,
    current: string
  ): typeof participants => {
    const assigned = assignedElsewhere(m.id);
    return activeParticipants.filter(
      (p) => p.id === current || !assigned.has(p.id)
    );
  };

  const startEdit = (m: Match): void => {
    setEditingId(m.id);
    setDraftP1(m.participant1Id ?? '');
    setDraftP2(m.participant2Id ?? '');
  };

  const cancelEdit = (): void => {
    setEditingId(null);
    setDraftP1('');
    setDraftP2('');
  };

  const saveEdit = async (m: Match): Promise<void> => {
    if (!draftP1) return;
    const bye = draftP2 === '';
    const isTeam =
      tournament.format === 'team-swiss' ||
      tournament.format === 'team-round-robin';
    const byePoints = isTeam
      ? (tournament.teamByePoints ?? 2)
      : (tournament.byePoints ?? 1);
    await persist({
      ...m,
      participant1Id: draftP1,
      participant2Id: bye ? null : draftP2,
      participant1Score: bye ? byePoints : null,
      participant2Score: bye ? 0 : null,
      winnerId: bye && byePoints > 0 ? draftP1 : null,
      status: bye ? 'completed' : 'scheduled',
      sets: undefined,
      manual: true,
      byeType: bye
        ? m.participant2Id === null
          ? (m.byeType ?? 'pairing_allocated')
          : 'requested'
        : undefined,
    });
    cancelEdit();
  };

  const swapColors = async (m: Match): Promise<void> => {
    if (!m.participant1Id || !m.participant2Id) return;
    await persist({
      ...m,
      participant1Id: m.participant2Id,
      participant2Id: m.participant1Id,
      participant1Score: null,
      participant2Score: null,
      winnerId: null,
      status: 'scheduled',
      sets: undefined,
      manual: true,
    });
  };

  const score = async (m: Match, p1: number, p2: number) => {
    const draw = p1 === p2;
    await persist({
      ...m,
      participant1Score: p1,
      participant2Score: p2,
      winnerId: draw ? null : p1 > p2 ? m.participant1Id : m.participant2Id,
      status: 'completed',
      sets: undefined,
    });
  };

  const walkover = async (m: Match, winnerId: string) => {
    await persist({
      ...m,
      winnerId,
      status: 'walkover',
      participant1Score: null,
      participant2Score: null,
      sets: undefined,
    });
  };

  const venueReport = useMemo(
    () => tableConflicts(matches, activeRound, tournament.tableCount),
    [matches, activeRound, tournament.tableCount]
  );
  const venueConflictCount =
    venueReport.duplicates.length +
    venueReport.outOfRange.length +
    venueReport.doubleBooked.length;

  const assignTables = async (): Promise<void> => {
    setAssigningTables(true);
    try {
      const assignments = autoAssignTables(matches, activeRound, {
        startTable,
      });
      for (const assignment of assignments) {
        const match = matches.find((m) => m.id === assignment.matchId);
        if (!match) continue;
        await updateMatch({ ...match, table: assignment.table });
      }
    } finally {
      setAssigningTables(false);
    }
  };

  const setTable = async (m: Match, value: string): Promise<void> => {
    const parsed = value.trim() === '' ? undefined : Number(value);
    if (parsed !== undefined && (!Number.isInteger(parsed) || parsed < 1)) {
      return;
    }
    if ((m.table ?? undefined) === parsed) return;
    const next = { ...m };
    if (parsed === undefined) {
      delete next.table;
    } else {
      next.table = parsed;
    }
    await updateMatch(next);
  };

  // Swiss-Manager-style keyboard-first result entry: focus sits on the
  // next unfinished board; 1 = white win, 0 = black win, 5/d = draw,
  // arrow keys move between boards, entry auto-advances.
  roundMatchesRef.current = roundMatches;
  useEffect(() => {
    const playable = roundMatches.filter(
      (m) =>
        m.participant1Id &&
        m.participant2Id &&
        m.status !== 'completed' &&
        m.status !== 'walkover'
    );
    setKeyboardBoard((current) =>
      current && roundMatches.some((m) => m.id === current)
        ? current
        : (playable[0]?.id ?? null)
    );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeRound, matches]);

  useEffect(() => {
    const isEditableTarget = (target: EventTarget | null): boolean => {
      if (!(target instanceof HTMLElement)) return false;
      return ['INPUT', 'SELECT', 'TEXTAREA', 'BUTTON'].includes(target.tagName);
    };
    const onKeyDown = (event: KeyboardEvent): void => {
      if (editingId || isEditableTarget(event.target)) return;
      const rows = roundMatchesRef.current;
      const enterable = rows.filter(
        (m) => m.participant1Id && m.participant2Id
      );
      if (enterable.length === 0) return;
      const index = enterable.findIndex((m) => m.id === keyboardBoard);
      const current = enterable[index] ?? enterable[0];
      const advance = (after: string): void => {
        const rest = enterable
          .slice(enterable.findIndex((m) => m.id === after) + 1)
          .concat(
            enterable.slice(
              0,
              enterable.findIndex((m) => m.id === after)
            )
          )
          .find((m) => m.status !== 'completed' && m.status !== 'walkover');
        setKeyboardBoard(rest?.id ?? null);
      };
      const resultFor = (key: string): [number, number] | null => {
        if (key === '1') return [1, 0];
        if (key === '0') return [0, 1];
        if (key === '5' || key === 'd' || key === 'D') return [0.5, 0.5];
        return null;
      };
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        const step = event.key === 'ArrowDown' ? 1 : -1;
        const next =
          enterable[
            (Math.max(index, 0) + step + enterable.length) % enterable.length
          ];
        setKeyboardBoard(next.id);
        return;
      }
      const result = resultFor(event.key);
      if (!result || !current) return;
      event.preventDefault();
      void score(current, result[0], result[1]);
      advance(current.id);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [keyboardBoard, editingId]);

  if (rounds.length === 0) {
    return (
      <div className="text-base-content/50 py-8 text-center text-sm">
        {t('tournament.noMatches')}
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      {pairingEngineText && (
        <div
          className={`alert py-2 text-xs ${
            pairingEngineExact ? 'alert-success' : 'alert-warning'
          }`}
          data-testid="pairing-engine-indicator">
          <span>{pairingEngineText}</span>
        </div>
      )}
      {pairingWarning && (
        <div className="alert alert-warning py-2 text-xs" role="status">
          <span>{pairingWarning}</span>
        </div>
      )}
      {pairingError && (
        <div className="alert alert-error py-2 text-xs" role="alert">
          <span>{pairingError}</span>
        </div>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-base-content/60 text-sm">
          {t('pairings.selectRound')}:
        </span>
        {rounds.map((r) => (
          <button
            key={r}
            onClick={() => setRound(r)}
            className={`btn btn-sm ${
              r === activeRound ? 'btn-primary' : 'btn-ghost'
            }`}>
            {r}
          </button>
        ))}
        {canPairNext && (
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={previewLoading}
            onClick={() => void openPairingPreview()}>
            {previewLoading
              ? t('pairings.previewLoading')
              : t('tournament.pairNext')}
          </button>
        )}
        <span className="border-base-content/20 mx-1 border-l" />
        <label className="text-base-content/60 flex items-center gap-1 text-xs">
          {t('pairings.startTable')}
          <input
            type="number"
            min={1}
            className="input input-bordered input-xs w-14"
            value={startTable}
            onChange={(e) =>
              setStartTable(Math.max(1, Number(e.target.value) || 1))
            }
            aria-label={t('pairings.startTable')}
          />
        </label>
        <button
          type="button"
          className="btn btn-outline btn-sm"
          disabled={assigningTables}
          onClick={() => void assignTables()}>
          {t('pairings.assignTables')}
        </button>
        <Link
          href={`/projector?id=${tournament.id}`}
          target="_blank"
          className="btn btn-ghost btn-sm gap-1">
          <FiExternalLink size={13} />
          {t('projector.open')}
        </Link>
      </div>

      {venueConflictCount > 0 && (
        <div
          className="alert alert-warning py-2 text-xs"
          data-testid="venue-conflict-warning">
          <span>
            {t('pairings.tableConflicts')}{' '}
            {[
              venueReport.duplicates.length > 0
                ? `${venueReport.duplicates.length} ${t('pairings.duplicateTables')}`
                : null,
              venueReport.outOfRange.length > 0
                ? `${venueReport.outOfRange.length} ${t('pairings.outOfRangeTables')}`
                : null,
              venueReport.doubleBooked.length > 0
                ? `${venueReport.doubleBooked.length} ${t('pairings.doubleBooked')}`
                : null,
            ]
              .filter(Boolean)
              .join(' · ')}
          </span>
        </div>
      )}

      <div className="border-base-content/10 bg-base-200 overflow-x-auto rounded-2xl border">
        <table className="table-sm table w-full">
          <thead>
            <tr>
              <th className="w-8">#</th>
              <th className="text-left">{t('common.player')}</th>
              <th className="w-40 text-center">{t('pairings.enterResult')}</th>
              <th className="text-left">{t('common.player')}</th>
              <th className="w-24 text-center">{t('common.status')}</th>
              <th className="w-10" />
            </tr>
          </thead>
          <tbody>
            {roundMatches.map((m, i) => {
              const done = m.status === 'completed' || m.status === 'walkover';
              const pending = !m.participant1Id || !m.participant2Id;
              const isBye = m.participant2Id === null && done;
              return (
                <tr
                  key={m.id}
                  className={`${done ? '' : 'bg-base-300/40'} ${
                    keyboardBoard === m.id
                      ? 'outline-primary/60 outline-2 -outline-offset-2'
                      : ''
                  }`}
                  onClick={() => setKeyboardBoard(m.id)}>
                  <td className="text-center font-mono text-xs">
                    <input
                      type="number"
                      min={1}
                      key={`${m.id}-${m.table ?? i + 1}`}
                      defaultValue={m.table ?? i + 1}
                      className={`input input-ghost input-xs w-12 text-center font-mono ${
                        m.table == null ? 'text-base-content/50' : 'font-bold'
                      }`}
                      aria-label={t('projector.table')}
                      onBlur={(e) => void setTable(m, e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') e.currentTarget.blur();
                      }}
                    />
                  </td>
                  <td
                    className={`font-medium ${
                      m.winnerId !== null && m.winnerId === m.participant1Id
                        ? 'text-success'
                        : ''
                    }`}>
                    {editingId === m.id ? (
                      <select
                        value={draftP1}
                        onChange={(e) => setDraftP1(e.target.value)}
                        className="select select-bordered select-sm w-full max-w-44"
                        aria-label={t('match.manualPairing')}>
                        {participantOptions(m, draftP1).map((p) => (
                          <option key={p.id} value={p.id}>
                            {p.name}
                          </option>
                        ))}
                      </select>
                    ) : (
                      nameWithRating(m.participant1Id)
                    )}
                  </td>
                  <td className="text-center">
                    {editingId === m.id ? (
                      <div className="flex justify-center gap-1">
                        <button
                          className="btn btn-primary btn-xs"
                          disabled={!draftP1 || saving === m.id}
                          onClick={() => saveEdit(m)}>
                          {t('common.save')}
                        </button>
                        <button
                          className="btn btn-ghost btn-xs"
                          onClick={cancelEdit}>
                          {t('common.cancel')}
                        </button>
                      </div>
                    ) : isBye ? (
                      <span className="badge badge-sm badge-success">
                        {t('common.bye')}
                      </span>
                    ) : pending ? (
                      <span className="text-base-content/50 text-xs">
                        {t('pairings.pending')}
                      </span>
                    ) : done ? (
                      <span className="font-mono text-sm font-bold whitespace-nowrap">
                        {m.status === 'walkover'
                          ? 'W/O'
                          : `${m.participant1Score ?? '-'} : ${
                              m.participant2Score ?? '-'
                            }`}
                      </span>
                    ) : (
                      <div className="flex justify-center gap-1">
                        <button
                          className="btn btn-xs"
                          disabled={saving === m.id}
                          onClick={() => score(m, 1, 0)}>
                          1:0
                        </button>
                        <button
                          className="btn btn-xs"
                          disabled={saving === m.id}
                          onClick={() => score(m, 0.5, 0.5)}>
                          ½:½
                        </button>
                        <button
                          className="btn btn-xs"
                          disabled={saving === m.id}
                          onClick={() => score(m, 0, 1)}>
                          0:1
                        </button>
                      </div>
                    )}
                  </td>
                  <td
                    className={`font-medium ${
                      m.winnerId !== null && m.winnerId === m.participant2Id
                        ? 'text-success'
                        : ''
                    }`}>
                    {editingId === m.id ? (
                      <select
                        value={draftP2}
                        onChange={(e) => setDraftP2(e.target.value)}
                        className="select select-bordered select-sm w-full max-w-44"
                        aria-label={t('match.manualPairing')}>
                        <option value="">{t('match.bye')}</option>
                        {participantOptions(m, draftP2).map((p) => (
                          <option key={p.id} value={p.id}>
                            {p.name}
                          </option>
                        ))}
                      </select>
                    ) : isBye ? (
                      <span className="text-base-content/40">—</span>
                    ) : (
                      nameWithRating(m.participant2Id)
                    )}
                  </td>
                  <td className="text-center">
                    {done && !isBye && (
                      <div className="flex items-center justify-center gap-1">
                        <span
                          className={`badge badge-sm ${statusBadge[m.status]}`}>
                          {m.status === 'walkover'
                            ? 'W/O'
                            : t(statusKey[m.status])}
                        </span>
                        {m.status === 'completed' && (
                          <button
                            className="btn btn-ghost btn-xs"
                            disabled={saving === m.id}
                            onClick={() =>
                              persist({
                                ...m,
                                winnerId: null,
                                status: 'scheduled',
                                participant1Score: null,
                                participant2Score: null,
                              })
                            }>
                            ↺
                          </button>
                        )}
                      </div>
                    )}
                  </td>
                  <td className="text-center">
                    {!done && !pending && !isBye && (
                      <div className="flex items-center justify-end gap-0.5 whitespace-nowrap">
                        <button
                          className="btn btn-ghost btn-xs px-1"
                          title={t('match.editPairing')}
                          disabled={saving === m.id}
                          onClick={() => startEdit(m)}>
                          ✎
                        </button>
                        <button
                          className="btn btn-ghost btn-xs px-1"
                          title={t('match.swapColors')}
                          disabled={saving === m.id}
                          onClick={() => swapColors(m)}>
                          ⇄
                        </button>
                        <button
                          className="btn btn-ghost btn-xs px-1 font-mono"
                          title={`${t('common.walkover')}: ${name(m.participant1Id)}`}
                          disabled={saving === m.id}
                          onClick={() => walkover(m, m.participant1Id!)}>
                          +−
                        </button>
                        <button
                          className="btn btn-ghost btn-xs px-1 font-mono"
                          title={`${t('common.walkover')}: ${name(m.participant2Id)}`}
                          disabled={saving === m.id}
                          onClick={() => walkover(m, m.participant2Id!)}>
                          −+
                        </button>
                        <Link
                          href={`/match?id=${m.id}`}
                          className="btn btn-ghost btn-xs px-1"
                          title={t('match.detail')}>
                          <FiExternalLink />
                        </Link>
                      </div>
                    )}
                    {done && !isBye && (
                      <Link
                        href={`/match?id=${m.id}`}
                        className="btn btn-ghost btn-xs"
                        title={t('match.detail')}>
                        <FiExternalLink />
                      </Link>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {pairingPreview && (
        <PairingPreviewModal
          preview={pairingPreview}
          participantNames={participantNames}
          publishing={previewPublishing}
          onCancel={() => setPairingPreview(null)}
          onPublish={() => void publishPairingPreview()}
        />
      )}
    </div>
  );
};
