import { clearAll, db } from '@/lib/db';
import {
  bestRatingEntryForIdentity,
  importRatingEntries,
  importRatingListFile,
  queryRatingEntries,
  refreshParticipantsFromRatingLibrary,
  setRatingListOrder,
} from '@/lib/rating-library';

describe('indexed rating-library storage', () => {
  beforeEach(async () => {
    await clearAll();
  });

  it('imports immutable versions and uses newest-first precedence by default', async () => {
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2000 }],
      'January'
    );
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2200 }],
      'February'
    );

    const lists = await db.getRatingLists();
    expect(lists).toHaveLength(2);
    expect(lists[0]).toMatchObject({
      name: 'February',
      priority: 0,
      entryCount: 1,
      status: 'ready',
    });
    expect(lists[1]).toMatchObject({ name: 'January', priority: 1 });

    await expect(
      bestRatingEntryForIdentity({ fideId: 123 })
    ).resolves.toMatchObject({ listName: 'February', rating: 2200 });
    await expect(db.getRatingEntryCount()).resolves.toBe(2);
  });

  it('uses explicit list precedence for identity lookup', async () => {
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2000 }],
      'January'
    );
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2200 }],
      'February'
    );
    const lists = await db.getRatingLists();
    const january = lists.find((list) => list.name === 'January')!;
    const february = lists.find((list) => list.name === 'February')!;
    await setRatingListOrder([january.id, february.id]);

    await expect(
      bestRatingEntryForIdentity({ fideId: 123 })
    ).resolves.toMatchObject({ listName: 'January', rating: 2000 });
  });

  it('prefers exact external IDs over same-name fallback in newer lists', async () => {
    await importRatingEntries(
      [{ name: 'Alice Smith', fide_id: 123, rating: 2000 }],
      'January'
    );
    await importRatingEntries(
      [{ name: 'Alice Smith', rating: 2200 }],
      'February'
    );

    await expect(
      bestRatingEntryForIdentity({ fideId: 123, name: 'Alice Smith' })
    ).resolves.toMatchObject({ listName: 'January', rating: 2000 });
  });

  it('searches exact IDs, partial names, federation, and rating ranges', async () => {
    await importRatingEntries(
      [
        {
          name: 'Alpha Smith',
          fide_id: 123,
          rating: 2100,
          federation: 'ENG',
          club: 'North Club',
        },
        {
          name: 'Beta Jones',
          national_id: 'NAT-9',
          chess_results_uid: 77,
          national_rating: 2050,
          federation: 'FRA',
        },
      ],
      'March'
    );

    await expect(queryRatingEntries('123')).resolves.toMatchObject([
      { name: 'Alpha Smith' },
    ]);
    await expect(queryRatingEntries('smith')).resolves.toMatchObject([
      { name: 'Alpha Smith' },
    ]);
    await expect(queryRatingEntries('sm')).resolves.toMatchObject([
      { name: 'Alpha Smith' },
    ]);
    await expect(queryRatingEntries('NAT-9')).resolves.toMatchObject([
      { name: 'Beta Jones' },
    ]);
    await expect(
      bestRatingEntryForIdentity({ chessResultsUid: 77 })
    ).resolves.toMatchObject({ name: 'Beta Jones' });
    await expect(
      bestRatingEntryForIdentity({ nationalId: 'nat-9' })
    ).resolves.toMatchObject({ name: 'Beta Jones' });
    await expect(
      bestRatingEntryForIdentity({ name: 'jones beta' })
    ).resolves.toMatchObject({ name: 'Beta Jones' });
    await expect(
      queryRatingEntries('', 10, { minRating: 2000, maxRating: 2100 })
    ).resolves.toHaveLength(2);
    await expect(
      queryRatingEntries('', 10, { federation: 'eng' })
    ).resolves.toMatchObject([{ name: 'Alpha Smith' }]);
    await expect(queryRatingEntries('north club')).resolves.toMatchObject([
      { name: 'Alpha Smith' },
    ]);
  });

  it('ranks exact numeric IDs before incidental substring matches across list precedence', async () => {
    await importRatingEntries(
      [{ name: 'Exact Match', fide_id: 12345, rating: 1800 }],
      'Exact older'
    );
    await importRatingEntries(
      [
        {
          name: 'Incidental Match',
          fide_id: 999,
          rating: 2600,
          club: 'Club 12345',
        },
      ],
      'Partial newer'
    );

    await expect(queryRatingEntries('12345', 1)).resolves.toMatchObject([
      { name: 'Exact Match' },
    ]);
  });

  it('refreshes participants without erasing metadata missing from sparse rows', async () => {
    await importRatingEntries(
      [
        {
          name: 'Alice Smith',
          fide_id: 123,
          rating: 2000,
          federation: 'ENG',
          club: 'Old Club',
        },
      ],
      'January'
    );
    await importRatingEntries(
      [{ name: 'Alice Smith', fide_id: 123, rating: 2200 }],
      'February'
    );
    const participant = {
      name: 'Alice Smith',
      fideId: 123,
      seed: 7,
      federation: 'ENG',
      club: 'Current Club',
      nationalId: 'N-1',
    };
    let saved: typeof participant | undefined;
    const updated = await refreshParticipantsFromRatingLibrary(
      [participant],
      async (next) => {
        saved = next;
      }
    );

    expect(updated).toBe(1);
    expect(saved).toMatchObject({
      rating: 2200,
      federation: 'ENG',
      club: 'Current Club',
      nationalId: 'N-1',
      seed: 7,
    });
  });

  it('skips redundant participant writes when rating metadata is already current', async () => {
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2200, federation: 'ENG' }],
      'February'
    );
    const participant = {
      name: 'Alice',
      fideId: 123,
      rating: 2200,
      federation: 'ENG',
      source: 'February',
      seed: 1,
    };
    let writes = 0;
    const updated = await refreshParticipantsFromRatingLibrary(
      [participant],
      async () => {
        writes += 1;
      }
    );
    expect(updated).toBe(0);
    expect(writes).toBe(0);
  });

  it('uses batched participant writes when a bulk update callback is available', async () => {
    await importRatingEntries(
      [
        { name: 'Alice', fide_id: 1, rating: 2001 },
        { name: 'Beta', fide_id: 2, rating: 2002 },
      ],
      'Batch'
    );
    const participants: Array<{
      name: string;
      fideId: number;
      seed: number;
      rating?: number;
    }> = [
      { name: 'Alice', fideId: 1, seed: 1 },
      { name: 'Beta', fideId: 2, seed: 2 },
    ];
    const batches: Array<typeof participants> = [];
    let singleWrites = 0;

    const updated = await refreshParticipantsFromRatingLibrary(
      participants,
      async () => {
        singleWrites += 1;
      },
      {
        updateParticipants: async (rows) => {
          batches.push(rows);
        },
      }
    );

    expect(updated).toBe(2);
    expect(singleWrites).toBe(0);
    expect(batches).toHaveLength(1);
    expect(batches[0]).toHaveLength(2);
    expect(batches[0].map((row) => row.rating)).toEqual([2001, 2002]);
  });

  it('does not expose entries from an aborted import', async () => {
    const session = await db.beginRatingListImport({
      name: 'Aborted',
      importedAt: 1,
    });
    await session.addEntries([
      {
        id: `${session.listId}::fide:1`,
        listId: session.listId,
        listName: 'Aborted',
        importedAt: 1,
        name: 'Hidden',
        fideId: 1,
      },
    ]);
    await session.abort();

    await expect(db.getRatingLists()).resolves.toEqual([]);
    await expect(queryRatingEntries('Hidden')).resolves.toEqual([]);
    await expect(db.getRatingEntryCount()).resolves.toBe(0);
  });
  it('streams a CSV file end-to-end with progress and indexed lookup', async () => {
    const csv = [
      'name,rating,fide_id,federation',
      'Stream One,2001,501,ENG',
      'Stream Two,2002,502,FRA',
      'Stream Three,2003,503,GER',
    ].join('\n');
    const progress: number[] = [];
    const count = await importRatingListFile(new File([csv], 'stream.csv'), {
      onProgress: (event) => progress.push(event.playersImported),
    });

    expect(count).toBe(3);
    expect(progress.at(-1)).toBe(3);
    await expect(
      bestRatingEntryForIdentity({ fideId: 502 })
    ).resolves.toMatchObject({ name: 'Stream Two', rating: 2002 });
    await expect(queryRatingEntries('stream three')).resolves.toMatchObject([
      { name: 'Stream Three' },
    ]);
  });

  it('streams BOM-prefixed multiline quoted CSV rows without splitting them', async () => {
    const csv =
      '\ufeffname,rating,club\nAlice,2100,"North\nClub"\nBeta,2050,South\n';
    const count = await importRatingListFile(new File([csv], 'multiline.csv'));
    expect(count).toBe(2);
    await expect(queryRatingEntries('alice')).resolves.toMatchObject([
      { name: 'Alice', club: 'North\nClub', rating: 2100 },
    ]);
    await expect(queryRatingEntries('beta')).resolves.toMatchObject([
      { name: 'Beta', club: 'South' },
    ]);
  });

  it('cancelling after the first stored batch removes all staged rows', async () => {
    const rows = ['name,rating,fide_id'];
    for (let index = 0; index < 600; index += 1) {
      rows.push(`Cancel ${index},${1800 + (index % 400)},${1000 + index}`);
    }
    const controller = new AbortController();
    let callbacks = 0;
    await expect(
      importRatingListFile(new File([rows.join('\n')], 'cancel.csv'), {
        signal: controller.signal,
        onProgress: () => {
          callbacks += 1;
          if (callbacks === 1) controller.abort();
        },
      })
    ).rejects.toMatchObject({ name: 'AbortError' });
    expect(callbacks).toBe(1);
    await expect(db.getRatingLists()).resolves.toEqual([]);
    await expect(db.getRatingEntryCount()).resolves.toBe(0);
    await expect(queryRatingEntries('cancel 1')).resolves.toEqual([]);
  });

  it('cancellation after the final batch still prevents commit', async () => {
    const controller = new AbortController();
    await expect(
      importRatingListFile(new File(['name,fide_id\nFinal,123'], 'final.csv'), {
        signal: controller.signal,
        onProgress: () => controller.abort(),
      })
    ).rejects.toMatchObject({ name: 'AbortError' });
    await expect(db.getRatingLists()).resolves.toEqual([]);
    await expect(db.getRatingEntryCount()).resolves.toBe(0);
  });

  it('restores exported list versions with explicit precedence intact', async () => {
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2000 }],
      'January'
    );
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2200 }],
      'February'
    );
    const initialLists = await db.getRatingLists();
    const january = initialLists.find((list) => list.name === 'January')!;
    const february = initialLists.find((list) => list.name === 'February')!;
    await setRatingListOrder([january.id, february.id]);
    const [lists, entries] = await Promise.all([
      db.getRatingLists(),
      db.exportRatingEntries(),
    ]);

    await clearAll();
    await db.importRatingLibrarySnapshot(lists, entries);

    await expect(db.getRatingLists()).resolves.toMatchObject([
      { id: january.id, priority: 0 },
      { id: february.id, priority: 1 },
    ]);
    await expect(
      bestRatingEntryForIdentity({ fideId: 123 })
    ).resolves.toMatchObject({ listName: 'January', rating: 2000 });
    await expect(db.getRatingEntryCount()).resolves.toBe(2);
  });

  it('migrates colliding legacy IndexedDB rows into distinct immutable versions', async () => {
    const fake = globalThis.indexedDB as unknown as {
      preExistingStores: string[];
      preExistingData: Record<string, Array<Record<string, unknown>>>;
    };
    const makeRow = (importedAt: number, rating: number) => ({
      id: `Legacy list::fide:${importedAt}`,
      listName: 'Legacy list',
      importedAt,
      name: 'Legacy Player',
      fideId: importedAt,
      rating,
    });
    fake.preExistingStores = ['ratingEntries'];
    fake.preExistingData = {
      ratingEntries: [makeRow(99, 1999), makeRow(98, 1888)],
    };
    try {
      let freshDb: typeof db | undefined;
      jest.isolateModules(() => {
        freshDb = (require('@/lib/db') as typeof import('@/lib/db')).db;
      });
      const lists = await freshDb!.getRatingLists();
      expect(lists).toHaveLength(2);
      expect(lists.map((list) => list.entryCount)).toEqual([1, 1]);
      await expect(freshDb!.exportRatingEntries()).resolves.toHaveLength(2);
      const rawStore = (
        fake as unknown as {
          lastDb: { getStore: (name: string) => unknown };
        }
      ).lastDb.getStore('ratingEntries') as {
        records: Map<string, unknown>;
      };
      expect(rawStore.records.size).toBe(2);
      await expect(
        freshDb!.findRatingEntriesByIdentity({ fideId: 99 })
      ).resolves.toMatchObject([{ rating: 1999 }]);

      await freshDb!.setRatingListOrder([lists[1].id, lists[0].id]);
      await expect(
        freshDb!.findRatingEntriesByIdentity({ fideId: 98 })
      ).resolves.toMatchObject([{ rating: 1888 }]);
    } finally {
      fake.preExistingStores = [];
      fake.preExistingData = {};
    }
  });

  it('duplicate player rows within one file resolve last-wins without duplicate entries', async () => {
    const count = await importRatingListFile(
      new File(
        ['name,fide_id,rating\nDuplicate,123,2000\nDuplicate,123,2100'],
        'duplicates.csv'
      )
    );
    expect(count).toBe(1);
    await expect(db.getRatingEntryCount()).resolves.toBe(1);
    await expect(
      bestRatingEntryForIdentity({ fideId: 123 })
    ).resolves.toMatchObject({ rating: 2100 });
  });

  it('empty or unparsable file imports do not create empty versions', async () => {
    await expect(
      importRatingListFile(new File([''], 'empty.csv'))
    ).resolves.toBe(0);
    await expect(db.getRatingLists()).resolves.toEqual([]);
    await expect(db.getRatingEntryCount()).resolves.toBe(0);
  });

  it('pre-aborted file imports leave no partial version visible', async () => {
    const controller = new AbortController();
    controller.abort();
    await expect(
      importRatingListFile(new File(['name\nHidden'], 'hidden.csv'), {
        signal: controller.signal,
      })
    ).rejects.toMatchObject({ name: 'AbortError' });
    await expect(db.getRatingLists()).resolves.toEqual([]);
    await expect(db.getRatingEntryCount()).resolves.toBe(0);
  });
});
