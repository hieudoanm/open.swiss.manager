/* Validate the Tauri SQLite backend against a real in-memory SQLite engine.
 * The plugin adapter below implements the small execute/select surface used
 * by src/lib/db.ts while sql.js provides actual SQLite semantics. */

export {};

jest.mock('@tauri-apps/plugin-sql', () => ({
  __esModule: true,
  default: {
    load: jest.fn(async () => {
      const globalState = globalThis as unknown as {
        __ratingSqlJsDatabase?: {
          run: (sql: string, args?: unknown[]) => void;
          prepare: (sql: string) => {
            bind: (args?: unknown[]) => void;
            step: () => boolean;
            getAsObject: () => Record<string, unknown>;
            free: () => void;
          };
        };
        __ratingSqlLegacyRows?: string[];
        __ratingSqlLegacySeeded?: boolean;
        __ratingSqlDisableFts?: boolean;
      };
      if (!globalState.__ratingSqlJsDatabase) {
        const initSqlJs = (
          await import('sql.js/dist/sql-wasm-inline.js' as 'sql.js')
        ).default;
        const SQL = await initSqlJs();
        globalState.__ratingSqlJsDatabase = new SQL.Database() as never;
      }
      const sqlite = globalState.__ratingSqlJsDatabase;
      return {
        execute: async (sql: string, args: unknown[] = []) => {
          if (
            globalState.__ratingSqlDisableFts &&
            sql.includes('CREATE VIRTUAL TABLE')
          ) {
            throw new Error('fts disabled');
          }
          sqlite.run(sql, args as never);
          if (
            sql.includes('CREATE TABLE IF NOT EXISTS docs') &&
            globalState.__ratingSqlLegacyRows &&
            !globalState.__ratingSqlLegacySeeded
          ) {
            globalState.__ratingSqlLegacySeeded = true;
            for (const [
              index,
              data,
            ] of globalState.__ratingSqlLegacyRows.entries()) {
              sqlite.run(
                'INSERT INTO docs(store,id,tournament_id,data) VALUES($1,$2,$3,$4)',
                ['ratingEntries', `legacy-${index}`, '', data] as never
              );
            }
          }
          return { rowsAffected: 0 };
        },
        select: async <T>(sql: string, args: unknown[] = []): Promise<T> => {
          const statement = sqlite.prepare(sql);
          try {
            statement.bind(args as never);
            const rows: unknown[] = [];
            while (statement.step()) rows.push(statement.getAsObject());
            return rows as T;
          } finally {
            statement.free();
          }
        },
      };
    }),
  },
}));

