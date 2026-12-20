import type { FC } from 'react';
import { useI18n } from '@/lib/i18n';
import type { SwissPgnDiagnostic } from '@/lib/swiss-types';

interface ScoreEditorProps {
  score1: string;
  score2: string;
  movesPgn: string;
  onScore1Change: (value: string) => void;
  onScore2Change: (value: string) => void;
  onMovesPgnChange: (value: string) => void;
  onSave: () => void;
  saving: boolean;
  diagnostics: SwissPgnDiagnostic[];
}

export const ScoreEditor: FC<ScoreEditorProps> = ({
  score1,
  score2,
  movesPgn,
  onScore1Change,
  onScore2Change,
  onMovesPgnChange,
  onSave,
  saving,
  diagnostics,
}) => {
  const { t } = useI18n();
  return (
    <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
      <h3 className="mb-3 text-sm font-medium">{t('match.score')}</h3>
      <div className="flex items-center gap-3">
        <input
          type="number"
          value={score1}
          onChange={(e) => onScore1Change(e.target.value)}
          placeholder="0"
          className="input input-bordered input-sm w-20 text-center"
          min={0}
        />
        <span className="text-base-content/50 font-mono">:</span>
        <input
          type="number"
          value={score2}
          onChange={(e) => onScore2Change(e.target.value)}
          placeholder="0"
          className="input input-bordered input-sm w-20 text-center"
          min={0}
        />
        <button
          onClick={onSave}
          className="btn btn-primary btn-sm"
          disabled={saving}>
          {saving ? (
            <span className="loading loading-spinner loading-sm" />
          ) : (
            t('common.save')
          )}
        </button>
      </div>
      <label className="form-control mt-3">
        <span className="label-text mb-1">{t('match.movesPgn')}</span>
        <textarea
          value={movesPgn}
          onChange={(e) => onMovesPgnChange(e.target.value)}
          placeholder="1. e4 e5 2. Nf3 Nc6"
          className="textarea textarea-bordered min-h-20 font-mono text-xs"
          aria-label={t('match.movesPgn')}
        />
        <span className="label-text-alt text-base-content/50 mt-1">
          {t('match.movesPgnHint')}
        </span>
        {diagnostics.length > 0 ? (
          <div className="mt-2 space-y-1" aria-live="polite">
            {diagnostics.slice(0, 4).map((diagnostic, index) => (
              <p
                key={index}
                className={
                  diagnostic.severity === 'error'
                    ? 'text-error text-xs'
                    : 'text-warning text-xs'
                }>
                {diagnostic.severity} {diagnostic.line}:{diagnostic.column}
                {diagnostic.context ? ` [${diagnostic.context}]` : ''}:{' '}
                {diagnostic.message}
              </p>
            ))}
            {diagnostics.length > 4 ? (
              <p className="text-base-content/60 text-xs">
                {t('match.pgnFurtherDiagnostics', {
                  count: String(diagnostics.length - 4),
                })}
              </p>
            ) : null}
          </div>
        ) : null}
      </label>
    </div>
  );
};
