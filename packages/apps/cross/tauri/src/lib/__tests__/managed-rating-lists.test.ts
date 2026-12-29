export {};

jest.mock('@tauri-apps/api/core', () => ({
  invoke: jest.fn(),
}));

import { invoke } from '@tauri-apps/api/core';
import { clearAll, db } from '@/lib/db';
import {
  activeManagedRatingVersions,
  downloadManagedRatingList,
  getManagedRatingSources,
  normalizeManagedRatingSource,
  normalizeRatingListProvenance,
  probeManagedRatingSource,
  probeManagedRatingSources,
} from '@/lib/managed-rating-lists';
import {
  activateRatingListVersion,
  bestRatingEntryForIdentity,
  getRatingLists,
} from '@/lib/rating-library';

const mockedInvoke = invoke as jest.MockedFunction<typeof invoke>;

const source = {
  id: 'test-source',
  name: 'Test federation ratings',
  federation: 'TST',
  url: 'https://ratings.example.test/list.csv',
  homepage: 'https://ratings.example.test/',
  format: 'generic_csv',
  compression: 'none',
  update_cadence: 'monthly',
  license: 'test licence',
  attribution: 'Source: Test Federation',
  notes: 'fixture source',
};

const ratingList = (input: {
  id: string;
  sourceKey?: string;
  priority: number;
  importedAt?: number;
  status?: 'importing' | 'ready';
  provenanceSourceKey?: string;
}) => ({
  id: input.id,
  name: input.id,
  importedAt: input.importedAt ?? 1,
  priority: input.priority,
  entryCount: 1,
  status: input.status ?? ('ready' as const),
  sourceKey: input.sourceKey,
  provenance: input.provenanceSourceKey
    ? { sourceKey: input.provenanceSourceKey }
    : undefined,
});

const provenance = (etag: string) => ({
  source_key: source.id,
  format: 'generic_csv',
  download_url: source.url,
  homepage: source.homepage,
  update_cadence: source.update_cadence,
  license: source.license,
  attribution: source.attribution,
  source_date: '2026-01-01',
  remote_last_modified: 'Wed, 01 Jan 2026 00:00:00 GMT',
  remote_etag: etag,
  remote_size: 123,
  sha256: 'abc123',
});

const rows = [
  {
    name: 'Alice Example',
    rating: 2100,
    national_rating: 2050,
    fide_id: 101,
    federation: 'TST',
    national_id: 'N-1',
    chess_results_uid: 501,
    club: 'North',
  },
  {
    name: 'Beta Example',
    rating: 1950,
    fide_id: 102,
    federation: 'TST',
  },
];

const payloadText = (items = rows): string =>
  `${items.map((row) => JSON.stringify(row)).join('\n')}\n`;

const mockDownload = (
  options: { etag?: string; text?: string; entryCount?: number } = {}
) => {
  const text = options.text ?? payloadText();
  mockedInvoke.mockImplementation(async (command, args) => {
    if (command === 'rating_download_prepare') {
      return {
        sessionId: 'session-test',
        entriesPath: '/tmp/openswissmanager-rating-session-test/entries.jsonl',
        entryCount: options.entryCount ?? rows.length,
        source,
        provenance: provenance(options.etag ?? 'etag-1'),
        remote: {
          content_length: 123,
          last_modified: 'Wed, 01 Jan 2026 00:00:00 GMT',
          etag: options.etag ?? 'etag-1',
          source_date: '2026-01-01',
        },
      } as never;
    }
    if (command === 'rating_download_read') {
      const request = (
        args as { request: { offset: number; maxBytes?: number } }
      ).request;
      const max = request.maxBytes ?? 1024 * 1024;
      let end = Math.min(text.length, request.offset + max);
      if (end < text.length) {
        const newline = text.lastIndexOf('\n', end);
        end = newline >= request.offset ? newline + 1 : end;
      }
      return {
        text: text.slice(request.offset, end),
        nextOffset: end,
        done: end >= text.length,
      } as never;
    }
    if (command === 'rating_download_cleanup') {
      return undefined as never;
    }
    if (command === 'rating_download_cancel') {
      return undefined as never;
    }
    throw new Error(`unexpected command ${command}`);
  });
};

