import type { FC } from 'react';
import { useI18n } from '@/lib/i18n';
import type { PairingPreview } from '@/lib/schedule';

interface PairingPreviewModalProps {
  preview: PairingPreview;
  participantNames: Map<string, string>;
  publishing?: boolean;
  onCancel: () => void;
  onPublish: () => void;
}

/// Read-only review dialog used both when starting a Swiss tournament and
/// when publishing a later round. Publication is deliberately explicit so an
/// exact-engine pairing can be inspected before it becomes immutable input
/// to the tournament record.
export const PairingPreviewModal: FC<PairingPreviewModalProps> = ({
  preview,
  participantNames,
  publishing = false,
  onCancel,
  onPublish,
}) => {
  const { t } = useI18n();
  const participantName = (id: string | null): string =>
    id ? (participantNames.get(id) ?? t('common.tbd')) : t('common.tbd');

  return (
    <dialog className="modal modal-open" data-testid="pairing-preview" open>
      <div className="modal-box max-w-2xl">
        <h3 className="text-lg font-bold">{t('pairings.previewTitle')}</h3>
        <p className="text-base-content/60 mt-1 text-sm">
          {t('pairings.previewRound', { round: String(preview.round) })}
        </p>
        <p className="text-base-content/60 mt-1 text-xs">
          {t('pairings.previewEngine', {
            engine: preview.pairing?.exact
              ? (preview.pairing.engine ?? 'exact')
              : 'built-in approximation',
          })}
        </p>
        {preview.pairing?.warning && (
          <div className="alert alert-warning mt-3 py-2 text-xs" role="status">
            <span>{preview.pairing.warning}</span>
          </div>
        )}
        {preview.rows.length === 0 ? (
          <p className="text-base-content/50 py-6 text-center text-sm">
            {t('pairings.previewEmpty')}
          </p>
        ) : (
          <div className="mt-4 overflow-x-auto">
            <table className="table-sm table w-full">
              <thead>
                <tr>
                  <th className="w-10">#</th>
                  <th>{t('common.player')}</th>
                  <th className="w-12" />
                  <th>{t('common.player')}</th>
                </tr>
              </thead>
              <tbody>
                {preview.rows.map((row) => (
                  <tr key={row.board}>
                    <td className="font-mono text-xs">{row.board}</td>
                    <td>{participantName(row.whiteParticipantId)}</td>
                    <td className="text-center font-mono text-xs">
                      {row.bye ? t('common.bye') : '—'}
                    </td>
                    <td>
                      {row.bye ? '—' : participantName(row.blackParticipantId)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <div className="modal-action">
          <button
            type="button"
            className="btn btn-neutral"
            disabled={publishing}
            onClick={onCancel}>
            {t('pairings.previewCancel')}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={publishing || preview.rows.length === 0}
            onClick={onPublish}>
            {publishing
              ? t('pairings.previewLoading')
              : t('pairings.previewPublish')}
          </button>
        </div>
      </div>
      <form method="dialog" className="modal-backdrop">
        <button onClick={onCancel}>close</button>
      </form>
    </dialog>
  );
};
