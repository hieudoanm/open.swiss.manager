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

const loadFreshRatingModules = async (): Promise<{
  db: typeof import('@/lib/db').db;
  importRatingListFile: typeof import('@/lib/rating-library').importRatingListFile;
}> => {
  (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ =
    {};
  let fresh:
    | {
        db: typeof import('@/lib/db').db;
        importRatingListFile: typeof import('@/lib/rating-library').importRatingListFile;
      }
    | undefined;
  jest.isolateModules(() => {
    fresh = {
      db: (require('@/lib/db') as typeof import('@/lib/db')).db,
      importRatingListFile: (
        require('@/lib/rating-library') as typeof import('@/lib/rating-library')
      ).importRatingListFile,
    };
  });
  return fresh!;
};

const resetSqlState = (): void => {
  const globalState = globalThis as unknown as Record<string, unknown>;
  delete globalState.__ratingSqlJsDatabase;
  delete globalState.__ratingSqlLegacyRows;
  delete globalState.__ratingSqlLegacySeeded;
  delete globalState.__ratingSqlDisableFts;
};

const benchmarkSize = Number.parseInt(
  process.env.RATING_BENCH_SIZE ?? '50000',
  10
);

describe('SQLite rating-library scale benchmark', () => {
  beforeEach(resetSqlState);
  afterEach(() => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
    resetSqlState();
  });

  it('imports and queries a large synthetic national-scale list with indexed lookups', async () => {
    const { db, importRatingListFile } = await loadFreshRatingModules();
    const csvRows = ['name,rating,fide_id,federation,club'];
    for (let id = 1; id <= benchmarkSize; id += 1) {
      csvRows.push(
        `Benchmark Player ${id},${1200 + (id % 1600)},${id},${
          ['ENG', 'FRA', 'GER', 'AUT'][id % 4]
        },Club ${id % 200}`
      );
    }
    const started = performance.now();
    const heapBefore = process.memoryUsage().heapUsed;
    const imported = await importRatingListFile(
      new File([csvRows.join('\n')], 'benchmark.csv')
    );
    expect(imported).toBe(benchmarkSize);
    const importMs = performance.now() - started;
    const importHeapDeltaMb =
      (process.memoryUsage().heapUsed - heapBefore) / (1024 * 1024);
    await expect(db.getRatingEntryCount()).resolves.toBe(benchmarkSize);

    const exactStarted = performance.now();
    for (let index = 0; index < 25; index += 1) {
      const fideId = 1 + ((index * 397) % benchmarkSize);
      const matches = await db.findRatingEntriesByIdentity({ fideId });
      expect(matches[0]?.fideId).toBe(fideId);
    }
    const exactMs = (performance.now() - exactStarted) / 25;

    const partialStarted = performance.now();
    for (let index = 0; index < 10; index += 1) {
      const results = await db.searchRatingEntries({
        query: `player ${1000 + index * 37}`,
        limit: 10,
      });
      expect(results.length).toBeGreaterThan(0);
    }
    const partialMs = (performance.now() - partialStarted) / 10;

    const filterStarted = performance.now();
    const filtered = await db.searchRatingEntries({
      query: '',
      limit: 25,
      minRating: 2000,
      maxRating: 2100,
      federation: 'ENG',
    });
    const filterMs = performance.now() - filterStarted;
    expect(filtered.length).toBeGreaterThan(0);

    console.log(
      `[rating-benchmark] size=${benchmarkSize} importMs=${importMs.toFixed(1)} heapDeltaMb=${importHeapDeltaMb.toFixed(1)} exactMs=${exactMs.toFixed(2)} partialMs=${partialMs.toFixed(2)} filterMs=${filterMs.toFixed(2)}`
    );
    // Generous ceilings make this a regression test rather than a flaky
    // hardware benchmark; the logged values are the actual measurements.
    expect(exactMs).toBeLessThan(100);
    expect(partialMs).toBeLessThan(250);
    expect(filterMs).toBeLessThan(250);
  }, 120000);

  it('migrates a large legacy JSON library in bounded batches', async () => {
    const migrationSize = Number.parseInt(
      process.env.RATING_MIGRATION_BENCH_SIZE ?? '10000',
      10
    );
    (
      globalThis as unknown as { __ratingSqlLegacyRows?: string[] }
    ).__ratingSqlLegacyRows = Array.from(
      { length: migrationSize },
      (_, index) => {
        const id = index + 1;
        return JSON.stringify({
          id: `Legacy benchmark::fide:${id}`,
          listName: 'Legacy benchmark',
          importedAt: 100,
          name: `Legacy Benchmark Player ${id}`,
          fideId: id,
          rating: 1200 + (id % 1600),
          federation: ['ENG', 'FRA', 'GER', 'AUT'][id % 4],
        });
      }
    );
    const db = await loadFreshDb();
    const heapBefore = process.memoryUsage().heapUsed;
    const started = performance.now();
    const lists = await db.getRatingLists();
    const migrationMs = performance.now() - started;
    const heapDeltaMb =
      (process.memoryUsage().heapUsed - heapBefore) / (1024 * 1024);

    expect(lists).toHaveLength(1);
    expect(lists[0]).toMatchObject({
      name: 'Legacy benchmark',
      entryCount: migrationSize,
      status: 'ready',
    });
    await expect(
      db.findRatingEntriesByIdentity({ fideId: migrationSize })
    ).resolves.toMatchObject([{ rating: 1200 + (migrationSize % 1600) }]);
    await expect(
      db.searchRatingEntries({
        query: `player ${migrationSize}`,
        limit: 5,
      })
    ).resolves.not.toHaveLength(0);
    console.log(
      `[rating-migration-benchmark] size=${migrationSize} migrationMs=${migrationMs.toFixed(1)} heapDeltaMb=${heapDeltaMb.toFixed(1)}`
    );
    expect(migrationMs).toBeLessThan(30000);
  }, 60000);
});
