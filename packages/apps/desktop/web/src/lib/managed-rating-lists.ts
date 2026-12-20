import { invoke } from '@tauri-apps/api/core';
import { db } from '@/lib/db';
import { isTauriRuntime } from '@/lib/external-pairing';
import {
  notifyRatingLibraryChanged,
  ratingEntryFromImport,
} from '@/lib/rating-library';
import type { RatingList, RatingListProvenance } from '@/types';
import type { SwissImportedPlayer } from '@/lib/swiss-types';

export interface ManagedRatingSource {
  id: string;
  name: string;
  federation?: string;
  url: string;
  homepage: string;
  format: string;
  compression: 'none' | 'zip' | string;
  member?: string;
  updateCadence: string;
  license: string;
  attribution: string;
  notes: string;
}

export interface RemoteRatingMetadata {
  contentLength?: number;
  lastModified?: string;
  etag?: string;
  contentDisposition?: string;
  contentSha256?: string;
  sourceDate?: string;
}

export interface ManagedRatingProbe {
  source: ManagedRatingSource;
  remote?: RemoteRatingMetadata;
  installedVersions: Array<
    RatingList & {
      importedAgeDays: number;
      updateAvailable: boolean;
      active: boolean;
    }
  >;
  error?: string;
}

interface RawRecord {
  [key: string]: unknown;
}

const raw = (value: unknown): RawRecord => (value ?? {}) as RawRecord;
const text = (value: unknown): string | undefined =>
  typeof value === 'string' && value.trim() ? value : undefined;
const number = (value: unknown): number | undefined =>
  typeof value === 'number' && Number.isFinite(value) ? value : undefined;
const snakeCamel = (record: RawRecord, snake: string, camel: string): unknown =>
  record[camel] ?? record[snake];

export const normalizeManagedRatingSource = (
  input: unknown
): ManagedRatingSource => {
  const record = raw(input);
  return {
    id: String(record.id ?? ''),
    name: String(record.name ?? ''),
    federation: text(record.federation),
    url: String(record.url ?? ''),
    homepage: String(record.homepage ?? ''),
    format: String(record.format ?? ''),
    compression: String(record.compression ?? 'none'),
    member: text(record.member),
    updateCadence: String(
      snakeCamel(record, 'update_cadence', 'updateCadence') ?? ''
    ),
    license: String(record.license ?? ''),
    attribution: String(record.attribution ?? ''),
    notes: String(record.notes ?? ''),
  };
};

export const normalizeRatingListProvenance = (
  input: unknown
): RatingListProvenance => {
  const record = raw(input);
  return {
    sourceKey: text(snakeCamel(record, 'source_key', 'sourceKey')),
    format: text(record.format),
    downloadUrl: text(snakeCamel(record, 'download_url', 'downloadUrl')),
    homepage: text(record.homepage),
    updateCadence: text(snakeCamel(record, 'update_cadence', 'updateCadence')),
    license: text(record.license),
    attribution: text(record.attribution),
    sourceDate: text(snakeCamel(record, 'source_date', 'sourceDate')),
    remoteLastModified: text(
      snakeCamel(record, 'remote_last_modified', 'remoteLastModified')
    ),
    remoteEtag: text(snakeCamel(record, 'remote_etag', 'remoteEtag')),
    remoteSize: number(snakeCamel(record, 'remote_size', 'remoteSize')),
    sha256: text(record.sha256),
  };
};

const normalizeRemote = (input: unknown): RemoteRatingMetadata => {
  const record = raw(input);
  return {
    contentLength: number(
      snakeCamel(record, 'content_length', 'contentLength')
    ),
    lastModified: text(snakeCamel(record, 'last_modified', 'lastModified')),
    etag: text(record.etag),
    contentDisposition: text(
      snakeCamel(record, 'content_disposition', 'contentDisposition')
    ),
    contentSha256: text(snakeCamel(record, 'content_sha256', 'contentSha256')),
    sourceDate: text(snakeCamel(record, 'source_date', 'sourceDate')),
  };
};

export const managedRatingSourcesAvailable = (): boolean => isTauriRuntime();

export const getManagedRatingSources = async (): Promise<
  ManagedRatingSource[]
