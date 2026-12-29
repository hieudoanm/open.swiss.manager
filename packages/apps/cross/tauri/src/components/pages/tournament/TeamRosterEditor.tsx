import type { FC } from 'react';
import type { TeamPlayer } from '@/types';
import { legacyTeamPlayerId } from '@/lib/team-model';
import { useI18n } from '@/lib/i18n';

interface TeamRosterEditorProps {
  participantId: string;
  roster: TeamPlayer[];
  boardCount: number;
  errors: string[];
  saving: boolean;
  onChange: (roster: TeamPlayer[]) => void;
  onSave: () => void;
  onCancel: () => void;
}

const numberValue = (value: string): number | undefined => {
  if (!value.trim()) return undefined;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : undefined;
};

const textValue = (value: string): string | undefined =>
  value.trim() || undefined;

export const TeamRosterEditor: FC<TeamRosterEditorProps> = ({
  participantId,
  roster,
  boardCount,
  errors,
  saving,
  onChange,
  onSave,
  onCancel,
}) => {
  const { t } = useI18n();

  const update = (index: number, patch: Partial<TeamPlayer>): void => {
    onChange(
      roster.map((player, playerIndex) =>
        playerIndex === index ? { ...player, ...patch } : player
      )
    );
  };

  const add = (): void => {
    const board = roster.length + 1;
    onChange([
      ...roster,
      {
        id:
          typeof crypto !== 'undefined' && 'randomUUID' in crypto
            ? crypto.randomUUID()
            : legacyTeamPlayerId(participantId, board),
        name: '',
        boardNumber: board,
        active: true,
      },
    ]);
  };

  const remove = (index: number): void => {
    onChange(roster.filter((_, playerIndex) => playerIndex !== index));
  };

  const renumber = (): void => {
    // Board numbers describe the active lineup. Inactive historical entries
    // keep the board they occupied so substitutions remain auditable and may
    // share that board with their active replacement.
    let board = 0;
    onChange(
      roster.map((player) =>
        player.active ? { ...player, boardNumber: (board += 1) } : player
      )
    );
  };

  return (
    <div className="border-base-content/10 bg-base-200 rounded-xl border p-3">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
        <div>
          <h4 className="text-sm font-semibold">{t('players.roster')}</h4>
          <p className="text-base-content/60 text-xs">
            {t('players.structuredRosterHint')}
          </p>
        </div>
        <div className="flex gap-1">
          <button
            type="button"
            onClick={renumber}
            className="btn btn-neutral btn-xs">
            {t('players.renumberBoards')}
          </button>
          <button
            type="button"
            onClick={add}
            className="btn btn-primary btn-soft btn-xs">
            {t('players.addRosterPlayer')}
          </button>
        </div>
      </div>

      <div className="flex flex-col gap-2">
        {roster.map((player, index) => (
          <div
            key={player.id || index}
            className="border-base-content/10 bg-base-100 rounded-lg border p-2">
            <div className="grid items-end gap-2 md:grid-cols-[4.5rem_minmax(10rem,1.5fr)_5rem_6rem_6rem_5rem_2rem]">
              <label className="form-control">
                <span className="label-text text-xs">
                  {t('players.boardNumber')}
                </span>
                <input
                  type="number"
                  min={1}
                  className="input input-bordered input-xs"
                  value={player.boardNumber ?? ''}
                  onChange={(event) =>
                    update(index, {
                      boardNumber: numberValue(event.target.value),
                    })
                  }
                  aria-label={`${t('players.boardNumber')} ${index + 1}`}
                />
              </label>
              <label className="form-control">
                <span className="label-text text-xs">{t('common.player')}</span>
                <input
                  type="text"
                  className="input input-bordered input-xs"
                  value={player.name}
                  onChange={(event) =>
                    update(index, { name: event.target.value })
                  }
                  aria-label={`${t('common.player')} ${index + 1}`}
                />
              </label>
              <label className="form-control">
                <span className="label-text text-xs">{t('players.title')}</span>
                <input
                  type="text"
                  className="input input-bordered input-xs"
                  value={player.title ?? ''}
                  onChange={(event) =>
                    update(index, { title: textValue(event.target.value) })
                  }
                />
              </label>
              <label className="form-control">
                <span className="label-text text-xs">
                  {t('players.rating')}
                </span>
                <input
                  type="number"
                  min={0}
                  className="input input-bordered input-xs"
                  value={player.rating ?? ''}
                  onChange={(event) =>
                    update(index, { rating: numberValue(event.target.value) })
                  }
                />
              </label>
              <label className="form-control">
                <span className="label-text text-xs">
                  {t('players.fideId')}
                </span>
                <input
                  type="number"
                  min={0}
                  className="input input-bordered input-xs"
                  value={player.fideId ?? ''}
                  onChange={(event) =>
                    update(index, { fideId: numberValue(event.target.value) })
                  }
                />
              </label>
              <label className="form-control">
                <span className="label-text text-xs">
                  {t('players.active')}
                </span>
                <input
                  type="checkbox"
                  className="checkbox checkbox-xs self-center"
                  checked={player.active ?? true}
                  onChange={(event) =>
                    update(index, { active: event.target.checked })
                  }
                />
              </label>
              <button
                type="button"
                onClick={() => remove(index)}
                className="btn btn-ghost btn-xs"
                aria-label={`${t('common.delete')} ${player.name || index + 1}`}>
                ×
              </button>
            </div>
            <details className="mt-2">
              <summary className="text-base-content/60 cursor-pointer text-xs">
                {t('players.rosterIdentityDetails')}
              </summary>
              <div className="mt-2 grid gap-2 md:grid-cols-3 lg:grid-cols-4">
                <label className="form-control">
                  <span className="label-text text-xs">
                    {t('players.birthDate')}
                  </span>
                  <input
                    type="text"
                    className="input input-bordered input-xs"
                    value={player.birthDate ?? ''}
                    onChange={(event) =>
                      update(index, {
                        birthDate: textValue(event.target.value),
                      })
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text text-xs">
                    {t('create.federation')}
                  </span>
                  <input
                    type="text"
                    className="input input-bordered input-xs"
                    value={player.federation ?? ''}
                    onChange={(event) =>
                      update(index, {
                        federation: textValue(event.target.value),
                      })
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text text-xs">{t('players.sex')}</span>
                  <select
                    className="select select-bordered select-xs"
                    value={player.sex ?? ''}
                    onChange={(event) =>
                      update(index, { sex: textValue(event.target.value) })
                    }>
                    <option value="">—</option>
                    <option value="m">m</option>
                    <option value="w">w</option>
                  </select>
                </label>
                <label className="form-control">
                  <span className="label-text text-xs">
                    {t('players.club')}
                  </span>
                  <input
                    type="text"
                    className="input input-bordered input-xs"
                    value={player.club ?? ''}
                    onChange={(event) =>
                      update(index, { club: textValue(event.target.value) })
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text text-xs">
                    {t('players.nationalRating')}
                  </span>
                  <input
                    type="number"
                    min={0}
                    className="input input-bordered input-xs"
                    value={player.nationalRating ?? ''}
                    onChange={(event) =>
                      update(index, {
                        nationalRating: numberValue(event.target.value),
                      })
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text text-xs">
                    {t('players.nationalId')}
                  </span>
                  <input
                    type="text"
                    className="input input-bordered input-xs"
                    value={player.nationalId ?? ''}
                    onChange={(event) =>
                      update(index, {
                        nationalId: textValue(event.target.value),
                      })
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text text-xs">
                    {t('players.region')}
                  </span>
                  <input
                    type="text"
                    className="input input-bordered input-xs"
                    value={player.region ?? ''}
                    onChange={(event) =>
                      update(index, {
                        region: textValue(event.target.value),
                      })
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text text-xs">
                    {t('players.chessResultsUid')}
                  </span>
                  <input
                    type="number"
                    min={0}
                    className="input input-bordered input-xs"
                    value={player.chessResultsUid ?? ''}
                    onChange={(event) =>
                      update(index, {
                        chessResultsUid: numberValue(event.target.value),
                      })
                    }
                  />
                </label>
              </div>
            </details>
          </div>
        ))}
      </div>

      {roster.filter((player) => player.active).length < boardCount && (
        <p className="text-warning mt-2 text-xs">
          {t('players.rosterIncomplete', {
            count: String(roster.filter((player) => player.active).length),
            boards: String(boardCount),
          })}
        </p>
      )}
      {errors.length > 0 && (
        <div className="alert alert-error mt-2 py-2 text-xs">
          <ul>
            {errors.map((error) => (
              <li key={error}>{error}</li>
            ))}
          </ul>
        </div>
      )}

      <div className="mt-3 flex gap-2">
        <button
          type="button"
          onClick={onSave}
          className="btn btn-primary btn-xs"
          disabled={saving}>
          {saving ? (
            <span className="loading loading-spinner loading-xs" />
          ) : (
            t('common.save')
          )}
        </button>
        <button
          type="button"
          onClick={onCancel}
          className="btn btn-ghost btn-xs"
          disabled={saving}>
          {t('common.cancel')}
        </button>
      </div>
    </div>
  );
};
