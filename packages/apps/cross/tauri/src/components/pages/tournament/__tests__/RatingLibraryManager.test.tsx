export {};

jest.mock('@tauri-apps/api/core', () => ({
  invoke: jest.fn(),
}));

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { invoke } from '@tauri-apps/api/core';
import { clearAll } from '@/lib/db';
import { getRatingLists, ratingEntryFromImport } from '@/lib/rating-library';
import { RatingLibraryManager } from '../RatingLibraryManager';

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

const provenance = (etag: string) => ({
  sourceKey: 'test-source',
  format: 'generic_csv',
  downloadUrl: source.url,
  homepage: source.homepage,
  updateCadence: 'monthly',
  license: 'test licence',
  attribution: source.attribution,
  sourceDate: '2026-01-01',
  remoteEtag: etag,
  remoteSize: 100,
  sha256: 'abcdef',
});

const installVersion = async (
  name: string,
  etag: string,
  rating: number
): Promise<string> => {
  const session = await clearAllThenImportSession(name, etag);
  await session.addEntries([
    ratingEntryFromImport(
      { name: 'Alice Example', fide_id: 101, rating },
      name,
      Date.now(),
      session.listId
    ),
  ]);
  await session.commit();
  return session.listId;
};

// Kept as a tiny helper so every staged version carries realistic provenance.
const clearAllThenImportSession = async (name: string, etag: string) => {
  const { db } = await import('@/lib/db');
  return db.beginRatingListImport({
    name,
    source: source.attribution,
    sourceKey: 'test-source',
    provenance: provenance(etag),
    importedAt: Date.now(),
  });
};

const payloadText = JSON.stringify({
  name: 'Alice Example',
  fide_id: 101,
  rating: 2300,
});

describe('RatingLibraryManager', () => {
  beforeEach(async () => {
    mockedInvoke.mockReset();
    (
      window as unknown as { __TAURI_INTERNALS__: unknown }
    ).__TAURI_INTERNALS__ = {};
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_source_registry') return [source] as never;
      throw new Error(`unexpected command ${command}`);
    });
    await clearAll();
  });

  afterEach(() => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  it('shows registry attribution, licence, notes, and update status', async () => {
    const listId = await installVersion('January', 'old-etag', 2100);
    const lists = await getRatingLists();
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'rating_source_registry') return [source] as never;
      if (command === 'rating_source_probe_remote') {
        return {
          source,
          remote: { etag: 'new-etag', content_length: 101 },
        } as never;
      }
      throw new Error(`unexpected command ${command}`);
    });

    render(<RatingLibraryManager lists={lists} onChanged={jest.fn()} />);
    expect(
      await screen.findByText(/test licence/, {}, { timeout: 3000 })
    ).toBeInTheDocument();
    expect(screen.getByText(/fixture source/)).toBeInTheDocument();
    expect(screen.getByText(/sha256 abcdef/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Check updates' }));
    expect(await screen.findByText(/update available/)).toBeInTheDocument();
    expect(listId).toBeTruthy();
  });

  it('activates a retained older version through the rollback control', async () => {
    const first = await installVersion('January', 'etag-1', 2100);
    const second = await installVersion('February', 'etag-2', 2200);
    const lists = await getRatingLists();
    const onChanged = jest.fn();
    render(<RatingLibraryManager lists={lists} onChanged={onChanged} />);

    const useButtons = await screen.findAllByRole('button', {
      name: 'Use this version',
    });
    expect(useButtons).toHaveLength(1);
    fireEvent.click(useButtons[0]);

    await waitFor(() => expect(onChanged).toHaveBeenCalled());
    const reordered = await getRatingLists();
    expect(reordered.map((list) => list.id)).toEqual([first, second]);
  });

  it('downloads through the UI and reports installed entries', async () => {
    const onChanged = jest.fn();
    const text = `${payloadText}\n`;
    mockedInvoke.mockImplementation(async (command, args) => {
      if (command === 'rating_source_registry') return [source] as never;
      if (command === 'rating_download_prepare') {
        return {
          sessionId: 'session-ui',
          entriesPath: '/tmp/openswissmanager-rating-session-ui/entries.jsonl',
          entryCount: 1,
          source,
          provenance: {
            source_key: 'test-source',
            source_date: '2026-01-01',
            remote_etag: 'ui-etag',
            sha256: 'abcdef',
          },
          remote: { etag: 'ui-etag' },
        } as never;
      }
      if (command === 'rating_download_read') {
        const request = (args as { request: { offset: number } }).request;
        return {
          text: request.offset === 0 ? text : '',
          nextOffset: request.offset === 0 ? text.length : request.offset,
          done: true,
        } as never;
      }
      if (
        command === 'rating_download_cleanup' ||
        command === 'rating_source_probe_remote'
      ) {
        if (command === 'rating_source_probe_remote') {
          return { source, remote: { etag: 'ui-etag' } } as never;
        }
        return undefined as never;
      }
      throw new Error(`unexpected command ${command}`);
    });

    render(<RatingLibraryManager lists={[]} onChanged={onChanged} />);
    const download = await screen.findByRole('button', {
      name: 'Download / update',
    });
    await waitFor(() => expect(download).not.toBeDisabled());
    fireEvent.click(download);

    expect(
      await screen.findByText('Downloaded and installed 1 rating-list entries')
    ).toBeInTheDocument();
    expect(onChanged).toHaveBeenCalled();
    expect((await getRatingLists())[0]).toMatchObject({
      sourceKey: 'test-source',
      entryCount: 1,
      status: 'ready',
    });
  });
});
