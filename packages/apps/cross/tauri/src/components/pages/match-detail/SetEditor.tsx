import type { FC } from 'react';
import { useI18n } from '@/lib/i18n';
import type { TeamPlayer } from '@/types';
import type { SideBoardResultKind } from '@/lib/team-model';

export interface SetRow {
  p1Score: string;
  p2Score: string;
  /** Match-sheet board number; preserved when a middle row is removed/re-added. */
  board?: number;
  /** Side-oriented board-result kind used by the editor. */
  resultKind?: SideBoardResultKind;
  /** Stable board-player identity when the roster is structured. */
  p1PlayerId?: string;
  p2PlayerId?: string;
  /** Display/legacy board-player name mirror. */
  p1Player?: string;
  p2Player?: string;
  /** Annotation-preserving SAN movetext for this independent board game. */
  movesPgn?: string;
}

interface SetEditorProps {
  sets: SetRow[];
  maxSets: number;
  onSetsChange: (sets: SetRow[]) => void;
  onSave: () => void;
  saving: boolean;
  /** Team chess board-sheet entry: board player names plus 1/0.5/0 results. */
  boardMode?: boolean;
  participant1Roster?: TeamPlayer[];
  participant2Roster?: TeamPlayer[];
  /** swiss-core roster/board-sheet validation diagnostics. */
  errors?: string[];
}