> => {
  if (!isTauriRuntime()) return [];
  const value = await invoke<unknown>('rating_source_registry');
  return Array.isArray(value) ? value.map(normalizeManagedRatingSource) : [];
};

const versionMatchesRemote = (
  provenance: RatingListProvenance | undefined,
  remote: RemoteRatingMetadata
): boolean => {
  if (!provenance) return false;
  if (provenance.sha256 && remote.contentSha256) {
    return provenance.sha256 === remote.contentSha256;
  }
  if (provenance.remoteEtag && remote.etag) {
    return provenance.remoteEtag === remote.etag;
  }
  if (provenance.remoteLastModified && remote.lastModified) {
    return provenance.remoteLastModified === remote.lastModified;
  }
  if (provenance.sourceDate && remote.sourceDate) {
    return provenance.sourceDate === remote.sourceDate;
  }
  return (
    provenance.remoteSize != null &&
    remote.contentLength != null &&
    provenance.remoteSize === remote.contentLength &&
    !provenance.remoteLastModified &&
    !remote.lastModified &&
    !provenance.sourceDate &&
    !remote.sourceDate
  );
};

export const activeManagedRatingVersions = (
  lists: RatingList[]
): Map<string, RatingList> => {
  const active = new Map<string, RatingList>();
  for (const list of lists) {
    const key = list.sourceKey ?? list.provenance?.sourceKey;
    if (!key || list.status !== 'ready') continue;
    const current = active.get(key);
    if (
      !current ||
      list.priority < current.priority ||
      (list.priority === current.priority &&
        list.importedAt > current.importedAt)
    ) {
      active.set(key, list);
    }
  }
  return active;
};

const buildManagedRatingProbe = (
  source: ManagedRatingSource,
  remote: RemoteRatingMetadata,
  lists: RatingList[]
): ManagedRatingProbe => {
  const active = activeManagedRatingVersions(lists);
  const installedVersions = lists
    .filter(
      (list) => (list.sourceKey ?? list.provenance?.sourceKey) === source.id
    )
    .map((list) => ({
      ...list,
      importedAgeDays: Math.max(
        0,
        Math.floor((Date.now() - list.importedAt) / 86_400_000)
      ),
      updateAvailable: !versionMatchesRemote(list.provenance, remote),
      active: active.get(source.id)?.id === list.id,
    }));
  return { source, remote, installedVersions };
};

export const probeManagedRatingSource = async (
  sourceId: string,
  lists: RatingList[]
): Promise<ManagedRatingProbe> => {
  if (!isTauriRuntime()) {
    throw new Error(
      'Managed rating-list downloads require the Tauri desktop shell'
    );
  }
  const response = await invoke<{
    source: unknown;
    remote: unknown;
  }>('rating_source_probe_remote', { sourceId });
  return buildManagedRatingProbe(
    normalizeManagedRatingSource(response.source),
    normalizeRemote(response.remote),
    lists
  );
};

export const probeManagedRatingSources = async (
  lists: RatingList[]
): Promise<ManagedRatingProbe[]> => {
  const sources = await getManagedRatingSources();
  // ECF standard and rapid intentionally share one payload endpoint and parse
  // different columns from it. Cache in-flight URL probes so checking the
  // registry does not consume duplicate publisher API quota.
  const remoteByUrl = new Map<string, Promise<RemoteRatingMetadata>>();
  return Promise.all(
    sources.map(async (source) => {
      try {
        if (!isTauriRuntime()) {
          throw new Error(
            'Managed rating-list downloads require the Tauri desktop shell'
          );
        }
        let remoteRequest = remoteByUrl.get(source.url);
        if (!remoteRequest) {
          remoteRequest = invoke<{
            remote: unknown;
          }>('rating_source_probe_remote', { sourceId: source.id }).then(
            (response) => normalizeRemote(response.remote)
          );
          remoteByUrl.set(source.url, remoteRequest);
        }
        const remote = await remoteRequest;
        return buildManagedRatingProbe(source, remote, lists);
      } catch (error) {
        return {
          source,
          installedVersions: [],
          error: error instanceof Error ? error.message : String(error),
        } satisfies ManagedRatingProbe;
      }
    })
  );
};

