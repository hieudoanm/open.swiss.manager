import type { FC } from 'react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { useI18n } from '@/lib/i18n';
import { isTauriRuntime } from '@/lib/external-pairing';
import {
  activeManagedRatingVersions,
  downloadManagedRatingList,
  getManagedRatingSources,
  probeManagedRatingSources,
  type ManagedRatingProbe,
  type ManagedRatingSource,
} from '@/lib/managed-rating-lists';
import {
  activateRatingListVersion,
  getRatingLists,
} from '@/lib/rating-library';
import type { RatingList } from '@/types';

interface RatingLibraryManagerProps {
  lists: RatingList[];
  onChanged: () => void | Promise<void>;
}

const formatBytes = (bytes?: number): string => {
  if (bytes == null) return '';
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
};

export const RatingLibraryManager: FC<RatingLibraryManagerProps> = ({
  lists,
  onChanged,
}) => {
  const { t } = useI18n();
  const [sources, setSources] = useState<ManagedRatingSource[]>([]);
  const [selectedSource, setSelectedSource] = useState('');
  const [probes, setProbes] = useState<ManagedRatingProbe[]>([]);
  const [checking, setChecking] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [activating, setActivating] = useState<string | null>(null);
  const [progress, setProgress] = useState<{
    entriesImported: number;
    totalEntries: number;
    phase: string;
  } | null>(null);
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  const controllerRef = useRef<AbortController | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let stale = false;
    void getManagedRatingSources()
      .then((items) => {
        if (stale) return;
        setSources(items);
        setSelectedSource((current) => current || items[0]?.id || '');
      })
      .catch(() => {
        if (!stale) setError(t('players.ratingSourcesFailed'));
      });
    return () => {
      stale = true;
    };
  }, [t]);

  const activeVersions = useMemo(
    () => activeManagedRatingVersions(lists),
    [lists]
  );
  const selected = sources.find((source) => source.id === selectedSource);
  const selectedProbe = probes.find(
    (probe) => probe.source.id === selectedSource
  );
  const selectedVersions = useMemo(
    () =>
      lists.filter(
        (list) =>
          selectedSource &&
          (list.sourceKey ?? list.provenance?.sourceKey) === selectedSource
      ),
    [lists, selectedSource]
  );

  const checkUpdates = async (): Promise<void> => {
    setChecking(true);
    setError('');
    setMessage('');
    try {
      const results = await probeManagedRatingSources(lists);
      setProbes(results);
      const failed = results.filter((probe) => probe.error).length;
      const updates = results.filter((probe) =>
        probe.installedVersions.some((version) => version.updateAvailable)
      ).length;
      setMessage(
        failed
          ? t('players.ratingProbePartial', {
              failed: String(failed),
              updates: String(updates),
            })
          : t('players.ratingProbeDone', { updates: String(updates) })
      );
    } catch (probeError) {
      setError(
        probeError instanceof Error ? probeError.message : String(probeError)
      );
    } finally {
      setChecking(false);
    }
  };

  const download = async (): Promise<void> => {
    if (!selectedSource || downloading) return;
    const controller = new AbortController();
    controllerRef.current = controller;
    setDownloading(true);
    setProgress(null);
    setError('');
    setMessage('');
    try {
      const result = await downloadManagedRatingList(selectedSource, {
        signal: controller.signal,
        onProgress: setProgress,
      });
      setMessage(
        t('players.ratingDownloadDone', { count: String(result.entries) })
      );
      await onChanged();
      const refreshedLists = await getRatingLists().catch(() => lists);
      void probeManagedRatingSources(refreshedLists)
        .then(setProbes)
        .catch(() => undefined);
    } catch (downloadError) {
      if (
        downloadError instanceof Error &&
        downloadError.name === 'AbortError'
      ) {
        setMessage(t('players.ratingDownloadCancelled'));
      } else {
        setError(
          downloadError instanceof Error
            ? downloadError.message
            : String(downloadError)
        );
      }
    } finally {
      controllerRef.current = null;
      setDownloading(false);
      setProgress(null);
    }
  };

  const activate = async (listId: string): Promise<void> => {
    setActivating(listId);
    setError('');
    try {
      await activateRatingListVersion(listId);
      await onChanged();
      setMessage(t('players.ratingVersionActivated'));
    } catch (activationError) {
      setError(
        activationError instanceof Error
          ? activationError.message
          : String(activationError)
      );
    } finally {
      setActivating(null);
    }
  };

  if (!isTauriRuntime()) {
    return (
      <div className="border-base-content/10 rounded-lg border p-2 text-xs">
        <div className="font-medium">{t('players.managedRatingSources')}</div>
        <p className="text-base-content/60">
          {t('players.managedRatingSourcesBrowser')}
        </p>
      </div>
    );
  }

  return (
    <div className="border-base-content/10 flex flex-col gap-2 rounded-lg border p-2 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-medium">{t('players.managedRatingSources')}</span>
        <select
          className="select select-bordered select-xs max-w-full"
          value={selectedSource}
          onChange={(event) => setSelectedSource(event.target.value)}
          aria-label={t('players.managedRatingSource')}>
          {sources.map((source) => (
            <option key={source.id} value={source.id}>
              {source.name}
            </option>
          ))}
        </select>
        <button
          type="button"
          className="btn btn-outline btn-xs"
          disabled={checking || downloading || !sources.length}
          onClick={() => void checkUpdates()}>
          {checking
            ? t('players.checkingRatingUpdates')
            : t('players.checkRatingUpdates')}
        </button>
        {downloading ? (
          <button
            type="button"
            className="btn btn-warning btn-xs"
            onClick={() => controllerRef.current?.abort()}>
            {t('players.cancelRatingDownload')}
          </button>
        ) : (
          <button
            type="button"
            className="btn btn-primary btn-xs"
            disabled={!selectedSource}
            onClick={() => void download()}>
            {t('players.downloadRatingList')}
          </button>
        )}
      </div>
      {selected && (
        <div className="text-base-content/60 flex flex-col gap-1">
          <div>
            {selected.updateCadence} · {selected.attribution} ·{' '}
            <a
              href={selected.homepage}
              target="_blank"
              rel="noreferrer"
              className="link">
              {t('players.ratingSourceHomepage')}
            </a>
          </div>
          <div>
            {t('players.ratingSourceLicense')}: {selected.license}
          </div>
          {selected.notes && (
            <div>
              {t('players.ratingSourceNotes')}: {selected.notes}
            </div>
          )}
        </div>
      )}
      {selectedProbe?.remote && (
        <div className="text-base-content/60">
          {t('players.ratingRemoteMetadata', {
            date: selectedProbe.remote.sourceDate ?? '—',
            size: formatBytes(selectedProbe.remote.contentLength) || '—',
          })}
        </div>
      )}
      {progress && (
        <p className="text-base-content/60" role="status">
          {progress.phase === 'importing'
            ? t('players.ratingDownloadProgress', {
                count: String(progress.entriesImported),
                total: String(progress.totalEntries),
                percent: progress.totalEntries
                  ? String(
                      Math.round(
                        (progress.entriesImported / progress.totalEntries) * 100
                      )
                    )
                  : '0',
              })
            : t('players.preparingRatingDownload')}
        </p>
      )}
      {message && (
        <p className="text-success" role="status">
          {message}
        </p>
      )}
      {error && (
        <p className="text-error" role="alert">
          {error}
        </p>
      )}
      {selectedVersions.length > 0 && (
        <div className="flex flex-col gap-1">
          <div className="font-medium">
            {t('players.installedRatingVersions')}
          </div>
          {selectedVersions.map((list) => {
            const active = activeVersions.get(selectedSource)?.id === list.id;
            const probedVersion = selectedProbe?.installedVersions.find(
              (version) => version.id === list.id
            );
            const ageDays = Math.max(
              0,
              Math.floor((Date.now() - list.importedAt) / 86_400_000)
            );
            return (
              <div
                key={list.id}
                className="bg-base-100 flex flex-wrap items-center justify-between gap-2 rounded px-2 py-1">
                <span className="min-w-0">
                  {new Date(list.importedAt).toLocaleDateString()} ·{' '}
                  {t('players.ratingVersionAge', { days: String(ageDays) })} ·{' '}
                  {t('players.ratingListEntries', {
                    count: String(list.entryCount),
                  })}
                  {list.provenance?.sourceDate
                    ? ` · ${list.provenance.sourceDate}`
                    : ''}
                  {list.provenance?.sha256
                    ? ` · sha256 ${list.provenance.sha256.slice(0, 12)}…`
                    : ''}
                  {active ? ` · ${t('players.ratingVersionActive')}` : ''}
                  {probedVersion
                    ? ` · ${
                        probedVersion.updateAvailable
                          ? t('players.ratingUpdateAvailable')
                          : t('players.ratingVersionCurrent')
                      }`
                    : ''}
                </span>
                {!active && (
                  <button
                    type="button"
                    className="btn btn-outline btn-xs"
                    disabled={activating === list.id}
                    onClick={() => void activate(list.id)}>
                    {activating === list.id
                      ? t('players.activatingRatingVersion')
                      : t('players.useRatingVersion')}
                  </button>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