export const SetEditor: FC<SetEditorProps> = ({
  sets,
  maxSets,
  onSetsChange,
  onSave,
  saving,
  boardMode = false,
  participant1Roster = [],
  participant2Roster = [],
  errors = [],
}) => {
  const { t } = useI18n();
  const update = (
    index: number,
    field:
      | 'p1Score'
      | 'p2Score'
      | 'p1Player'
      | 'p2Player'
      | 'p1PlayerId'
      | 'p2PlayerId'
      | 'resultKind'
      | 'movesPgn',
    value: string
  ): void => {
    const next = sets.map((set, i) =>
      i === index ? { ...set, [field]: value } : set
    );
    onSetsChange(next);
  };

  const updateResultKind = (index: number, value: string): void => {
    const resultKind = value as SideBoardResultKind;
    const scorePatch =
      resultKind === 'p1_forfeit_win'
        ? { p1Score: '1', p2Score: '0' }
        : resultKind === 'p2_forfeit_win'
          ? { p1Score: '0', p2Score: '1' }
          : resultKind === 'double_forfeit'
            ? { p1Score: '0', p2Score: '0' }
            : {};
    const next = sets.map((set, i) =>
      i === index ? { ...set, resultKind, ...scorePatch } : set
    );
    onSetsChange(next);
  };

  // New lineups should use active players. An inactive player remains
  // selectable only when it is already the occupant of the row being edited,
  // so correcting a historical sheet does not erase its stable identity.
  const rosterOptions = (
    roster: TeamPlayer[],
    selectedId?: string
  ): TeamPlayer[] =>
    roster.filter((player) => player.active || player.id === selectedId);

  const updatePlayer = (
    index: number,
    side: 1 | 2,
    roster: TeamPlayer[],
    id: string
  ): void => {
    const player = roster.find((entry) => entry.id === id);
    const next = sets.map((set, i) =>
      i === index
        ? {
            ...set,
            [side === 1 ? 'p1PlayerId' : 'p2PlayerId']: id,
            [side === 1 ? 'p1Player' : 'p2Player']: player?.name ?? '',
          }
        : set
    );
    onSetsChange(next);
  };

  const add = (): void => {
    let board = 1;
    if (boardMode) {
      const used = new Set(sets.map((set, index) => set.board ?? index + 1));
      while (used.has(board) && board <= maxSets) board += 1;
    } else {
      board = sets.length + 1;
    }
    onSetsChange([
      ...sets,
      boardMode
        ? {
            board,
            p1Score: '',
            p2Score: '',
            resultKind: 'played',
            p1Player: '',
            p2Player: '',
          }
        : { p1Score: '', p2Score: '' },
    ]);
  };

  const remove = (index: number): void => {
    onSetsChange(sets.filter((_, i) => i !== index));
  };

  return (
    <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
      <h3 className="mb-3 text-sm font-medium">
        {boardMode
          ? t('match.teamSheet', { n: String(maxSets) })
          : t('match.setsBestOf', { n: String(maxSets) })}
      </h3>
      <div className="flex flex-col gap-2">
        {sets.map((set, i) => {
          const board = set.board ?? i + 1;
          return (
            <div key={`${board}-${i}`} className="flex flex-col gap-1">
              <div
                className={`grid items-center gap-2 ${
                  boardMode
                    ? 'grid-cols-[2.5rem_minmax(0,1fr)_4rem_1.5rem_4rem_8rem_minmax(0,1fr)_2rem]'
                    : 'flex'
                }`}>
                <span className="text-base-content/50 w-10 text-xs">
                  {boardMode
                    ? `${t('match.board')} ${board}`
                    : `${t('match.set')} ${i + 1}`}
                </span>
                {boardMode && (
                  <>
                    {participant1Roster.length > 0 ? (
                      <select
                        value={set.p1PlayerId ?? ''}
                        onChange={(e) =>
                          updatePlayer(i, 1, participant1Roster, e.target.value)
                        }
                        className="select select-bordered select-sm min-w-0"
                        aria-label={`Board ${board} player 1`}>
                        <option value="">{t('common.player')}</option>
                        {rosterOptions(participant1Roster, set.p1PlayerId).map(
                          (player) => (
                            <option key={player.id} value={player.id}>
                              {player.boardNumber
                                ? `${player.boardNumber}. `
                                : ''}
                              {player.name}
                            </option>
                          )
                        )}
                      </select>
                    ) : (
                      <input
                        type="text"
                        value={set.p1Player ?? ''}
                        onChange={(e) => update(i, 'p1Player', e.target.value)}
                        placeholder={t('common.player')}
                        className="input input-bordered input-sm min-w-0"
                        aria-label={`Board ${board} player 1`}
                      />
                    )}
                  </>
                )}
                <input
                  type="number"
                  value={set.p1Score}
                  onChange={(e) => update(i, 'p1Score', e.target.value)}
                  placeholder="0"
                  className="input input-bordered input-sm w-16 text-center"
                  min={0}
                  max={boardMode ? 1 : undefined}
                  step={boardMode ? 0.5 : 1}
                  aria-label={`${boardMode ? `Board ${board}` : `Game ${i + 1}`} player 1 score`}
                />
                <span className="text-base-content/50 font-mono text-xs">
                  :
                </span>
                <input
                  type="number"
                  value={set.p2Score}
                  onChange={(e) => update(i, 'p2Score', e.target.value)}
                  placeholder="0"
                  className="input input-bordered input-sm w-16 text-center"
                  min={0}
                  max={boardMode ? 1 : undefined}
                  step={boardMode ? 0.5 : 1}
                  aria-label={`${boardMode ? `Board ${board}` : `Game ${i + 1}`} player 2 score`}
                />
                {boardMode && (
                  <select
                    value={set.resultKind ?? 'played'}
                    onChange={(e) => updateResultKind(i, e.target.value)}
                    className="select select-bordered select-sm min-w-0"
                    aria-label={`Board ${board} result kind`}>
                    <option value="played">
                      {t('match.boardResultPlayed')}
                    </option>
                    <option value="p1_forfeit_win">
                      {t('match.boardResultP1ForfeitWin')}
                    </option>
                    <option value="p2_forfeit_win">
                      {t('match.boardResultP2ForfeitWin')}
                    </option>
                    <option value="double_forfeit">
                      {t('match.boardResultDoubleForfeit')}
                    </option>
                  </select>
                )}
                {boardMode && (
                  <>
                    {participant2Roster.length > 0 ? (
                      <select
                        value={set.p2PlayerId ?? ''}
                        onChange={(e) =>
                          updatePlayer(i, 2, participant2Roster, e.target.value)
                        }
                        className="select select-bordered select-sm min-w-0"
                        aria-label={`Board ${board} player 2`}>
                        <option value="">{t('common.player')}</option>
                        {rosterOptions(participant2Roster, set.p2PlayerId).map(
                          (player) => (
                            <option key={player.id} value={player.id}>
                              {player.boardNumber
                                ? `${player.boardNumber}. `
                                : ''}
                              {player.name}
                            </option>
                          )
                        )}
                      </select>
                    ) : (
                      <input
                        type="text"
                        value={set.p2Player ?? ''}
                        onChange={(e) => update(i, 'p2Player', e.target.value)}
                        placeholder={t('common.player')}
                        className="input input-bordered input-sm min-w-0"
                        aria-label={`Board ${board} player 2`}
                      />
                    )}
                  </>
                )}
                <button
                  type="button"
                  onClick={() => remove(i)}
                  className="btn btn-ghost btn-xs">
                  ×
                </button>
              </div>
              {boardMode && (
                <details className="ml-10">
                  <summary className="text-base-content/60 cursor-pointer text-xs">
                    {t('match.boardMovesOptional')}
                  </summary>
                  <textarea
                    value={set.movesPgn ?? ''}
                    onChange={(e) => update(i, 'movesPgn', e.target.value)}
                    className="textarea textarea-bordered textarea-sm mt-1 w-full font-mono"
                    rows={2}
                    aria-label={`Board ${board} moves`}
                    placeholder="1. e4 e5 2. Nf3 Nc6"
                  />
                </details>
              )}
            </div>
          );
        })}
        {sets.length < maxSets && (
          <button
            type="button"
            onClick={add}
            className="btn btn-neutral btn-xs w-fit">
            {boardMode ? t('match.addBoard') : t('match.addSet')}
          </button>
        )}
      </div>
      {errors.length > 0 && (
        <div className="alert alert-error mt-3 py-2 text-sm" role="alert">
          <div>
            <div className="font-medium">
              {t('match.boardValidationFailed')}
            </div>
            <ul className="list-disc pl-5">
              {errors.map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
          </div>
        </div>
      )}
      <button
        onClick={onSave}
        className="btn btn-primary btn-sm mt-3"
        disabled={saving}>
        {saving ? (
          <span className="loading loading-spinner loading-sm" />
        ) : (
          t('common.save')
        )}
      </button>
    </div>
  );
};