const loadFreshDb = async (): Promise<typeof import('@/lib/db').db> => {
  (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ =
    {};
  let fresh: typeof import('@/lib/db') | undefined;
  jest.isolateModules(() => {
    fresh = require('@/lib/db') as typeof import('@/lib/db');
  });
  return fresh!.db;
};

const resetSqlState = (): void => {
  const globalState = globalThis as unknown as Record<string, unknown>;
  delete globalState.__ratingSqlJsDatabase;
  delete globalState.__ratingSqlLegacyRows;
  delete globalState.__ratingSqlLegacySeeded;
  delete globalState.__ratingSqlDisableFts;
};

describe('SQLite indexed rating-library backend', () => {
  beforeEach(resetSqlState);
  afterEach(() => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    resetSqlState();
  });

  it('updates participant documents in batched multi-row statements', async () => {
    const db = await loadFreshDb();
    await db.createTournament({
      id: 't1',
      name: 'Batch',
      description: '',
      format: 'swiss',
      status: 'draft',
      maxParticipants: 8,
      createdAt: 1,
      updatedAt: 1,
    });
    await db.createParticipants([
      { id: 'p1', tournamentId: 't1', name: 'One', seed: 1 },
      { id: 'p2', tournamentId: 't1', name: 'Two', seed: 2 },
    ]);
    await db.updateParticipants([
      { id: 'p1', tournamentId: 't1', name: 'One Updated', seed: 1 },
      { id: 'p2', tournamentId: 't1', name: 'Two Updated', seed: 2 },
    ]);
    await expect(db.getParticipants('t1')).resolves.toMatchObject([
      { name: 'One Updated' },
      { name: 'Two Updated' },
    ]);
  });

  it('imports, searches, orders precedence, and looks up exact identities', async () => {
    const db = await loadFreshDb();
    const first = await db.beginRatingListImport({
      name: 'January',
      importedAt: 1,
    });
    await first.addEntries([
      {
        id: `${first.listId}::fide:123`,
        listId: first.listId,
        listName: 'January',
        importedAt: 1,
        name: 'Alice Smith',
        fideId: 123,
        rating: 2000,
        federation: 'ENG',
      },
      {
        id: `${first.listId}::fide:124`,
        listId: first.listId,
        listName: 'January',
        importedAt: 1,
        name: "José D'Arcy",
        fideId: 124,
        rating: 1990,
        federation: 'ESP',
      },
    ]);
    await first.commit();

    const second = await db.beginRatingListImport({
      name: 'February',
      importedAt: 2,
    });
    await second.addEntries([
      {
        id: `${second.listId}::fide:123`,
        listId: second.listId,
        listName: 'February',
        importedAt: 2,
        name: 'Alice Smith',
        fideId: 123,
        rating: 2200,
        federation: 'ENG',
      },
      {
        id: `${second.listId}::nat:NAT-9`,
        listId: second.listId,
        listName: 'February',
        importedAt: 2,
        name: 'Beta Jones',
        nationalId: 'NAT-9',
        nationalRating: 2050,
        federation: 'FRA',
      },
      {
        id: `${second.listId}::cr:77`,
        listId: second.listId,
        listName: 'February',
        importedAt: 2,
        name: 'Gamma Chessresults',
        chessResultsUid: 77,
        rating: 1950,
      },
    ]);
    await second.commit();

    await expect(db.getRatingLists()).resolves.toMatchObject([
      { name: 'February', priority: 0, entryCount: 3 },
      { name: 'January', priority: 1, entryCount: 2 },
    ]);
    await expect(
      db.findRatingEntriesByIdentity({ fideId: 123 })
    ).resolves.toMatchObject([{ listName: 'February', rating: 2200 }]);
    await expect(
      db.searchRatingEntries({ query: 'smith', limit: 10 })
    ).resolves.toHaveLength(2);
    await expect(
      db.searchRatingEntries({ query: 'al', limit: 10 })
    ).resolves.toHaveLength(2);
    await expect(
      db.findRatingEntriesByIdentity({ chessResultsUid: 77 })
    ).resolves.toMatchObject([{ name: 'Gamma Chessresults' }]);
    await expect(
      db.findRatingEntriesByIdentity({ nationalId: 'nat-9' })
    ).resolves.toMatchObject([{ name: 'Beta Jones' }]);
    await expect(
      db.findRatingEntriesByIdentity({ name: 'jones beta' })
    ).resolves.toMatchObject([{ name: 'Beta Jones' }]);
    await expect(
      db.searchRatingEntries({ query: 'NAT-9', limit: 10 })
    ).resolves.toMatchObject([{ name: 'Beta Jones' }]);
    await expect(
      db.searchRatingEntries({ query: 'jose d arcy', limit: 10 })
    ).resolves.toMatchObject([{ name: "José D'Arcy" }]);
    await expect(
      db.searchRatingEntries({
        query: '',
        limit: 10,
        minRating: 2100,
        federation: 'eng',
      })
    ).resolves.toMatchObject([{ rating: 2200 }]);

    const lists = await db.getRatingLists();
    await db.setRatingListOrder([lists[1].id, lists[0].id]);
    await expect(
      db.findRatingEntriesByIdentity({ fideId: 123 })
    ).resolves.toMatchObject([{ listName: 'January', rating: 2000 }]);
  });

  it('ranks exact numeric IDs before incidental substring matches across list precedence', async () => {
    const db = await loadFreshDb();
    const exact = await db.beginRatingListImport({
      name: 'Exact older',
      importedAt: 1,
    });
    await exact.addEntries([
      {
        id: `${exact.listId}::fide:12345`,
        listId: exact.listId,
        listName: 'Exact older',
        importedAt: 1,
        name: 'Exact Match',
        fideId: 12345,
        rating: 1800,
      },
    ]);
    await exact.commit();
    const partial = await db.beginRatingListImport({
      name: 'Partial newer',
      importedAt: 2,
    });
    await partial.addEntries([
      {
        id: `${partial.listId}::fide:999`,
        listId: partial.listId,
        listName: 'Partial newer',
        importedAt: 2,
        name: 'Incidental Match',
        fideId: 999,
        rating: 2600,
        club: 'Club 12345',
      },
    ]);
    await partial.commit();

    await expect(
      db.searchRatingEntries({ query: '12345', limit: 1 })
    ).resolves.toMatchObject([{ name: 'Exact Match' }]);
  });

  it('prefers exact external IDs over same-name fallback in newer lists', async () => {
    const db = await loadFreshDb();
    const first = await db.beginRatingListImport({
      name: 'January',
      importedAt: 1,
    });
    await first.addEntries([
      {
        id: `${first.listId}::fide:123`,
        listId: first.listId,
        listName: 'January',
        importedAt: 1,
        name: 'Alice Smith',
        fideId: 123,
        rating: 2000,
      },
    ]);
    await first.commit();
    const second = await db.beginRatingListImport({
      name: 'February',
      importedAt: 2,
    });
    await second.addEntries([
      {
        id: `${second.listId}::name:alice smith`,
        listId: second.listId,
        listName: 'February',
        importedAt: 2,
        name: 'Alice Smith',
        rating: 2200,
      },
    ]);
    await second.commit();

    const matches = await db.findRatingEntriesByIdentity({
      fideId: 123,
      name: 'Alice Smith',
    });
    expect(matches[0]).toMatchObject({ listName: 'January', rating: 2000 });
  });

  it('resolves duplicate player rows last-wins within one imported version', async () => {
    const db = await loadFreshDb();
    const session = await db.beginRatingListImport({
      name: 'Duplicates',
      importedAt: 1,
    });
    const row = (rating: number) => ({
      id: `${session.listId}::fide:123`,
      listId: session.listId,
      listName: 'Duplicates',
      importedAt: 1,
      name: 'Duplicate Player',
      fideId: 123,
      rating,
    });
    await session.addEntries([row(2000), row(2100)]);
    await session.commit();

    await expect(db.getRatingEntryCount()).resolves.toBe(1);
    await expect(
      db.findRatingEntriesByIdentity({ fideId: 123 })
    ).resolves.toMatchObject([{ rating: 2100 }]);
    await expect(
      db.searchRatingEntries({ query: 'duplicate play', limit: 5 })
    ).resolves.toHaveLength(1);
  });

  it('rolls back an aborted import atomically', async () => {
    const db = await loadFreshDb();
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
    await expect(db.getRatingEntryCount()).resolves.toBe(0);
    await expect(
      db.searchRatingEntries({ query: 'Hidden', limit: 10 })
    ).resolves.toEqual([]);
  });

  it('falls back to portable trigram postings when FTS is unavailable', async () => {
    (
      globalThis as unknown as { __ratingSqlDisableFts?: boolean }
    ).__ratingSqlDisableFts = true;
    const db = await loadFreshDb();
    const session = await db.beginRatingListImport({
      name: 'Fallback',
      importedAt: 1,
    });
    await session.addEntries([
      {
        id: `${session.listId}::fide:321`,
        listId: session.listId,
        listName: 'Fallback',
        importedAt: 1,
        name: 'Trigram Fallback Player',
        fideId: 321,
        rating: 2000,
      },
    ]);
    await session.commit();

    await expect(
      db.searchRatingEntries({ query: 'fallback play', limit: 5 })
    ).resolves.toMatchObject([{ name: 'Trigram Fallback Player' }]);
  });

  it('rebuilds a missing substring index from immutable entry payloads', async () => {
    const db = await loadFreshDb();
    const session = await db.beginRatingListImport({
      name: 'Reindex',
      importedAt: 1,
    });
    await session.addEntries([
      {
        id: `${session.listId}::fide:456`,
        listId: session.listId,
        listName: 'Reindex',
        importedAt: 1,
        name: 'Reindex Player',
        fideId: 456,
        rating: 2100,
      },
    ]);
    await session.commit();

    const sqlite = (
      globalThis as unknown as {
        __ratingSqlJsDatabase?: {
          run: (sql: string, args?: unknown[]) => void;
        };
      }
    ).__ratingSqlJsDatabase;
    sqlite?.run("DELETE FROM rating_schema_meta WHERE key='rating_index_mode'");
    sqlite?.run('DELETE FROM rating_entry_fts');
    sqlite?.run('DELETE FROM rating_entry_trigrams');

    const reloaded = await loadFreshDb();
    await expect(
      reloaded.searchRatingEntries({ query: 'reindex play', limit: 5 })
    ).resolves.toMatchObject([{ name: 'Reindex Player' }]);
  });

  it('restores exported list versions with explicit precedence intact', async () => {
    const db = await loadFreshDb();
    const first = await db.beginRatingListImport({
      name: 'January',
      importedAt: 1,
    });
    await first.addEntries([
      {
        id: `${first.listId}::fide:123`,
        listId: first.listId,
        listName: 'January',
        importedAt: 1,
        name: 'Alice',
        fideId: 123,
        rating: 2000,
      },
    ]);
    await first.commit();
    const second = await db.beginRatingListImport({
      name: 'February',
      importedAt: 2,
    });
    await second.addEntries([
      {
        id: `${second.listId}::fide:123`,
        listId: second.listId,
        listName: 'February',
        importedAt: 2,
        name: 'Alice',
        fideId: 123,
        rating: 2200,
      },
    ]);
    await second.commit();
    const initial = await db.getRatingLists();
    await db.setRatingListOrder([initial[1].id, initial[0].id]);
    const [lists, entries] = await Promise.all([
      db.getRatingLists(),
      db.exportRatingEntries(),
    ]);

    await db.importRatingLibrarySnapshot(lists, entries);
    await expect(db.getRatingLists()).resolves.toMatchObject([
      { name: 'January', priority: 0 },
      { name: 'February', priority: 1 },
    ]);
    await expect(
      db.findRatingEntriesByIdentity({ fideId: 123 })
    ).resolves.toMatchObject([{ listName: 'January', rating: 2000 }]);
  });

  it('migrates legacy JSON rows into immutable indexed versions', async () => {
    const legacy = {
      id: 'Legacy list::fide:99',
      listName: 'Legacy list',
      importedAt: 99,
      name: 'Legacy Player',
      fideId: 99,
      rating: 1999,
    };
    const olderSparse = {
      id: 'Legacy list::fide:100',
      listName: 'Legacy list',
      importedAt: 98,
      name: 'Sparse Legacy',
      fideId: 100,
      rating: 1800,
    };
    (
      globalThis as unknown as { __ratingSqlLegacyRows?: string[] }
    ).__ratingSqlLegacyRows = [
      JSON.stringify(legacy),
      JSON.stringify(olderSparse),
    ];
    const db = await loadFreshDb();

    await expect(db.getRatingLists()).resolves.toMatchObject([
      {
        name: 'Legacy list',
        priority: 0,
        entryCount: 1,
        status: 'ready',
        importedAt: 99,
      },
      {
        name: 'Legacy list',
        priority: 1,
        entryCount: 1,
        status: 'ready',
        importedAt: 98,
      },
    ]);
    await expect(
      db.findRatingEntriesByIdentity({ fideId: 99 })
    ).resolves.toMatchObject([{ name: 'Legacy Player', rating: 1999 }]);
    await expect(
      db.searchRatingEntries({ query: 'legacy play', limit: 5 })
    ).resolves.toMatchObject([{ name: 'Legacy Player' }]);
    await expect(
      db.findRatingEntriesByIdentity({ fideId: 100 })
    ).resolves.toMatchObject([
      {
        name: 'Sparse Legacy',
        rating: 1800,
      },
    ]);
  });

  it('preserves colliding player rows across migrated versions of one list', async () => {
    const legacyId = 'Legacy list::fide:99';
    const makeRow = (importedAt: number, rating: number): string =>
      JSON.stringify({
        id: legacyId,
        listName: 'Legacy list',
        importedAt,
        name: 'Legacy Player',
        fideId: 99,
        rating,
      });
    (
      globalThis as unknown as { __ratingSqlLegacyRows?: string[] }
    ).__ratingSqlLegacyRows = [makeRow(99, 1999), makeRow(98, 1888)];
    const db = await loadFreshDb();

    const lists = await db.getRatingLists();
    expect(lists).toHaveLength(2);
    expect(lists.map((list) => list.entryCount)).toEqual([1, 1]);
    await expect(db.exportRatingEntries()).resolves.toHaveLength(2);
    await expect(
      db.findRatingEntriesByIdentity({ fideId: 99 })
    ).resolves.toMatchObject([{ rating: 1999 }]);

    await db.setRatingListOrder([lists[1].id, lists[0].id]);
    await expect(
      db.findRatingEntriesByIdentity({ fideId: 99 })
    ).resolves.toMatchObject([{ rating: 1888 }]);
    await expect(db.exportRatingEntries()).resolves.toHaveLength(2);
  });
});