export interface ManagedRatingDownloadProgress {
  phase: 'preparing' | 'importing' | 'finishing';
  entriesImported: number;
  totalEntries: number;
}

const abortError = (): Error => {
  const error = new Error('Managed rating-list download cancelled');
  error.name = 'AbortError';
  return error;
};

const throwIfAborted = (signal?: AbortSignal): void => {
  if (signal?.aborted) throw abortError();
};

interface PrepareResponse {
  sessionId: string;
  entriesPath: string;
  entryCount: number;
  source: unknown;
  provenance: unknown;
}

interface ReadResponse {
  text: string;
  nextOffset: number;
  done: boolean;
}

/** Download one documented source through the desktop shell and install it as
 * an invisible-then-committed immutable rating-library version. Cancellation
 * cooperatively stops shell parsing/renderer ingestion and always discards the
 * staged version; older ready versions are never mutated. */
export const downloadManagedRatingList = async (
  sourceId: string,
  options: {
    signal?: AbortSignal;
    onProgress?: (progress: ManagedRatingDownloadProgress) => void;
  } = {}
): Promise<{ listId: string; entries: number }> => {
  if (!isTauriRuntime()) {
    throw new Error(
      'Managed rating-list downloads require the Tauri desktop shell'
    );
  }
  throwIfAborted(options.signal);
  const sessionId =
    typeof crypto !== 'undefined' && 'randomUUID' in crypto
      ? crypto.randomUUID()
      : `rating-${Date.now()}-${Math.random().toString(36).slice(2)}`;
  const cancelListener = (): void => {
    void invoke('rating_download_cancel', {
      request: { sessionId },
    }).catch(() => undefined);
  };
  options.signal?.addEventListener('abort', cancelListener, { once: true });
  let entriesPath: string | undefined;
  let imported = 0;
  try {
    options.onProgress?.({
      phase: 'preparing',
      entriesImported: 0,
      totalEntries: 0,
    });
    const prepared = await invoke<PrepareResponse>('rating_download_prepare', {
      request: { sourceId, sessionId },
    });
    throwIfAborted(options.signal);
    entriesPath = prepared.entriesPath;
    const provenance = normalizeRatingListProvenance(prepared.provenance);
    const source = normalizeManagedRatingSource(prepared.source);
    const importedAt = Date.now();
    const session = await db.beginRatingListImport({
      name: source.name,
      source: source.attribution,
      sourceKey: source.id,
      provenance,
      importedAt,
    });
    try {
      let offset = 0;
      let done = false;
      while (!done) {
        throwIfAborted(options.signal);
        const chunk = await invoke<ReadResponse>('rating_download_read', {
          request: {
            path: entriesPath,
            offset,
            maxBytes: 1024 * 1024,
          },
        });
        const players = chunk.text
          .split('\n')
          .filter((line) => line.trim())
          .map((line) => JSON.parse(line) as SwissImportedPlayer);
        if (players.length) {
          await session.addEntries(
            players.map((player) =>
              ratingEntryFromImport(
                player,
                source.name,
                importedAt,
                session.listId
              )
            )
          );
          imported += players.length;
          options.onProgress?.({
            phase: 'importing',
            entriesImported: imported,
            totalEntries: prepared.entryCount,
          });
        }
        offset = chunk.nextOffset;
        done = chunk.done;
      }
      if (imported !== prepared.entryCount) {
        throw new Error(
          `parsed rating-list stream count mismatch: expected ${prepared.entryCount}, imported ${imported}`
        );
      }
      throwIfAborted(options.signal);
      options.onProgress?.({
        phase: 'finishing',
        entriesImported: imported,
        totalEntries: prepared.entryCount,
      });
      await session.commit();
      notifyRatingLibraryChanged();
      return { listId: session.listId, entries: imported };
    } catch (error) {
      await session.abort().catch(() => undefined);
      throw error;
    }
  } catch (error) {
    if (options.signal?.aborted) throw abortError();
    throw error;
  } finally {
    options.signal?.removeEventListener('abort', cancelListener);
    if (entriesPath) {
      await invoke('rating_download_cleanup', {
        request: { path: entriesPath },
      }).catch(() => undefined);
    }
  }
};
