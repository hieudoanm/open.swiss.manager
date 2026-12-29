import type { FC } from 'react';
import { useMemo, useState } from 'react';
import { useI18n } from '@/lib/i18n';
import type {
  RatingParticipantRefreshRow,
  RatingRefreshParticipant,
} from '@/lib/rating-library';

interface RatingRefreshPreviewModalProps<T extends RatingRefreshParticipant> {
  rows: RatingParticipantRefreshRow<T>[];
  overwriteIdentifiers: boolean;
  applying: boolean;
  replanning: boolean;
  onOverwriteIdentifiersChange: (overwrite: boolean) => void | Promise<void>;
  onApply: () => void | Promise<void>;
  onClose: () => void;
}

const changeText = (change: {
  field: string;
  before?: string;
  after?: string;
}): string =>
  `${change.field}: ${change.before ?? '—'} → ${change.after ?? '—'}`;

export const RatingRefreshPreviewModal = <T extends RatingRefreshParticipant>({
  rows,
  overwriteIdentifiers,
  applying,
  replanning,
  onOverwriteIdentifiersChange,
  onApply,
  onClose,
}: RatingRefreshPreviewModalProps<T>): ReturnType<FC> => {
  const { t } = useI18n();
  const [filter, setFilter] = useState<'actionable' | 'all'>('actionable');
  const summary = useMemo(
    () => ({
      updated: rows.filter((row) => row.status === 'updated').length,
      unchanged: rows.filter((row) => row.status === 'unchanged').length,
      ambiguous: rows.filter((row) => row.status === 'ambiguous').length,
      unmatched: rows.filter((row) => row.status === 'unmatched').length,
      conflicts: rows.reduce((count, row) => count + row.conflicts.length, 0),
    }),
    [rows]
  );
  const visibleRows = useMemo(() => {
    if (filter === 'all') return rows;
    return rows.filter(
      (row) =>
        row.status === 'updated' ||
        row.status === 'ambiguous' ||
        row.conflicts.length > 0
    );
  }, [rows, filter]);

  return (
    <div className="modal modal-open" role="dialog" aria-modal="true">
      <div className="modal-box flex max-h-[85vh] max-w-4xl flex-col gap-3">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h3 className="text-lg font-bold">
              {t('players.ratingRefreshPreview')}
            </h3>
            <p className="text-base-content/60 text-sm">
              {t('players.ratingRefreshSummary', {
                updated: String(summary.updated),
                unchanged: String(summary.unchanged),
                ambiguous: String(summary.ambiguous),
                unmatched: String(summary.unmatched),
                conflicts: String(summary.conflicts),
              })}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={onClose}
            aria-label={t('common.close')}>
            ✕
          </button>
        </div>
        <div className="flex flex-wrap items-center gap-3 text-sm">
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              className="checkbox checkbox-sm"
              checked={overwriteIdentifiers}
              disabled={replanning || applying}
              onChange={(event) =>
                void onOverwriteIdentifiersChange(event.target.checked)
              }
            />
            {t('players.overwriteRatingIdentifiers')}
          </label>
          <div className="join">
            <button
              type="button"
              className={`btn btn-xs join-item ${filter === 'actionable' ? 'btn-active' : ''}`}
              onClick={() => setFilter('actionable')}>
              {t('players.ratingPreviewActionable')}
            </button>
            <button
              type="button"
              className={`btn btn-xs join-item ${filter === 'all' ? 'btn-active' : ''}`}
              onClick={() => setFilter('all')}>
              {t('players.ratingPreviewAll')}
            </button>
          </div>
          {replanning && (
            <span className="text-base-content/60">
              {t('players.preparingRatingPreview')}
            </span>
          )}
        </div>
        {summary.conflicts > 0 && !overwriteIdentifiers && (
          <div className="alert alert-warning py-2 text-sm">
            {t('players.ratingIdentifierConflictWarning', {
              count: String(summary.conflicts),
            })}
          </div>
        )}
        <div className="border-base-content/10 divide-base-content/10 min-h-0 flex-1 divide-y overflow-y-auto rounded-lg border">
          {visibleRows.map((row, rowIndex) => (
            <div
              key={`${row.participant.name}-${rowIndex}`}
              className="px-3 py-2 text-sm">
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{row.participant.name}</span>
                <span
                  className={`badge badge-xs ${
                    row.status === 'updated'
                      ? 'badge-success'
                      : row.status === 'ambiguous'
                        ? 'badge-warning'
                        : row.status === 'unmatched'
                          ? 'badge-ghost'
                          : 'badge-neutral'
                  }`}>
                  {t(`players.ratingRefreshStatus.${row.status}`)}
                </span>
                {row.matchKind && (
                  <span className="text-base-content/50 text-xs">
                    {t(`players.ratingMatchKind.${row.matchKind}`)}
                    {row.matchedEntryName ? ` · ${row.matchedEntryName}` : ''}
                  </span>
                )}
                {row.candidateCount > 1 && (
                  <span className="text-warning text-xs">
                    {t('players.ratingCandidateCount', {
                      count: String(row.candidateCount),
                    })}
                  </span>
                )}
              </div>
              {row.changes.length > 0 && (
                <div className="text-base-content/70 mt-1 flex flex-wrap gap-x-3 gap-y-1 text-xs">
                  {row.changes.map((change) => (
                    <span key={`${row.participant.name}-${change.field}`}>
                      {changeText(change)}
                    </span>
                  ))}
                </div>
              )}
              {row.conflicts.length > 0 && (
                <div className="text-warning mt-1 flex flex-wrap gap-x-3 gap-y-1 text-xs">
                  {row.conflicts.map((change) => (
                    <span
                      key={`${row.participant.name}-conflict-${change.field}`}>
                      {t('players.ratingIdentifierPreserved')}:{' '}
                      {changeText(change)}
                    </span>
                  ))}
                </div>
              )}
            </div>
          ))}
          {visibleRows.length === 0 && (
            <div className="text-base-content/50 px-3 py-4 text-sm">
              {t('players.ratingPreviewEmpty')}
            </div>
          )}
        </div>
        <div className="modal-action mt-0">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            {t('common.cancel')}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={summary.updated === 0 || applying || replanning}
            onClick={() => void onApply()}>
            {applying
              ? t('players.applyingRatingRefresh')
              : t('players.applyRatingRefresh', {
                  count: String(summary.updated),
                })}
          </button>
        </div>
      </div>
    </div>
  );
};
