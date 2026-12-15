import type { FC } from 'react';
import { useI18n } from '@/lib/i18n';

export interface SetRow {
  p1Score: string;
  p2Score: string;
  p1Player?: string;
  p2Player?: string;
}

interface SetEditorProps {
  sets: SetRow[];
  maxSets: number;
  onSetsChange: (sets: SetRow[]) => void;
  onSave: () => void;
  saving: boolean;
  /** Team chess board-sheet entry: board player names plus 1/0.5/0 results. */
  boardMode?: boolean;
  participant1Roster?: string[];
  participant2Roster?: string[];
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
}) => {
  const { t } = useI18n();
  const update = (
    index: number,
    field: 'p1Score' | 'p2Score' | 'p1Player' | 'p2Player',
    value: string
  ): void => {
    const next = sets.map((set, i) =>
      i === index ? { ...set, [field]: value } : set
    );
    onSetsChange(next);
  };

  const add = (): void => {
    onSetsChange([
      ...sets,
      boardMode
        ? { p1Score: '', p2Score: '', p1Player: '', p2Player: '' }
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
        {sets.map((set, i) => (
          <div
            key={i}
            className={`grid items-center gap-2 ${
              boardMode
                ? 'grid-cols-[2.5rem_minmax(0,1fr)_4rem_1.5rem_4rem_minmax(0,1fr)_2rem]'
                : 'flex'
            }`}>
            <span className="text-base-content/50 w-10 text-xs">
              {boardMode
                ? `${t('match.board')} ${i + 1}`
                : `${t('match.set')} ${i + 1}`}
            </span>
            {boardMode && (
              <>
                <input
                  type="text"
                  value={set.p1Player ?? ''}
                  onChange={(e) => update(i, 'p1Player', e.target.value)}
                  placeholder={t('common.player')}
                  className="input input-bordered input-sm min-w-0"
                  list={`team-sheet-p1-${i}`}
                  aria-label={`Board ${i + 1} player 1`}
                />
                <datalist id={`team-sheet-p1-${i}`}>
                  {participant1Roster.map((name) => (
                    <option key={name} value={name} />
                  ))}
                </datalist>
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
              aria-label={`${boardMode ? `Board ${i + 1}` : `Game ${i + 1}`} player 1 score`}
            />
            <span className="text-base-content/50 font-mono text-xs">:</span>
            <input
              type="number"
              value={set.p2Score}
              onChange={(e) => update(i, 'p2Score', e.target.value)}
              placeholder="0"
              className="input input-bordered input-sm w-16 text-center"
              min={0}
              max={boardMode ? 1 : undefined}
              step={boardMode ? 0.5 : 1}
              aria-label={`${boardMode ? `Board ${i + 1}` : `Game ${i + 1}`} player 2 score`}
            />
            {boardMode && (
              <>
                <input
                  type="text"
                  value={set.p2Player ?? ''}
                  onChange={(e) => update(i, 'p2Player', e.target.value)}
                  placeholder={t('common.player')}
                  className="input input-bordered input-sm min-w-0"
                  list={`team-sheet-p2-${i}`}
                  aria-label={`Board ${i + 1} player 2`}
                />
                <datalist id={`team-sheet-p2-${i}`}>
                  {participant2Roster.map((name) => (
                    <option key={name} value={name} />
                  ))}
                </datalist>
              </>
            )}
            <button
              type="button"
              onClick={() => remove(i)}
              className="btn btn-ghost btn-xs">
              ×
            </button>
          </div>
        ))}
        {sets.length < maxSets && (
          <button
            type="button"
            onClick={add}
            className="btn btn-neutral btn-xs w-fit">
            {boardMode ? t('match.addBoard') : t('match.addSet')}
          </button>
        )}
      </div>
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
