import type { FC } from 'react';
import { useState, useRef } from 'react';
import { useData } from '@/providers/DataProvider';
import { importParticipantsFromCSV, readFileAsText } from '@/lib/import';
import { useI18n } from '@/lib/i18n';
import { swissImportPlayers } from '@/lib/swiss';

interface ParticipantsViewProps {
  tournament: ReturnType<typeof useData>['tournaments'][number];
  participants: ReturnType<typeof useData>['participants'];
  matches?: ReturnType<typeof useData>['matches'];
}

const nameKey = (name: string): string =>
  name
    .toLocaleLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim()
    .split(/\s+/)
    .sort()
    .join(' ');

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
});

const optionalNumber = (value: string): number | undefined => {
  const parsed = Number.parseInt(value, 10);
  return value.trim() && Number.isFinite(parsed) && parsed >= 0
    ? parsed
    : undefined;
};

const optionalText = (value: string): string | undefined =>
  value.trim() || undefined;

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
    deleteParticipant,
  } = useData();
  const csvInputRef = useRef<HTMLInputElement>(null);
  const ratingInputRef = useRef<HTMLInputElement>(null);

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
  const [rosterText, setRosterText] = useState('');
  const [detailsEditingId, setDetailsEditingId] = useState<string | null>(null);
  const [detailsDraft, setDetailsDraft] = useState<ParticipantDraft | null>(
    null
  );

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
      withdrawnRound: active ? Math.max(1, currentRound) : undefined,
    });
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
            (candidate) => nameKey(candidate.name) === nameKey(p.name)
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
    setRosterText((participant.roster ?? []).join('\n'));
  };

  const saveRosterEdit = async (
    participant: ReturnType<typeof useData>['participants'][number]
  ): Promise<void> => {
    const roster = rosterText
      .split('\n')
      .map((name) => name.trim())
      .filter(Boolean);
    await updateParticipant({
      ...participant,
      roster: roster.length > 0 ? roster : undefined,
    });
    setRosterEditingId(null);
    setRosterText('');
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
          accept=".csv,.xml,.trf,.txt"
          onChange={handleImportRatingList}
          className="hidden"
          aria-label="Import rating list"
        />
        {matches.length === 0 && participants.length >= 2 && (
          <button
            onClick={() => setShowSplit(!showSplit)}
            className="btn btn-ghost btn-sm">
            {t('players.split')}
          </button>
        )}
      </div>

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

      <div className="flex flex-col gap-2">
        {participants.map((p) => (
          <div key={p.id} className="flex flex-col gap-2">
            <div className="border-base-content/10 bg-base-200 flex items-center justify-between rounded-xl border p-3">
              <div className="flex items-center gap-3">
                <span className="font-mono text-sm">#{p.seed ?? '-'}</span>
                <span
                  className={`text-sm font-medium ${
                    (p.active ?? true) ? '' : 'line-through opacity-60'
                  }`}>
                  {p.name}
                </span>
                {!(p.active ?? true) && (
                  <span className="badge badge-xs badge-error">
                    {t('players.withdrawn')}
                  </span>
                )}
                {p.rating && (
                  <span className="text-base-content/50 font-mono text-xs">
                    {p.rating}
                  </span>
                )}
                {isTeamTournament && (
                  <span className="badge badge-xs badge-neutral">
                    {t('players.rosterCount', {
                      count: String(p.roster?.length ?? 0),
                    })}
                  </span>
                )}
              </div>
              <div className="flex gap-1">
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
            </div>
            {detailsEditingId === p.id && detailsDraft && (
              <div className="border-base-content/10 bg-base-200 rounded-xl border p-3">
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
            )}
            {rosterEditingId === p.id && (
              <div className="border-base-content/10 bg-base-200 rounded-xl border p-3">
                <label className="text-sm font-medium">
                  {t('players.rosterHint')}
                </label>
                <textarea
                  value={rosterText}
                  onChange={(e) => setRosterText(e.target.value)}
                  className="textarea textarea-bordered mt-1 w-full"
                  rows={Math.max(4, tournament.boardCount ?? 4)}
                  aria-label={t('players.roster')}
                />
                <div className="mt-2 flex gap-2">
                  <button
                    onClick={() => saveRosterEdit(p)}
                    className="btn btn-primary btn-xs">
                    {t('common.save')}
                  </button>
                  <button
                    onClick={() => setRosterEditingId(null)}
                    className="btn btn-ghost btn-xs">
                    {t('common.cancel')}
                  </button>
                </div>
              </div>
            )}
          </div>
        ))}
      </div>

      {participants.length === 0 && (
        <div className="text-base-content/50 py-8 text-center text-sm">
          {t('players.empty')}
        </div>
      )}
    </div>
  );
};