describe('managed rating-list downloads', () => {
  beforeEach(async () => {
    mockedInvoke.mockReset();
    (
      window as unknown as { __TAURI_INTERNALS__: unknown }
    ).__TAURI_INTERNALS__ = {};
    await clearAll();
  });

  afterEach(() => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  it('normalizes snake-case and camel-case registry/provenance metadata defensively', () => {
    expect(
      normalizeManagedRatingSource({
        id: 'snake',
        name: 'Snake source',
        url: 'https://example.test/a',
        homepage: 'https://example.test/',
        format: 'generic_csv',
        update_cadence: 'daily',
        license: 'licence',
        attribution: 'attribution',
        notes: 'notes',
        member: 'member.csv',
        federation: 'ENG',
      })
    ).toMatchObject({
      id: 'snake',
      updateCadence: 'daily',
      compression: 'none',
      member: 'member.csv',
      federation: 'ENG',
    });
    expect(
      normalizeManagedRatingSource({
        updateCadence: 'monthly',
        compression: 'zip',
        federation: '   ',
      })
    ).toMatchObject({
      id: '',
      updateCadence: 'monthly',
      compression: 'zip',
      federation: undefined,
    });

    expect(
      normalizeRatingListProvenance({
        source_key: 'source-a',
        download_url: 'https://example.test/list.csv',
        update_cadence: 'daily',
        source_date: '2026-01-01',
        remote_last_modified: 'yesterday',
        remote_etag: 'etag',
        remote_size: 123,
        sha256: 'hash',
      })
    ).toMatchObject({
      sourceKey: 'source-a',
      downloadUrl: 'https://example.test/list.csv',
      updateCadence: 'daily',
      sourceDate: '2026-01-01',
      remoteLastModified: 'yesterday',
      remoteEtag: 'etag',
      remoteSize: 123,
      sha256: 'hash',
    });
    expect(
      normalizeRatingListProvenance({
        sourceKey: 'source-b',
        downloadUrl: 'https://example.test/other.csv',
        remoteSize: Number.NaN,
        remoteEtag: ' ',
      })
    ).toMatchObject({
      sourceKey: 'source-b',
      downloadUrl: 'https://example.test/other.csv',
      remoteSize: undefined,
      remoteEtag: undefined,
    });
  });

  it('selects only the highest-precedence ready version for each managed source', () => {
    const lists = [
      ratingList({ id: 'a-old', sourceKey: 'a', priority: 2, importedAt: 20 }),
      ratingList({ id: 'a-new', sourceKey: 'a', priority: 1, importedAt: 10 }),
      ratingList({ id: 'b-old', sourceKey: 'b', priority: 1, importedAt: 10 }),
      ratingList({ id: 'b-new', sourceKey: 'b', priority: 1, importedAt: 20 }),
      ratingList({
        id: 'importing',
        sourceKey: 'importing-source',
        priority: 0,
        status: 'importing',
      }),
      ratingList({
        id: 'fallback',
        priority: 0,
        provenanceSourceKey: 'fallback-source',
      }),
      ratingList({ id: 'manual', priority: 0 }),
    ];
    const active = activeManagedRatingVersions(lists);
    expect(active.get('a')?.id).toBe('a-new');
    expect(active.get('b')?.id).toBe('b-new');
    expect(active.get('fallback-source')?.id).toBe('fallback');
    expect(active.has('importing-source')).toBe(false);
    expect([...active.values()].some((list) => list.id === 'manual')).toBe(
      false
    );
  });

  it('uses content hashes as strong freshness validators before weaker metadata', async () => {
    mockDownload({ etag: 'etag-1' });
    await downloadManagedRatingList('test-source');
    const lists = await getRatingLists();
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_source_probe_remote') {
        return {
          source,
          remote: {
            content_sha256: 'abc123',
            etag: 'completely-different-etag',
            source_date: '2027-01-01',
          },
        } as never;
      }
      throw new Error(`unexpected command ${command}`);
    });
    const current = await probeManagedRatingSource('test-source', lists);
    expect(current.installedVersions[0].updateAvailable).toBe(false);

    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_source_probe_remote') {
        return {
          source,
          remote: { content_sha256: 'different', etag: 'etag-1' },
        } as never;
      }
      throw new Error(`unexpected command ${command}`);
    });
    const stale = await probeManagedRatingSource('test-source', lists);
    expect(stale.installedVersions[0].updateAvailable).toBe(true);
  });

  it('shares concurrent probes for duplicate source URLs and reports per-source errors', async () => {
    const sharedRapid = {
      ...source,
      id: 'test-source-rapid',
      name: 'Test rapid ratings',
    };
    const failing = {
      ...source,
      id: 'failing-source',
      name: 'Failing source',
      url: 'https://ratings.example.test/failing.csv',
    };
    let probes = 0;
    mockedInvoke.mockImplementation(async (command, args) => {
      if (command === 'rating_source_registry') {
        return [source, sharedRapid, failing] as never;
      }
      if (command === 'rating_source_probe_remote') {
        probes += 1;
        const sourceId = (args as { request?: never; sourceId?: string })
          .sourceId;
        if (sourceId === 'failing-source') throw new Error('remote offline');
        return { source, remote: { etag: 'same' } } as never;
      }
      throw new Error(`unexpected command ${command}`);
    });

    const results = await probeManagedRatingSources([]);
    expect(probes).toBe(2);
    expect(results).toHaveLength(3);
    expect(results[0].remote?.etag).toBe('same');
    expect(results[1].remote?.etag).toBe('same');
    expect(results[2].error).toContain('remote offline');
  });

  it('returns an empty registry outside the Tauri shell', async () => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    await expect(getManagedRatingSources()).resolves.toEqual([]);
    expect(mockedInvoke).not.toHaveBeenCalled();
  });

  it('loads the registry through the desktop shell', async () => {
    mockedInvoke.mockResolvedValue([source] as never);
    await expect(getManagedRatingSources()).resolves.toMatchObject([
      {
        id: 'test-source',
        updateCadence: 'monthly',
        compression: 'none',
      },
    ]);
  });

  it('installs entries as one immutable version with complete provenance', async () => {
    mockDownload();
    const result = await downloadManagedRatingList('test-source');

    expect(result.entries).toBe(2);
    const lists = await getRatingLists();
    expect(lists).toHaveLength(1);
    expect(lists[0]).toMatchObject({
      id: result.listId,
      status: 'ready',
      priority: 0,
      entryCount: 2,
      sourceKey: 'test-source',
      provenance: expect.objectContaining({
        sourceKey: 'test-source',
        sourceDate: '2026-01-01',
        remoteEtag: 'etag-1',
        sha256: 'abc123',
      }),
    });
    await expect(
      bestRatingEntryForIdentity({ fideId: 101 })
    ).resolves.toMatchObject({
      name: 'Alice Example',
      rating: 2100,
      nationalRating: 2050,
      nationalId: 'N-1',
      chessResultsUid: 501,
    });
    expect(
      mockedInvoke.mock.calls.some(
        ([command]) => command === 'rating_download_cleanup'
      )
    ).toBe(true);
  });

  it('retains older immutable versions and rolls activation back without deleting them', async () => {
    mockDownload({ etag: 'etag-1' });
    const first = await downloadManagedRatingList('test-source');
    mockDownload({
      etag: 'etag-2',
      text: payloadText([{ ...rows[0], rating: 2200 }, rows[1]]),
    });
    const second = await downloadManagedRatingList('test-source');

    let lists = await getRatingLists();
    expect(lists.map((list) => list.id)).toEqual([second.listId, first.listId]);
    await expect(
      bestRatingEntryForIdentity({ fideId: 101 })
    ).resolves.toMatchObject({ rating: 2200 });

    await activateRatingListVersion(first.listId);
    lists = await getRatingLists();
    expect(lists).toHaveLength(2);
    expect(lists.map((list) => list.id)).toEqual([first.listId, second.listId]);
    await expect(
      bestRatingEntryForIdentity({ fideId: 101 })
    ).resolves.toMatchObject({ rating: 2100 });
  });

  it('does not match participants through superseded same-source versions', async () => {
    mockDownload({ etag: 'etag-1' });
    const first = await downloadManagedRatingList('test-source');
    mockDownload({
      etag: 'etag-2',
      text: payloadText([{ ...rows[0], fide_id: 103, rating: 2200 }, rows[1]]),
    });
    await downloadManagedRatingList('test-source');

    await expect(
      bestRatingEntryForIdentity({ fideId: 101 })
    ).resolves.toBeUndefined();
    await expect(
      bestRatingEntryForIdentity({ fideId: 103 })
    ).resolves.toMatchObject({ rating: 2200 });

    await activateRatingListVersion(first.listId);
    await expect(
      bestRatingEntryForIdentity({ fideId: 101 })
    ).resolves.toMatchObject({ rating: 2100 });
    await expect(
      bestRatingEntryForIdentity({ fideId: 103 })
    ).resolves.toBeUndefined();
  });

  it('marks a matching installed version current and a differing remote as an update', async () => {
    mockDownload({ etag: 'etag-1' });
    await downloadManagedRatingList('test-source');
    const lists = await getRatingLists();
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_source_probe_remote') {
        return {
          source,
          remote: {
            content_length: 123,
            last_modified: 'Wed, 01 Jan 2026 00:00:00 GMT',
            etag: 'etag-1',
            source_date: '2026-01-01',
          },
        } as never;
      }
      throw new Error(`unexpected command ${command}`);
    });
    const current = await probeManagedRatingSource('test-source', lists);
    expect(current.installedVersions[0]).toMatchObject({
      updateAvailable: false,
      active: true,
    });

    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_source_probe_remote') {
        return {
          source,
          remote: { content_length: 124, etag: 'etag-2' },
        } as never;
      }
      throw new Error(`unexpected command ${command}`);
    });
    const stale = await probeManagedRatingSource('test-source', lists);
    expect(stale.installedVersions[0].updateAvailable).toBe(true);
  });

  it('cancellation aborts the staged version and exposes no partial entries', async () => {
    mockDownload();
    const controller = new AbortController();
    await expect(
      downloadManagedRatingList('test-source', {
        signal: controller.signal,
        onProgress: (progress) => {
          if (progress.phase === 'importing') controller.abort();
        },
      })
    ).rejects.toMatchObject({ name: 'AbortError' });

    await expect(getRatingLists()).resolves.toEqual([]);
    await expect(db.exportRatingEntries()).resolves.toEqual([]);
  });

  it('malformed streamed rows discard the complete staged version', async () => {
    mockDownload({ text: `${JSON.stringify(rows[0])}\nnot-json\n` });
    await expect(downloadManagedRatingList('test-source')).rejects.toThrow();

    await expect(getRatingLists()).resolves.toEqual([]);
    await expect(db.exportRatingEntries()).resolves.toEqual([]);
  });

  it('entry-count mismatches discard the staged version for a clean retry', async () => {
    mockDownload({ entryCount: rows.length + 1 });
    await expect(downloadManagedRatingList('test-source')).rejects.toThrow(
      /count mismatch/
    );

    await expect(getRatingLists()).resolves.toEqual([]);
    await expect(db.exportRatingEntries()).resolves.toEqual([]);
  });

  it('direct downloads are unavailable outside the Tauri shell', async () => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    await expect(downloadManagedRatingList('test-source')).rejects.toThrow(
      /Tauri desktop shell/
    );
    expect(mockedInvoke).not.toHaveBeenCalled();
  });

  it('probing is unavailable outside the Tauri shell', async () => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    await expect(probeManagedRatingSource('test-source', [])).rejects.toThrow(
      /Tauri desktop shell/
    );
    expect(mockedInvoke).not.toHaveBeenCalled();
  });

  it('normalizes null registry input and non-array registry responses defensively', async () => {
    expect(normalizeManagedRatingSource(null)).toMatchObject({
      id: '',
      compression: 'none',
    });
    expect(normalizeRatingListProvenance(undefined)).toEqual({});
    mockedInvoke.mockResolvedValue({ unexpected: true } as never);
    await expect(getManagedRatingSources()).resolves.toEqual([]);
  });

  it('stringifies non-error probe failures per source', async () => {
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_source_registry') return [source] as never;
      if (command === 'rating_source_probe_remote') throw 'offline-string';
      throw new Error(`unexpected command ${command}`);
    });
    const results = await probeManagedRatingSources([]);
    expect(results[0].error).toBe('offline-string');
  });

  it('matches weaker freshness validators when stronger metadata is absent', async () => {
    const listWithProvenance = (prov: object | undefined, id = 'v1') => ({
      ...ratingList({ id, sourceKey: 'test-source', priority: 0 }),
      provenance: prov as never,
    });
    const probe = async (remote: object, list: object) => {
      mockedInvoke.mockImplementation(async (command) => {
        if (command === 'rating_source_probe_remote') {
          return { source, remote } as never;
        }
        throw new Error(`unexpected command ${command}`);
      });
      const result = await probeManagedRatingSource('test-source', [
        list as never,
      ]);
      return result.installedVersions[0].updateAvailable;
    };

    await expect(
      probe({ etag: 'x' }, listWithProvenance(undefined))
    ).resolves.toBe(true);
    await expect(
      probe({ etag: 'etag-1' }, listWithProvenance({ remoteEtag: 'etag-1' }))
    ).resolves.toBe(false);
    await expect(
      probe(
        { last_modified: 'Wed, 01 Jan 2026 00:00:00 GMT' },
        listWithProvenance({
          remoteLastModified: 'Wed, 01 Jan 2026 00:00:00 GMT',
        })
      )
    ).resolves.toBe(false);
    await expect(
      probe(
        { source_date: '2026-01-01' },
        listWithProvenance({ sourceDate: '2026-01-01' })
      )
    ).resolves.toBe(false);
    await expect(
      probe({ content_length: 123 }, listWithProvenance({ remoteSize: 123 }))
    ).resolves.toBe(false);
    await expect(
      probe({ content_length: 124 }, listWithProvenance({ remoteSize: 123 }))
    ).resolves.toBe(true);
  });

  it('matches installed versions through provenance source keys', async () => {
    const list = {
      ...ratingList({
        id: 'v1',
        priority: 0,
        provenanceSourceKey: 'test-source',
      }),
    };
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_source_probe_remote') {
        return { source, remote: {} } as never;
      }
      throw new Error(`unexpected command ${command}`);
    });
    const result = await probeManagedRatingSource('test-source', [
      list as never,
    ]);
    expect(result.installedVersions).toHaveLength(1);
    expect(result.installedVersions[0].active).toBe(true);
  });

  it('skips shell cleanup when download preparation fails', async () => {
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_download_prepare') {
        throw new Error('remote offline');
      }
      if (command === 'rating_download_cancel') return undefined as never;
      throw new Error(`unexpected command ${command}`);
    });
    await expect(downloadManagedRatingList('test-source')).rejects.toThrow(
      /remote offline/
    );
    expect(
      mockedInvoke.mock.calls.some(
        ([command]) => command === 'rating_download_cleanup'
      )
    ).toBe(false);
  });
});
