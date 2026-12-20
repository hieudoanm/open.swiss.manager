import type {
  Tournament,
  Participant,
  Match,
  Group,
  StandingSnapshot,
  RatingLibraryEntry,
  RatingList,
} from '@/types';
import {
  compareRatingEntries,
  compareRatingIdentityEntries,
  compareRatingSearchEntries,
  dedupeRatingEntriesByPlayer,
  legacyRatingListId,
  normalizedRatingText,
  prepareRatingEntry,
  ratingEntryMatches,
  ratingNameKey,
  ratingSnapshotFromEntries,
  ratingIndexGrams,
  ratingQueryGrams,
  ratingTrigramToken,
  stripRatingEntryIndex,
  versionedRatingEntry,
  type IndexedRatingLibraryEntry,
  type RatingEntrySearchFilters,
} from '@/lib/rating-index';

const DB_NAME = 'open-swiss-manager';
const DB_VERSION = 3;

const STORES = {
  tournaments: 'tournaments',
  participants: 'participants',
  matches: 'matches',
  groups: 'groups',
  snapshots: 'snapshots',
  ratingEntries: 'ratingEntries',
  ratingLists: 'ratingLists',
  ratingMeta: 'ratingMeta',
} as const;

type StoreName = (typeof STORES)[keyof typeof STORES];

export interface RatingEntrySearchRequest extends RatingEntrySearchFilters {
  query: string;
  limit?: number;
}

export interface RatingIdentityLookup {
  fideId?: number;
  chessResultsUid?: number;
  nationalId?: string;
  name?: string;
}

/** Ready versions are immutable and retained for rollback, but only the
 * highest-precedence version of each managed source is authoritative for
 * search/refresh. Sourceless compatibility/manual lists remain independently
 * authoritative because they have no managed source identity. */
const authoritativeRatingListIds = (lists: RatingList[]): Set<string> => {
  const bySource = new Map<string, RatingList>();
  for (const list of lists) {
    const key = list.sourceKey ?? list.provenance?.sourceKey;
    if (!key) continue;
    const current = bySource.get(key);
    if (
      !current ||
      list.priority < current.priority ||
      (list.priority === current.priority &&
        list.importedAt > current.importedAt)
    ) {
      bySource.set(key, list);
    }
  }
  const ids = new Set<string>();
  for (const list of lists) {
    const key = list.sourceKey ?? list.provenance?.sourceKey;
    if (!key || bySource.get(key)?.id === list.id) ids.add(list.id);
  }
  return ids;
};

/** SQL equivalent of authoritativeRatingListIds for managed source versions. */
const AUTHORITATIVE_LIST_SQL = `(
  l.source_key IS NULL OR l.source_key='' OR NOT EXISTS (
    SELECT 1 FROM rating_lists newer
    WHERE newer.status='ready'
      AND newer.source_key=l.source_key
      AND (
        newer.priority<l.priority OR
        (newer.priority=l.priority AND newer.imported_at>l.imported_at)
      )
  )
)`;

export interface RatingImportSession {
  listId: string;
  addEntries(entries: RatingLibraryEntry[]): Promise<void>;
  commit(): Promise<void>;
  abort(): Promise<void>;
}

interface Backend {
  all<T>(store: StoreName): Promise<T[]>;
  byId<T>(store: StoreName, id: string): Promise<T | undefined>;
  byIndex<T>(store: StoreName, index: string, value: string): Promise<T[]>;
  create<T extends { id: string }>(store: StoreName, data: T): Promise<T>;
  createBatch<T extends { id: string }>(
    store: StoreName,
    items: T[]
  ): Promise<T[]>;
  update<T extends { id: string }>(store: StoreName, data: T): Promise<T>;
  updateBatch<T extends { id: string }>(
    store: StoreName,
    items: T[]
  ): Promise<T[]>;
  remove(store: StoreName, id: string): Promise<void>;
  clear(store: StoreName): Promise<void>;

  ratingLists(includeImporting?: boolean): Promise<RatingList[]>;
  ratingEntryCount(): Promise<number>;
  searchRatingEntries(
    request: RatingEntrySearchRequest
  ): Promise<RatingLibraryEntry[]>;
  findRatingEntriesByIdentity(
    identity: RatingIdentityLookup
  ): Promise<RatingLibraryEntry[]>;
  beginRatingListImport(input: {
    name: string;
    source?: string;
    sourceKey?: string;
    provenance?: RatingList['provenance'];
    importedAt: number;
  }): Promise<RatingImportSession>;
  setRatingListOrder(listIds: string[]): Promise<void>;
  exportRatingEntries(): Promise<RatingLibraryEntry[]>;
  importRatingLibrarySnapshot(
    lists: RatingList[],
    entries: RatingLibraryEntry[]
  ): Promise<void>;
  upsertLegacyRatingEntries(
    entries: RatingLibraryEntry[]
  ): Promise<RatingLibraryEntry[]>;
  deleteLegacyRatingEntry(id: string): Promise<void>;
  clearRatingLibrary(): Promise<void>;
}

const tournamentIdOf = (data: unknown): string =>
  ((data as { tournamentId?: string }).tournamentId ?? '') as string;

const chunks = <T>(items: T[], size: number): T[][] => {
  const out: T[][] = [];
  for (let index = 0; index < items.length; index += size) {
    out.push(items.slice(index, index + size));
  }
  return out;
};

// --- SQLite backend (Tauri runtime via tauri-plugin-sql) --------------------

interface SqliteConnection {
  execute(sql: string, args?: unknown[]): Promise<unknown>;
  select<T>(sql: string, args?: unknown[]): Promise<T>;
}

class AsyncMutex {
  private tail: Promise<void> = Promise.resolve();

  async acquire(): Promise<() => void> {
    let release!: () => void;
    const next = new Promise<void>((resolve) => {
      release = resolve;
    });
    const previous = this.tail;
    this.tail = this.tail.then(() => next);
    await previous;
    return release;
  }
}

const sqlRatingImportMutex = new AsyncMutex();

const insertMany = async (
  conn: SqliteConnection,
  verb: 'INSERT OR REPLACE' | 'INSERT OR IGNORE',
  table: string,
  columns: string[],
  rows: unknown[][],
  batchSize: number
): Promise<void> => {
  for (const batch of chunks(rows, batchSize)) {
    const placeholders = batch
      .map(() => `(${columns.map(() => '?').join(',')})`)
      .join(',');
    await conn.execute(
      `${verb} INTO ${table} (${columns.join(',')}) VALUES ${placeholders}`,
      batch.flat()
    );
  }
};

const ratingEntryColumns = [
  'id',
  'list_id',
  'name',
  'normalized_name',
  'name_key',
  'search_text',
  'fide_id',
  'national_id',
  'national_id_key',
  'chess_results_uid',
  'federation',
  'federation_key',
  'rating',
  'national_rating',
  'effective_rating',
  'imported_at',
  'data',
] as const;

const ratingEntryRow = (
  input: RatingLibraryEntry
): {
  prepared: IndexedRatingLibraryEntry;
  values: unknown[];
  trigramRows: unknown[][];
} => {
  const withList = { ...input, listId: legacyRatingListId(input) };
  const prepared = prepareRatingEntry(withList);
  return {
    prepared,
    values: [
      prepared.id,
      prepared.listId,
      prepared.name,
      prepared.normalizedName,
      prepared.nameKey,
      prepared.searchText,
      prepared.fideId ?? null,
      prepared.nationalId ?? null,
      prepared.nationalIdKey ?? null,
      prepared.chessResultsUid ?? null,
      prepared.federation ?? null,
      prepared.federationKey ?? null,
      prepared.rating ?? null,
      prepared.nationalRating ?? null,
      prepared.effectiveRating ?? null,
      prepared.importedAt,
      JSON.stringify(stripRatingEntryIndex(prepared)),
    ],
    trigramRows: prepared.trigrams.map((trigram) => [prepared.id, trigram]),
  };
};

const insertSqlRatingLists = async (
  conn: SqliteConnection,
  lists: RatingList[]
): Promise<void> => {
  await insertMany(
    conn,
    'INSERT OR REPLACE',
    'rating_lists',
    [
      'id',
      'name',
      'source',
      'imported_at',
      'priority',
      'entry_count',
      'status',
      'heartbeat_at',
      'source_key',
      'provenance_json',
    ],
    lists.map((list) => [
      list.id,
      list.name,
      list.source ?? null,
      list.importedAt,
      list.priority,
      list.entryCount,
      list.status,
      (list as RatingList & { heartbeatAt?: number }).heartbeatAt ??
        list.importedAt,
      list.sourceKey ?? list.provenance?.sourceKey ?? null,
      list.provenance ? JSON.stringify(list.provenance) : null,
    ]),
    100
  );
};

const insertSqlRatingEntries = async (
  conn: SqliteConnection,
  entries: RatingLibraryEntry[],
  useFts: boolean
): Promise<void> => {
  const byId = new Map<string, ReturnType<typeof ratingEntryRow>>();
  for (const row of entries.map(ratingEntryRow)) {
    // Duplicate player rows in one source are resolved last-wins before they
    // reach SQLite. Besides matching IndexedDB object-store semantics, this
    // prevents duplicate FTS rows because FTS entry_id is data, not a key.
    byId.set(row.prepared.id, row);
  }
  const prepared = [...byId.values()];
  for (const batch of chunks(prepared, 250)) {
    const ids = batch.map(({ prepared: entry }) => entry.id);
    const idPlaceholders = ids.map(() => '?').join(',');
    await conn.execute(
      `DELETE FROM rating_entry_trigrams WHERE entry_id IN (${idPlaceholders})`,
      ids
    );
    if (useFts && ids.length) {
      await conn.execute(
        `DELETE FROM rating_entry_fts WHERE entry_id IN (${idPlaceholders})`,
        ids
      );
    }
    await insertMany(
      conn,
      'INSERT OR REPLACE',
      'rating_entries',
      [...ratingEntryColumns],
      batch.map(({ values }) => values),
      250
    );
    if (useFts) {
      await insertMany(
        conn,
        'INSERT OR REPLACE',
        'rating_entry_fts',
        ['entry_id', 'grams'],
        batch.map(({ prepared }) => [
          prepared.id,
          prepared.trigrams.map(ratingTrigramToken).join(' '),
        ]),
        250
      );
    } else {
      await insertMany(
        conn,
        'INSERT OR IGNORE',
        'rating_entry_trigrams',
        ['entry_id', 'trigram'],
        batch.flatMap(({ trigramRows }) => trigramRows),
        1000
      );
    }
  }
};

const sqlAllRatingLists = async (
  conn: SqliteConnection,
  includeImporting = false
): Promise<RatingList[]> => {
  const rows = await conn.select<
    Array<{
      id: string;
      name: string;
      source: string | null;
      imported_at: number;
      priority: number;
      entry_count: number;
      status: 'importing' | 'ready';
      source_key: string | null;
      provenance_json: string | null;
    }>
  >(
    `SELECT id,name,source,imported_at,priority,entry_count,status,source_key,provenance_json
     FROM rating_lists ${includeImporting ? '' : "WHERE status='ready'"}
     ORDER BY priority ASC, imported_at DESC, name ASC`
  );
  return rows.map((row) => ({
    id: row.id,
    name: row.name,
    source: row.source ?? undefined,
    importedAt: row.imported_at,
    priority: row.priority,
    entryCount: row.entry_count,
    status: row.status,
    sourceKey: row.source_key ?? undefined,
    provenance: row.provenance_json
      ? (JSON.parse(row.provenance_json) as RatingList['provenance'])
      : undefined,
  }));
};

const sqlExportRatingEntries = async (
  conn: SqliteConnection
): Promise<RatingLibraryEntry[]> => {
  const rows = await conn.select<Array<{ data: string }>>(
    `SELECT e.data FROM rating_entries e
     JOIN rating_lists l ON l.id=e.list_id
     WHERE l.status='ready'
     ORDER BY l.priority ASC, e.name ASC`
  );
  return rows.map((row) => JSON.parse(row.data) as RatingLibraryEntry);
};

const SQL_IMPORT_HEARTBEAT_TIMEOUT_MS = 30 * 60 * 1000;

const cleanupSqlIncompleteImports = async (
  conn: SqliteConnection,
  useFts: boolean
): Promise<void> => {
  // Another application window may legitimately be importing right now. Only
  // collect staged versions whose heartbeat is too old to plausibly be live.
  const cutoff = Date.now() - SQL_IMPORT_HEARTBEAT_TIMEOUT_MS;
  await conn.execute(
    `DELETE FROM rating_entry_trigrams
     WHERE entry_id IN (
       SELECT e.id FROM rating_entries e
       JOIN rating_lists l ON l.id=e.list_id
       WHERE l.status='importing' AND l.heartbeat_at < ?
     )`,
    [cutoff]
  );
  if (useFts) {
    await conn.execute(
      `DELETE FROM rating_entry_fts
       WHERE entry_id IN (
         SELECT e.id FROM rating_entries e
         JOIN rating_lists l ON l.id=e.list_id
         WHERE l.status='importing' AND l.heartbeat_at < ?
       )`,
      [cutoff]
    );
  }
  await conn.execute(
    `DELETE FROM rating_entries
     WHERE list_id IN (
       SELECT id FROM rating_lists
       WHERE status='importing' AND heartbeat_at < ?
     )`,
    [cutoff]
  );
  await conn.execute(
    "DELETE FROM rating_lists WHERE status='importing' AND heartbeat_at < ?",
    [cutoff]
  );
};

const replaceSqlRatingSnapshot = async (
  conn: SqliteConnection,
  lists: RatingList[],
  entries: RatingLibraryEntry[],
  useFts: boolean
): Promise<void> => {
  // This is an explicitly destructive snapshot restore, normally used after
  // clearAll/importAll. It intentionally avoids BEGIN/COMMIT because those
  // statements can land on different tauri-plugin-sql pool connections. The
  // immutable-version import path used for rating files is non-destructive
  // and does not rely on this compatibility restore path.
  await conn.execute(
    'DELETE FROM rating_entry_trigrams WHERE entry_id IN (SELECT id FROM rating_entries)'
  );
  if (useFts) {
    await conn.execute('DELETE FROM rating_entry_fts');
  }
  await conn.execute('DELETE FROM rating_entries');
  await conn.execute('DELETE FROM rating_lists');
  await insertSqlRatingLists(
    conn,
    lists.map((list, index) => ({
      ...list,
      priority: index,
      status: 'ready',
    }))
  );
  await insertSqlRatingEntries(conn, entries, useFts);
};

const SQL_MIGRATION_BATCH_SIZE = 500;

const normalizedLegacyRatingEntry = (
  input: RatingLibraryEntry
): RatingLibraryEntry => ({
  ...input,
  importedAt: Number.isFinite(input.importedAt) ? input.importedAt : 0,
  listName: input.listName || 'rating-list',
});

const scanSqlLegacyRatingRows = async (
  conn: SqliteConnection,
  onBatch: (entries: RatingLibraryEntry[]) => Promise<void>
): Promise<void> => {
  let afterId = '';
  for (;;) {
    const rows = await conn.select<Array<{ id: string; data: string }>>(
      `SELECT id,data FROM docs
       WHERE store=? AND id>?
       ORDER BY id ASC
       LIMIT ${SQL_MIGRATION_BATCH_SIZE}`,
      [STORES.ratingEntries, afterId]
    );
    if (!rows.length) return;
    await onBatch(
      rows.map((row) =>
        normalizedLegacyRatingEntry(JSON.parse(row.data) as RatingLibraryEntry)
      )
    );
    afterId = rows[rows.length - 1].id;
    if (rows.length < SQL_MIGRATION_BATCH_SIZE) return;
  }
};

const SQL_RATING_INDEX_VERSION = 7;

const sqlRatingIndexMode = (useFts: boolean): string =>
  `${useFts ? 'fts' : 'postings'}${SQL_RATING_INDEX_VERSION}`;

/** Rebuild the derived substring index when the storage engine capability or
 * token encoding changes. Entries are scanned in bounded keyset batches; the
 * original JSON rows remain the source of truth. */
const ensureSqlRatingIndexMode = async (
  conn: SqliteConnection,
  useFts: boolean
): Promise<void> => {
  const mode = sqlRatingIndexMode(useFts);
  const rows = await conn.select<Array<{ value: string }>>(
    "SELECT value FROM rating_schema_meta WHERE key='rating_index_mode'"
  );
  if (rows[0]?.value === mode) return;

  const release = await sqlRatingImportMutex.acquire();
  try {
    // Re-check inside the mutex so concurrent imports cannot interleave with
    // index deletion in this window.
    const lockedRows = await conn.select<Array<{ value: string }>>(
      "SELECT value FROM rating_schema_meta WHERE key='rating_index_mode'"
    );
    if (lockedRows[0]?.value === mode) return;
    await conn.execute('DELETE FROM rating_entry_trigrams');
    if (useFts) {
      await conn.execute('DELETE FROM rating_entry_fts');
    }
    let afterId = '';
    for (;;) {
      const batch = await conn.select<Array<{ id: string; data: string }>>(
        `SELECT id,data FROM rating_entries
         WHERE id>?
         ORDER BY id ASC
         LIMIT ${SQL_MIGRATION_BATCH_SIZE}`,
        [afterId]
      );
      if (!batch.length) break;
      await insertSqlRatingEntries(
        conn,
        batch.map((row) => JSON.parse(row.data) as RatingLibraryEntry),
        useFts
      );
      afterId = batch[batch.length - 1].id;
      if (batch.length < SQL_MIGRATION_BATCH_SIZE) break;
    }
    await conn.execute(
      'INSERT OR REPLACE INTO rating_schema_meta(key,value) VALUES(?,?)',
      ['rating_index_mode', mode]
    );
  } finally {
    release();
  }
};

const migrateSqlRatingLibrary = async (
  conn: SqliteConnection,
  useFts: boolean
): Promise<void> => {
  await cleanupSqlIncompleteImports(conn, useFts);
  const meta = await conn.select<Array<{ value: string }>>(
    "SELECT value FROM rating_schema_meta WHERE key='migration_v1'"
  );
  if (meta.length > 0) return;

  // First pass: gather only small per-version metadata. The second pass
  // migrates rows in bounded batches, so a very large legacy library is not
  // materialized wholesale merely because it predates the indexed schema.
  const groups = new Map<
    string,
    {
      id: string;
      name: string;
      source?: string;
      importedAt: number;
      count: number;
    }
  >();
  await scanSqlLegacyRatingRows(conn, async (entries) => {
    for (const entry of entries) {
      const listId = legacyRatingListId(entry);
      const group = groups.get(listId) ?? {
        id: listId,
        name: entry.listName,
        source: entry.source,
        importedAt: 0,
        count: 0,
      };
      group.importedAt = Math.max(group.importedAt, entry.importedAt);
      group.count += 1;
      groups.set(listId, group);
    }
  });

  // Remove only partial indexed migration output. Legacy source rows remain
  // intact in docs until the migration marker is written, making a crash or
  // failure here safely restartable rather than destructive.
  await conn.execute(
    'DELETE FROM rating_entry_trigrams WHERE entry_id IN (SELECT id FROM rating_entries)'
  );
  if (useFts) {
    await conn.execute('DELETE FROM rating_entry_fts');
  }
  await conn.execute('DELETE FROM rating_entries');
  await conn.execute('DELETE FROM rating_lists');

  const lists = [...groups.values()]
    .sort((a, b) => b.importedAt - a.importedAt || a.name.localeCompare(b.name))
    .map((group, index) => ({
      id: group.id,
      name: group.name,
      source: group.source,
      importedAt: group.importedAt,
      priority: index,
      entryCount: group.count,
      status: 'ready' as const,
    }));
  await insertSqlRatingLists(conn, lists);

  await scanSqlLegacyRatingRows(conn, async (entries) => {
    await insertSqlRatingEntries(
      conn,
      entries.map((entry) => versionedRatingEntry(entry)),
      useFts
    );
  });

  // Mark migration complete before removing the legacy source rows. If the
  // process stops between these statements, the worst outcome is harmless
  // duplicate retained legacy JSON; restarting cannot migrate an empty docs
  // table over the already-migrated indexed library.
  await conn.execute(
    "INSERT OR REPLACE INTO rating_schema_meta(key,value) VALUES('migration_v1','done')"
  );
  await conn.execute(
    'INSERT OR REPLACE INTO rating_schema_meta(key,value) VALUES(?,?)',
    ['rating_index_mode', sqlRatingIndexMode(useFts)]
  );
  await conn.execute('DELETE FROM docs WHERE store = ?', [
    STORES.ratingEntries,
  ]);
};

const sqlBackend = async (): Promise<Backend> => {
  const { default: Database } = await import('@tauri-apps/plugin-sql');
  const conn = (await Database.load(
    'sqlite:open-swiss-manager.db'
  )) as SqliteConnection;
  await conn.execute('PRAGMA foreign_keys = ON');
  await conn.execute(
    'CREATE TABLE IF NOT EXISTS docs (' +
      "store TEXT NOT NULL, id TEXT NOT NULL, tournament_id TEXT NOT NULL DEFAULT '', " +
      'data TEXT NOT NULL, PRIMARY KEY (store, id))'
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_docs_tournament ON docs (store, tournament_id)'
  );
  await conn.execute(
    `CREATE TABLE IF NOT EXISTS rating_schema_meta(
       key TEXT PRIMARY KEY,
       value TEXT NOT NULL
     )`
  );
  await conn.execute(
    `CREATE TABLE IF NOT EXISTS rating_lists(
       id TEXT PRIMARY KEY,
       name TEXT NOT NULL,
       source TEXT,
       imported_at INTEGER NOT NULL,
       priority INTEGER NOT NULL,
       entry_count INTEGER NOT NULL DEFAULT 0,
       status TEXT NOT NULL CHECK(status IN ('importing','ready')),
       heartbeat_at INTEGER NOT NULL DEFAULT 0
     )`
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_lists_priority ON rating_lists(status, priority)'
  );
  // Databases created by early indexed-library builds may lack the heartbeat
  // column. SQLite has no IF NOT EXISTS for columns, so duplicate-column
  // errors are expected and harmless.
  await conn
    .execute(
      'ALTER TABLE rating_lists ADD COLUMN heartbeat_at INTEGER NOT NULL DEFAULT 0'
    )
    .catch(() => undefined);
  await conn
    .execute('ALTER TABLE rating_lists ADD COLUMN source_key TEXT')
    .catch(() => undefined);
  await conn
    .execute('ALTER TABLE rating_lists ADD COLUMN provenance_json TEXT')
    .catch(() => undefined);
  await conn.execute(
    `CREATE TABLE IF NOT EXISTS rating_entries(
       id TEXT PRIMARY KEY,
       list_id TEXT NOT NULL,
       name TEXT NOT NULL,
       normalized_name TEXT NOT NULL,
       name_key TEXT NOT NULL,
       search_text TEXT NOT NULL,
       fide_id INTEGER,
       national_id TEXT,
       national_id_key TEXT,
       chess_results_uid INTEGER,
       federation TEXT,
       federation_key TEXT,
       rating INTEGER,
       national_rating INTEGER,
       effective_rating INTEGER,
       imported_at INTEGER NOT NULL,
       data TEXT NOT NULL,
       FOREIGN KEY(list_id) REFERENCES rating_lists(id)
     )`
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_entries_list ON rating_entries(list_id)'
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_entries_fide ON rating_entries(fide_id)'
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_entries_national ON rating_entries(national_id_key)'
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_entries_chess_results ON rating_entries(chess_results_uid)'
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_entries_federation_rating ON rating_entries(federation_key, effective_rating)'
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_entries_rating ON rating_entries(effective_rating)'
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_entries_name_key ON rating_entries(name_key)'
  );
  await conn.execute(
    `CREATE TABLE IF NOT EXISTS rating_entry_trigrams(
       entry_id TEXT NOT NULL,
       trigram TEXT NOT NULL,
       PRIMARY KEY(entry_id, trigram)
     )`
  );
  await conn.execute(
    'CREATE INDEX IF NOT EXISTS idx_rating_trigrams ON rating_entry_trigrams(trigram, entry_id)'
  );
  // FTS4 n-gram tokens reduce substring-index write volume from one row per
  // gram to one row per player. Keep the portable posting-list table as a
  // fallback for embedded SQLite builds compiled without FTS3/4.
  const useFts = await conn
    .execute(
      `CREATE VIRTUAL TABLE IF NOT EXISTS rating_entry_fts USING fts4(
         entry_id UNINDEXED,
         grams
       )`
    )
    .then(() => true)
    .catch(() => false);
  await migrateSqlRatingLibrary(conn, useFts);
  await ensureSqlRatingIndexMode(conn, useFts);

  const rows = async <T>(sql: string, args: unknown[] = []): Promise<T[]> => {
    const result = await conn.select<{ data: string }[]>(sql, args);
    return result.map((r) => JSON.parse(r.data) as T);
  };

  const searchRatingEntries = async (
    request: RatingEntrySearchRequest
  ): Promise<RatingLibraryEntry[]> => {
    const query = request.query.trim();
    const q = normalizedRatingText(query);
    const federation = normalizedRatingText(request.federation ?? '');
    const hasFilters =
      request.minRating != null || request.maxRating != null || !!federation;
    if (!q && !hasFilters) return [];

    const params: unknown[] = [];
    const param = (value: unknown): string => {
      params.push(value);
      return '?';
    };
    const searchConditions: string[] = [];
    const numeric = /^\d+$/.test(query) ? Number.parseInt(query, 10) : NaN;
    if (Number.isFinite(numeric)) {
      const fide = param(numeric);
      const chessResults = param(numeric);
      searchConditions.push(
        `(e.fide_id=${fide} OR e.chess_results_uid=${chessResults})`
      );
    }
    if (q) {
      searchConditions.push(`e.national_id_key=${param(q)}`);
      if (q.length >= 3) {
        const grams = ratingQueryGrams(q);
        if (useFts) {
          // FTS values must be pushed in textual placeholder order: the MATCH
          // query appears before the exact substring verification parameter.
          const ftsQuery = param(grams.map(ratingTrigramToken).join(' '));
          const exactText = param(q);
          searchConditions.push(
            `(e.id IN (
               SELECT entry_id FROM rating_entry_fts
               WHERE rating_entry_fts MATCH ${ftsQuery}
             ) AND instr(e.search_text, ${exactText}) > 0)`
          );
        } else {
          const gramParams = grams.map((gram) => param(gram)).join(',');
          const exactText = param(q);
          searchConditions.push(
            `(e.id IN (
               SELECT entry_id FROM rating_entry_trigrams
               WHERE trigram IN (${gramParams})
               GROUP BY entry_id
               HAVING COUNT(DISTINCT trigram)=${grams.length}
             ) AND instr(e.search_text, ${exactText}) > 0)`
          );
        }
      } else {
        searchConditions.push(`instr(e.search_text, ${param(q)}) > 0`);
      }
    }

    const where: string[] = [];
    if (searchConditions.length) {
      where.push(`(${searchConditions.join(' OR ')})`);
    }
    if (request.minRating != null) {
      where.push(
        `e.effective_rating IS NOT NULL AND e.effective_rating >= ${param(request.minRating)}`
      );
    }
    if (request.maxRating != null) {
      where.push(
        `e.effective_rating IS NOT NULL AND e.effective_rating <= ${param(request.maxRating)}`
      );
    }
    if (federation) {
      where.push(`e.federation_key=${param(federation)}`);
    }

    const rankWhens: string[] = [];
    if (Number.isFinite(numeric)) {
      rankWhens.push(
        `WHEN e.fide_id=${param(numeric)} OR e.chess_results_uid=${param(numeric)} THEN 0`
      );
    }
    if (q) {
      rankWhens.push(`WHEN e.national_id_key=${param(q)} THEN 1`);
      rankWhens.push(`WHEN e.name_key=${param(ratingNameKey(query))} THEN 2`);
    }
    const candidateLimit = Math.max(
      50,
      Math.min(1000, (request.limit ?? 25) * 5)
    );
    const result = await conn.select<Array<{ data: string }>>(
      `SELECT e.data
       FROM rating_entries e
       JOIN rating_lists l ON l.id=e.list_id
       WHERE l.status='ready' AND ${AUTHORITATIVE_LIST_SQL} ${where.length ? `AND ${where.join(' AND ')}` : ''}
       ORDER BY ${rankWhens.length ? `CASE ${rankWhens.join(' ')} ELSE 3 END,` : ''}
                l.priority ASC,
                COALESCE(e.effective_rating,-1) DESC,
                e.normalized_name ASC,
                e.id ASC
       LIMIT ${candidateLimit}`,
      params
    );
    return result
      .map((row) => JSON.parse(row.data) as RatingLibraryEntry)
      .filter((entry) => ratingEntryMatches(entry, query, request))
      .slice(0, request.limit ?? 25);
  };

  const replaceSnapshot = (
    lists: RatingList[],
    entries: RatingLibraryEntry[]
  ): Promise<void> => replaceSqlRatingSnapshot(conn, lists, entries, useFts);

  const upsertLegacy = async (
    entries: RatingLibraryEntry[]
  ): Promise<RatingLibraryEntry[]> => {
    // Compatibility upserts are non-destructive indexed row writes. Unlike the
    // historical implementation they do not materialize and rewrite the whole
    // library, which keeps them safe to use even when large lists are installed.
    const normalized = entries.map((entry) => versionedRatingEntry(entry));
    const existingLists = await sqlAllRatingLists(conn, true);
    const existingById = new Map(existingLists.map((list) => [list.id, list]));
    const groups = new Map<string, RatingLibraryEntry[]>();
    for (const entry of normalized) {
      const group = groups.get(entry.listId!) ?? [];
      group.push(entry);
      groups.set(entry.listId!, group);
    }
    let nextPriority =
      existingLists.reduce((max, list) => Math.max(max, list.priority), -1) + 1;
    const missingLists = [...groups.entries()]
      .filter(([listId]) => !existingById.has(listId))
      .map(([listId, rows]) => ({
        id: listId,
        name: rows[0]?.listName ?? 'rating-list',
        source: rows[0]?.source,
        importedAt: Math.max(...rows.map((row) => row.importedAt)),
        priority: nextPriority++,
        entryCount: 0,
        status: 'importing' as const,
        heartbeatAt: Date.now(),
      }));
    await insertSqlRatingLists(conn, missingLists);
    await insertSqlRatingEntries(conn, normalized, useFts);
    for (const listId of groups.keys()) {
      // Count update and activation happen in one atomic SQL statement. If a
      // failure occurs before this point, newly staged compatibility rows stay
      // invisible behind their importing list instead of exposing a partial
      // ready version.
      await conn.execute(
        `UPDATE rating_lists SET entry_count=(
           SELECT COUNT(*) FROM rating_entries WHERE rating_entries.list_id=?
         ), status='ready' WHERE id=?`,
        [listId, listId]
      );
    }
    return entries;
  };

  return {
    all: <T>(store: StoreName) =>
      rows<T>('SELECT data FROM docs WHERE store = ?', [store]),
    byId: async <T>(store: StoreName, id: string) =>
      (
        await rows<T>('SELECT data FROM docs WHERE store = ? AND id = ?', [
          store,
          id,
        ])
      )[0],
    byIndex: <T>(store: StoreName, _index: string, value: string) =>
      rows<T>('SELECT data FROM docs WHERE store = ? AND tournament_id = ?', [
        store,
        value,
      ]),
    create: async <T extends { id: string }>(store: StoreName, data: T) => {
      await conn.execute(
        'INSERT INTO docs (store, id, tournament_id, data) VALUES (?, ?, ?, ?)',
        [store, data.id, tournamentIdOf(data), JSON.stringify(data)]
      );
      return data;
    },
    createBatch: async <T extends { id: string }>(
      store: StoreName,
      items: T[]
    ) => {
      await insertMany(
        conn,
        'INSERT OR REPLACE',
        'docs',
        ['store', 'id', 'tournament_id', 'data'],
        items.map((item) => [
          store,
          item.id,
          tournamentIdOf(item),
          JSON.stringify(item),
        ]),
        100
      );
      return items;
    },
    update: async <T extends { id: string }>(store: StoreName, data: T) => {
      await conn.execute(
        'INSERT OR REPLACE INTO docs (store, id, tournament_id, data) VALUES (?, ?, ?, ?)',
        [store, data.id, tournamentIdOf(data), JSON.stringify(data)]
      );
      return data;
    },
    updateBatch: async <T extends { id: string }>(
      store: StoreName,
      items: T[]
    ) => {
      await insertMany(
        conn,
        'INSERT OR REPLACE',
        'docs',
        ['store', 'id', 'tournament_id', 'data'],
        items.map((item) => [
          store,
          item.id,
          tournamentIdOf(item),
          JSON.stringify(item),
        ]),
        100
      );
      return items;
    },
    remove: async (store: StoreName, id: string) => {
      await conn.execute('DELETE FROM docs WHERE store = ? AND id = ?', [
        store,
        id,
      ]);
    },
    clear: async (store: StoreName) => {
      await conn.execute('DELETE FROM docs WHERE store = ?', [store]);
    },

    ratingLists: (includeImporting = false) =>
      sqlAllRatingLists(conn, includeImporting),
    ratingEntryCount: async () => {
      const result = await conn.select<Array<{ count: number }>>(
        `SELECT COUNT(*) AS count FROM rating_entries e
         JOIN rating_lists l ON l.id=e.list_id
         WHERE l.status='ready' AND ${AUTHORITATIVE_LIST_SQL}`
      );
      return result[0]?.count ?? 0;
    },
    searchRatingEntries,
    findRatingEntriesByIdentity: async (identity) => {
      const params: unknown[] = [];
      const param = (value: unknown): string => {
        params.push(value);
        return '?';
      };
      const conditions: string[] = [];
      if (identity.fideId != null) {
        conditions.push(`e.fide_id=${param(identity.fideId)}`);
      }
      if (identity.chessResultsUid != null) {
        conditions.push(
          `e.chess_results_uid=${param(identity.chessResultsUid)}`
        );
      }
      if (identity.nationalId) {
        conditions.push(
          `e.national_id_key=${param(normalizedRatingText(identity.nationalId))}`
        );
      }
      if (identity.name) {
        conditions.push(`e.name_key=${param(ratingNameKey(identity.name))}`);
      }
      if (!conditions.length) return [];
      const result = await conn.select<Array<{ data: string }>>(
        `SELECT e.data FROM rating_entries e
         JOIN rating_lists l ON l.id=e.list_id
         WHERE l.status='ready' AND ${AUTHORITATIVE_LIST_SQL} AND (${conditions.join(' OR ')})
         ORDER BY l.priority ASC,
                  COALESCE(e.effective_rating,-1) DESC,
                  e.normalized_name ASC`,
        params
      );
      const entries = result.map(
        (row) => JSON.parse(row.data) as RatingLibraryEntry
      );
      const priorities = new Map(
        (await sqlAllRatingLists(conn)).map((list) => [list.id, list.priority])
      );
      return dedupeRatingEntriesByPlayer(
        entries.sort((a, b) =>
          compareRatingIdentityEntries(
            a,
            b,
            identity,
            (entry) =>
              (entry.listId ? priorities.get(entry.listId) : undefined) ??
              Number.MAX_SAFE_INTEGER
          )
        )
      );
    },
    beginRatingListImport: async ({
      name,
      source,
      sourceKey,
      provenance,
      importedAt,
    }) => {
      const release = await sqlRatingImportMutex.acquire();
      const listId = `list-${importedAt.toString(36)}-${Math.random()
        .toString(36)
        .slice(2, 10)}`;
      let finished = false;
      let released = false;
      const releaseOnce = (): void => {
        if (!released) {
          released = true;
          release();
        }
      };
      const discard = async (): Promise<void> => {
        if (finished) return;
        finished = true;
        try {
          // Staged rows are invisible because their list is still marked
          // importing. Deletion therefore need not be one transaction; any
          // crash/failure leaves invisible rows that startup cleanup removes.
          await conn.execute(
            `DELETE FROM rating_entry_trigrams
             WHERE entry_id IN (SELECT id FROM rating_entries WHERE list_id=?)`,
            [listId]
          );
          if (useFts) {
            await conn.execute(
              `DELETE FROM rating_entry_fts
               WHERE entry_id IN (SELECT id FROM rating_entries WHERE list_id=?)`,
              [listId]
            );
          }
          await conn.execute('DELETE FROM rating_entries WHERE list_id=?', [
            listId,
          ]);
          await conn.execute('DELETE FROM rating_lists WHERE id=?', [listId]);
        } finally {
          releaseOnce();
        }
      };
      try {
        await insertSqlRatingLists(conn, [
          {
            id: listId,
            name,
            source,
            importedAt,
            priority: Number.MAX_SAFE_INTEGER,
            entryCount: 0,
            status: 'importing',
            heartbeatAt: Date.now(),
            sourceKey,
            provenance,
          } as RatingList & { heartbeatAt: number },
        ]);
      } catch (error) {
        releaseOnce();
        throw error;
      }
      return {
        listId,
        addEntries: async (entries) => {
          if (finished) throw new Error('rating-list import is already closed');
          await insertSqlRatingEntries(
            conn,
            entries.map((entry) => ({
              ...entry,
              listId,
              listName: name,
              importedAt,
            })),
            useFts
          );
          await conn.execute(
            'UPDATE rating_lists SET heartbeat_at=? WHERE id=?',
            [Date.now(), listId]
          );
        },
        commit: async () => {
          if (finished) throw new Error('rating-list import is already closed');
          try {
            const countRows = await conn.select<Array<{ count: number }>>(
              'SELECT COUNT(*) AS count FROM rating_entries WHERE list_id=?',
              [listId]
            );
            const count = countRows[0]?.count ?? 0;
            // One UPDATE is atomic on whichever pooled SQLite connection runs
            // it. Unlike separate BEGIN/COMMIT calls, this is safe with
            // tauri-plugin-sql's connection-pool architecture.
            await conn.execute(
              `UPDATE rating_lists
               SET priority=CASE WHEN id=? THEN 0 ELSE priority+1 END,
                   status=CASE WHEN id=? THEN 'ready' ELSE status END,
                   entry_count=CASE WHEN id=? THEN ? ELSE entry_count END
               WHERE id=? OR status='ready'`,
              [listId, listId, listId, count, listId]
            );
            finished = true;
          } finally {
            releaseOnce();
          }
        },
        abort: discard,
      };
    },
    setRatingListOrder: async (listIds) => {
      const lists = await sqlAllRatingLists(conn);
      const order = new Map(listIds.map((id, index) => [id, index]));
      const ordered = [...lists].sort((a, b) => {
        const aOrder = order.get(a.id) ?? Number.MAX_SAFE_INTEGER;
        const bOrder = order.get(b.id) ?? Number.MAX_SAFE_INTEGER;
        return aOrder - bOrder || a.priority - b.priority;
      });
      if (!ordered.length) return;
      const cases = ordered.map(() => 'WHEN ? THEN ?').join(' ');
      await conn.execute(
        `UPDATE rating_lists SET priority=CASE id ${cases} ELSE priority END`,
        ordered.flatMap((list, index) => [list.id, index])
      );
    },
    exportRatingEntries: () => sqlExportRatingEntries(conn),
    importRatingLibrarySnapshot: replaceSnapshot,
    upsertLegacyRatingEntries: upsertLegacy,
    deleteLegacyRatingEntry: async (id) => {
      await conn.execute('DELETE FROM rating_entries WHERE id=?', [id]);
      await conn.execute('DELETE FROM rating_entry_trigrams WHERE entry_id=?', [
        id,
      ]);
      if (useFts) {
        await conn.execute('DELETE FROM rating_entry_fts WHERE entry_id=?', [
          id,
        ]);
      }
      await conn.execute(
        `UPDATE rating_lists SET entry_count=(
           SELECT COUNT(*) FROM rating_entries WHERE rating_entries.list_id=rating_lists.id
         )`
      );
    },
    clearRatingLibrary: async () => {
      await conn.execute('DELETE FROM rating_entry_trigrams');
      if (useFts) {
        await conn.execute('DELETE FROM rating_entry_fts');
      }
      await conn.execute('DELETE FROM rating_entries');
      await conn.execute('DELETE FROM rating_lists');
      await conn.execute('DELETE FROM docs WHERE store=?', [
        STORES.ratingEntries,
      ]);
    },
  };
};

// --- IndexedDB backend (browser dev fallback) -------------------------------

let dbInstance: IDBDatabase | null = null;
let dbPromise: Promise<IDBDatabase> | null = null;
let idbMigrationPromise: Promise<void> | null = null;

const ensureObjectIndex = (
  store: IDBObjectStore,
  name: string,
  keyPath: string | string[],
  options?: IDBIndexParameters
): void => {
  const indexNames = store.indexNames as DOMStringList | undefined;
  if (!indexNames?.contains(name)) {
    store.createIndex(name, keyPath, options);
  }
};

const openDB = (): Promise<IDBDatabase> => {
  if (dbInstance) return Promise.resolve(dbInstance);
  if (dbPromise) return dbPromise;

  dbPromise = new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, DB_VERSION);

    request.onupgradeneeded = (event) => {
      const db = (event.target as IDBOpenDBRequest).result;

      if (!db.objectStoreNames.contains(STORES.tournaments)) {
        const store = db.createObjectStore(STORES.tournaments, {
          keyPath: 'id',
        });
        store.createIndex('status', 'status', { unique: false });
      }

      if (!db.objectStoreNames.contains(STORES.participants)) {
        const store = db.createObjectStore(STORES.participants, {
          keyPath: 'id',
        });
        store.createIndex('tournamentId', 'tournamentId', { unique: false });
      }

      if (!db.objectStoreNames.contains(STORES.matches)) {
        const store = db.createObjectStore(STORES.matches, { keyPath: 'id' });
        store.createIndex('tournamentId', 'tournamentId', { unique: false });
      }

      if (!db.objectStoreNames.contains(STORES.groups)) {
        const store = db.createObjectStore(STORES.groups, { keyPath: 'id' });
        store.createIndex('tournamentId', 'tournamentId', { unique: false });
      }

      if (!db.objectStoreNames.contains(STORES.snapshots)) {
        const store = db.createObjectStore(STORES.snapshots, { keyPath: 'id' });
        store.createIndex('tournamentId', 'tournamentId', { unique: false });
      }

      if (!db.objectStoreNames.contains(STORES.ratingLists)) {
        const lists = db.createObjectStore(STORES.ratingLists, {
          keyPath: 'id',
        });
        lists.createIndex('status', 'status', { unique: false });
        lists.createIndex('priority', 'priority', { unique: false });
      }

      if (!db.objectStoreNames.contains(STORES.ratingMeta)) {
        db.createObjectStore(STORES.ratingMeta, { keyPath: 'key' });
      }

      let entries: IDBObjectStore;
      if (!db.objectStoreNames.contains(STORES.ratingEntries)) {
        entries = db.createObjectStore(STORES.ratingEntries, { keyPath: 'id' });
      } else {
        entries = (event.target as IDBOpenDBRequest).transaction!.objectStore(
          STORES.ratingEntries
        );
      }
      ensureObjectIndex(entries, 'listId', 'listId');
      ensureObjectIndex(entries, 'fideId', 'fideId');
      ensureObjectIndex(entries, 'nationalIdKey', 'nationalIdKey');
      ensureObjectIndex(entries, 'chessResultsUid', 'chessResultsUid');
      ensureObjectIndex(entries, 'federationKey', 'federationKey');
      ensureObjectIndex(entries, 'effectiveRating', 'effectiveRating');
      ensureObjectIndex(entries, 'normalizedName', 'normalizedName');
      ensureObjectIndex(entries, 'nameKey', 'nameKey');
      ensureObjectIndex(entries, 'trigrams', 'trigrams', {
        multiEntry: true,
      });
    };

    request.onsuccess = (event) => {
      const db = (event.target as IDBOpenDBRequest).result;
      dbInstance = db;
      resolve(db);
    };

    request.onerror = (event) => {
      dbPromise = null;
      reject((event.target as IDBOpenDBRequest).error);
    };
  });

  return dbPromise;
};

const idbRequest = <T>(request: IDBRequest<T>): Promise<T> =>
  new Promise<T>((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });

const idbTransactionDone = (tx: IDBTransaction): Promise<void> =>
  new Promise<void>((resolve, reject) => {
    // The lightweight test fake can complete synchronously before callers
    // attach callbacks; native IndexedDB cannot. Checking these optional
    // flags is harmless in production and avoids a test-environment hang.
    const state = tx as IDBTransaction & {
      completed?: boolean;
      failed?: boolean;
    };
    if (state.completed) {
      resolve();
      return;
    }
    if (state.failed) {
      reject(tx.error);
      return;
    }
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error ?? new Error('transaction aborted'));
  });

const idbStore = async (
  name: StoreName,
  mode: IDBTransactionMode = 'readonly'
): Promise<{
  tx: IDBTransaction;
  store: IDBObjectStore;
}> => {
  const db = await openDB();
  const tx = db.transaction(name, mode);
  return { tx, store: tx.objectStore(name) };
};

const idbGetAll = async <T>(
  storeName: StoreName,
  indexName?: string,
  key?: IDBValidKey | IDBKeyRange
): Promise<T[]> => {
  const { store } = await idbStore(storeName);
  const source: IDBObjectStore | IDBIndex = indexName
    ? store.index(indexName)
    : store;
  return idbRequest<T[]>(
    key === undefined ? source.getAll() : source.getAll(key)
  );
};

const idbCount = async (
  storeName: StoreName,
  indexName?: string,
  key?: IDBValidKey | IDBKeyRange
): Promise<number> => {
  const { store } = await idbStore(storeName);
  const source: IDBObjectStore | IDBIndex = indexName
    ? store.index(indexName)
    : store;
  return idbRequest<number>(
    key === undefined ? source.count() : source.count(key)
  );
};

const idbPutMany = async <T extends { id: string }>(
  storeName: StoreName,
  items: T[]
): Promise<void> => {
  if (!items.length) return;
  const db = await openDB();
  const tx = db.transaction(storeName, 'readwrite');
  const store = tx.objectStore(storeName);
  for (const item of items) store.put(item);
  await idbTransactionDone(tx);
};

const idbDeleteKeys = async (
  storeName: StoreName,
  keys: IDBValidKey[]
): Promise<void> => {
  for (const batch of chunks(keys, 1000)) {
    const db = await openDB();
    const tx = db.transaction(storeName, 'readwrite');
    const store = tx.objectStore(storeName);
    for (const key of batch) store.delete(key);
    await idbTransactionDone(tx);
  }
};

const idbGetMeta = async (key: string): Promise<string | undefined> => {
  const row = await idbGetAll<{ key: string; value: string }>(
    STORES.ratingMeta
  ).then((rows) => rows.find((candidate) => candidate.key === key));
  return row?.value;
};

const idbSetMeta = async (key: string, value: string): Promise<void> => {
  const { store, tx } = await idbStore(STORES.ratingMeta, 'readwrite');
  store.put({ key, value });
  await idbTransactionDone(tx);
};

type StoredRatingList = RatingList & { heartbeatAt?: number };

const IDB_IMPORT_HEARTBEAT_TIMEOUT_MS = 30 * 60 * 1000;

const sortRatingLists = (lists: RatingList[]): RatingList[] =>
  [...lists].sort(
    (a, b) =>
      a.priority - b.priority ||
      b.importedAt - a.importedAt ||
      a.name.localeCompare(b.name)
  );

const idbRatingLists = async (
  includeImporting = false
): Promise<RatingList[]> => {
  const lists = await idbGetAll<RatingList>(STORES.ratingLists);
  return sortRatingLists(
    includeImporting ? lists : lists.filter((list) => list.status === 'ready')
  );
};

const idbDeleteRatingList = async (listId: string): Promise<void> => {
  const entries = await idbGetAll<IndexedRatingLibraryEntry>(
    STORES.ratingEntries,
    'listId',
    listId
  );
  await idbDeleteKeys(
    STORES.ratingEntries,
    entries.map((entry) => entry.id)
  );
  const { store, tx } = await idbStore(STORES.ratingLists, 'readwrite');
  store.delete(listId);
  await idbTransactionDone(tx);
};

interface LegacyRatingListGroup {
  id: string;
  name: string;
  source?: string;
  importedAt: number;
  count: number;
}

const legacyGroupFor = (
  groups: Map<string, LegacyRatingListGroup>,
  input: RatingLibraryEntry
): void => {
  const entry = normalizedLegacyRatingEntry(input);
  const listId = legacyRatingListId(entry);
  const group = groups.get(listId) ?? {
    id: listId,
    name: entry.listName,
    source: entry.source,
    importedAt: 0,
    count: 0,
  };
  group.importedAt = Math.max(group.importedAt, entry.importedAt);
  group.count += 1;
  groups.set(listId, group);
};

const legacyListsFromGroups = (
  groups: Map<string, LegacyRatingListGroup>
): RatingList[] =>
  [...groups.values()]
    .sort((a, b) => b.importedAt - a.importedAt || a.name.localeCompare(b.name))
    .map((group, index) => ({
      id: group.id,
      name: group.name,
      source: group.source,
      importedAt: group.importedAt,
      priority: index,
      entryCount: group.count,
      status: 'ready',
    }));

/** Scan legacy rows one at a time with a real IndexedDB cursor. The first pass
 * only accumulates tiny list metadata; the second pass updates rows in place in
 * one crash-atomic readwrite transaction. */
const migrateIdbLegacyRowsWithCursor = async (): Promise<RatingList[]> => {
  const db = await openDB();
  const groups = new Map<string, LegacyRatingListGroup>();

  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORES.ratingEntries, 'readonly');
    const store = tx.objectStore(STORES.ratingEntries);
    const request = store.openCursor();
    request.onsuccess = () => {
      const cursor = request.result;
      if (!cursor) return;
      legacyGroupFor(
        groups,
        normalizedLegacyRatingEntry(cursor.value as RatingLibraryEntry)
      );
      cursor.continue();
    };
    request.onerror = () => reject(request.error);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });

  const lists = legacyListsFromGroups(groups);
  await idbPutMany(
    STORES.ratingLists,
    lists.map((list) => ({ ...list, status: 'importing' as const }))
  );

  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORES.ratingEntries, 'readwrite');
    const store = tx.objectStore(STORES.ratingEntries);
    const request = store.openCursor();
    request.onsuccess = () => {
      const cursor = request.result;
      if (!cursor) return;
      const entry = normalizedLegacyRatingEntry(
        cursor.value as RatingLibraryEntry
      );
      const versioned = prepareRatingEntry(versionedRatingEntry(entry));
      if (versioned.id === cursor.key) {
        cursor.update(versioned as never);
      } else {
        // Migration can change the object primary key because pre-indexing row
        // ids were not guaranteed to be unique across immutable versions.
        // IndexedDB cursor.update cannot change that key, so rewrite the row
        // as delete+put inside the same crash-atomic transaction. The rewrite
        // is idempotent if the cursor later encounters the new key.
        cursor.delete();
        store.put(versioned);
      }
      cursor.continue();
    };
    request.onerror = () => reject(request.error);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () =>
      reject(tx.error ?? new Error('migration transaction aborted'));
  });
  return lists;
};

const migrateIdbRatingLibrary = async (): Promise<void> => {
  // Incomplete versions were never visible to search; remove their staged rows
  // before doing any migration work.
  for (const list of await idbRatingLists(true)) {
    // Legacy migration rows are rewritten in place and remain resumable after
    // a crash, so they must not be discarded as ordinary failed import staging.
    const heartbeat = (list as StoredRatingList).heartbeatAt ?? 0;
    const expired = Date.now() - heartbeat > IDB_IMPORT_HEARTBEAT_TIMEOUT_MS;
    if (
      list.status === 'importing' &&
      expired &&
      !list.id.startsWith('legacy:')
    ) {
      await idbDeleteRatingList(list.id);
    }
  }
  if ((await idbGetMeta('migration_v1')) === 'done') return;

  const lists = await migrateIdbLegacyRowsWithCursor();

  const db = await openDB();
  const tx = db.transaction(
    [STORES.ratingLists, STORES.ratingMeta],
    'readwrite'
  );
  const listsStore = tx.objectStore(STORES.ratingLists);
  for (const list of lists) {
    listsStore.put({ ...list, status: 'ready' });
  }
  tx.objectStore(STORES.ratingMeta).put({ key: 'migration_v1', value: 'done' });
  await idbTransactionDone(tx);
};

const ensureIdbRatingMigration = (): Promise<void> => {
  idbMigrationPromise ??= migrateIdbRatingLibrary().catch((error) => {
    idbMigrationPromise = null;
    throw error;
  });
  return idbMigrationPromise;
};

const idbRange = (min?: number, max?: number): IDBKeyRange | undefined => {
  if (typeof IDBKeyRange === 'undefined') return undefined;
  if (min != null && max != null) return IDBKeyRange.bound(min, max);
  if (min != null) return IDBKeyRange.lowerBound(min);
  if (max != null) return IDBKeyRange.upperBound(max);
  return undefined;
};

const idbBackend = async (): Promise<Backend> => {
  await ensureIdbRatingMigration();

  const request_ = <T>(
    storeName: StoreName,
    mode: IDBTransactionMode,
    fn: (store: IDBObjectStore) => IDBRequest<T>
  ): Promise<T> =>
    openDB().then(
      (db) =>
        new Promise<T>((resolve, reject) => {
          const tx = db.transaction(storeName, mode);
          const request = fn(tx.objectStore(storeName));
          request.onsuccess = () => resolve(request.result);
          request.onerror = () => reject(request.error);
        })
    );

  const replaceSnapshot = async (
    lists: RatingList[],
    entries: RatingLibraryEntry[]
  ): Promise<void> => {
    const db = await openDB();
    const clearTx = db.transaction(
      [STORES.ratingEntries, STORES.ratingLists],
      'readwrite'
    );
    clearTx.objectStore(STORES.ratingEntries).clear();
    clearTx.objectStore(STORES.ratingLists).clear();
    await idbTransactionDone(clearTx);
    const orderedLists = lists.map((list, index) => ({
      ...list,
      priority: index,
      status: 'ready' as const,
    }));
    await idbPutMany(
      STORES.ratingLists,
      orderedLists.map((list) => ({ ...list, status: 'importing' as const }))
    );
    try {
      for (const batch of chunks(entries, 500)) {
        await idbPutMany(
          STORES.ratingEntries,
          batch.map((entry) => prepareRatingEntry(entry))
        );
      }
      const activateTx = db.transaction(STORES.ratingLists, 'readwrite');
      const activateStore = activateTx.objectStore(STORES.ratingLists);
      for (const list of orderedLists) activateStore.put(list);
      await idbTransactionDone(activateTx);
      await idbSetMeta('migration_v1', 'done');
    } catch (error) {
      // A crashed/failed restore must not expose a partial list. Remove the
      // importing versions and their staged rows before surfacing the error.
      for (const list of orderedLists) {
        await idbDeleteRatingList(list.id).catch(() => undefined);
      }
      throw error;
    }
  };

  const exportEntries = async (): Promise<RatingLibraryEntry[]> => {
    const [entries, lists] = await Promise.all([
      idbGetAll<IndexedRatingLibraryEntry>(STORES.ratingEntries),
      idbRatingLists(),
    ]);
    const ready = new Set(lists.map((list) => list.id));
    return entries
      .filter((entry) => entry.listId && ready.has(entry.listId))
      .map(stripRatingEntryIndex);
  };

  const upsertLegacy = async (
    entries: RatingLibraryEntry[]
  ): Promise<RatingLibraryEntry[]> => {
    const normalized = entries.map((entry) => versionedRatingEntry(entry));
    const existingLists = await idbRatingLists(true);
    const existingById = new Map(existingLists.map((list) => [list.id, list]));
    const groups = new Map<string, RatingLibraryEntry[]>();
    for (const entry of normalized) {
      const group = groups.get(entry.listId!) ?? [];
      group.push(entry);
      groups.set(entry.listId!, group);
    }
    let nextPriority =
      existingLists.reduce((max, list) => Math.max(max, list.priority), -1) + 1;
    const missingLists = [...groups.entries()]
      .filter(([listId]) => !existingById.has(listId))
      .map(([listId, rows]) => ({
        id: listId,
        name: rows[0]?.listName ?? 'rating-list',
        source: rows[0]?.source,
        importedAt: Math.max(...rows.map((row) => row.importedAt)),
        priority: nextPriority++,
        entryCount: 0,
        status: 'importing' as const,
        heartbeatAt: Date.now(),
      }));
    await idbPutMany(STORES.ratingLists, missingLists);
    for (const batch of chunks(normalized, 500)) {
      await idbPutMany(
        STORES.ratingEntries,
        batch.map((entry) => prepareRatingEntry(entry))
      );
    }
    for (const listId of groups.keys()) {
      const list = [...groups.keys()].includes(listId)
        ? (await idbRatingLists(true)).find(
            (candidate) => candidate.id === listId
          )
        : undefined;
      if (list) {
        const entryCount = await idbCount(
          STORES.ratingEntries,
          'listId',
          listId
        );
        const { store, tx } = await idbStore(STORES.ratingLists, 'readwrite');
        store.put({ ...list, entryCount, status: 'ready' as const });
        await idbTransactionDone(tx);
      }
    }
    return entries;
  };

  return {
    all: <T>(store: StoreName) =>
      request_<T[]>(store, 'readonly', (s) => s.getAll()) as Promise<T[]>,
    byId: <T>(store: StoreName, id: string) =>
      request_<T | undefined>(store, 'readonly', (s) => s.get(id)),
    byIndex: <T>(store: StoreName, index: string, value: string) =>
      request_<T[]>(store, 'readonly', (s) =>
        s.index(index).getAll(value)
      ) as Promise<T[]>,
    create: async <T extends { id: string }>(store: StoreName, data: T) => {
      await request_<IDBValidKey>(store, 'readwrite', (s) => s.add(data));
      return data;
    },
    createBatch: async <T extends { id: string }>(
      store: StoreName,
      items: T[]
    ) => {
      await openDB().then(
        (db) =>
          new Promise<void>((resolve, reject) => {
            const tx = db.transaction(store, 'readwrite');
            const objectStore = tx.objectStore(store);
            for (const item of items) {
              objectStore.add(item);
            }
            tx.oncomplete = () => resolve();
            tx.onerror = () => reject(tx.error);
          })
      );
      return items;
    },
    update: async <T extends { id: string }>(store: StoreName, data: T) => {
      await request_<IDBValidKey>(store, 'readwrite', (s) => s.put(data));
      return data;
    },
    updateBatch: async <T extends { id: string }>(
      store: StoreName,
      items: T[]
    ) => {
      await idbPutMany(store, items);
      return items;
    },
    remove: async (store: StoreName, id: string) => {
      await request_<undefined>(store, 'readwrite', (s) => s.delete(id));
    },
    clear: async (store: StoreName) => {
      await request_<undefined>(store, 'readwrite', (s) => s.clear());
    },

    ratingLists: (includeImporting = false) => idbRatingLists(includeImporting),
    ratingEntryCount: async () =>
      (await idbRatingLists()).reduce(
        (total, list) => total + list.entryCount,
        0
      ),
    searchRatingEntries: async (request) => {
      const query = request.query.trim();
      const q = normalizedRatingText(query);
      const federation = normalizedRatingText(request.federation ?? '');
      const hasFilters =
        request.minRating != null || request.maxRating != null || !!federation;
      if (!q && !hasFilters) return [];

      const lists = await idbRatingLists();
      const priority = new Map(lists.map((list) => [list.id, list.priority]));
      const ready = authoritativeRatingListIds(lists);
      const candidates = new Map<string, IndexedRatingLibraryEntry>();
      const add = (entries: IndexedRatingLibraryEntry[]): void => {
        for (const entry of entries) candidates.set(entry.id, entry);
      };

      const numeric = /^\d+$/.test(query) ? Number.parseInt(query, 10) : NaN;
      if (Number.isFinite(numeric)) {
        add(
          await idbGetAll<IndexedRatingLibraryEntry>(
            STORES.ratingEntries,
            'fideId',
            numeric
          )
        );
        add(
          await idbGetAll<IndexedRatingLibraryEntry>(
            STORES.ratingEntries,
            'chessResultsUid',
            numeric
          )
        );
      }
      if (q) {
        add(
          await idbGetAll<IndexedRatingLibraryEntry>(
            STORES.ratingEntries,
            'nationalIdKey',
            q
          )
        );
        if (q.length >= 3) {
          const grams = ratingQueryGrams(q);
          // Every match must contain every query trigram, so any one gram is
          // a necessary condition. Count the small set of grams first and use
          // the rarest posting list; common leading trigrams such as "pla"
          // otherwise force a large JavaScript-side scan in browser fallback
          // storage. The final predicate verifies the complete substring.
          if (grams.length) {
            const counts = await Promise.all(
              grams.map(async (gram) => ({
                gram,
                count: await idbCount(STORES.ratingEntries, 'trigrams', gram),
              }))
            );
            const rarest = counts.reduce((best, candidate) =>
              candidate.count < best.count ? candidate : best
            );
            if (rarest.count) {
              add(
                await idbGetAll<IndexedRatingLibraryEntry>(
                  STORES.ratingEntries,
                  'trigrams',
                  rarest.gram
                )
              );
            }
          }
        } else {
          // One/two-character substring queries are too short for trigram
          // posting lists; scan those rare broad searches explicitly.
          add(await idbGetAll<IndexedRatingLibraryEntry>(STORES.ratingEntries));
        }
      } else if (federation) {
        add(
          await idbGetAll<IndexedRatingLibraryEntry>(
            STORES.ratingEntries,
            'federationKey',
            federation
          )
        );
      } else {
        const range = idbRange(request.minRating, request.maxRating);
        add(
          range
            ? await idbGetAll<IndexedRatingLibraryEntry>(
                STORES.ratingEntries,
                'effectiveRating',
                range
              )
            : await idbGetAll<IndexedRatingLibraryEntry>(STORES.ratingEntries)
        );
      }

      return [...candidates.values()]
        .filter(
          (entry) =>
            entry.listId &&
            ready.has(entry.listId) &&
            ratingEntryMatches(entry, query, request)
        )
        .sort((a, b) =>
          compareRatingSearchEntries(
            a,
            b,
            query,
            (entry) =>
              (entry.listId ? priority.get(entry.listId) : undefined) ??
              Number.MAX_SAFE_INTEGER
          )
        )
        .slice(0, request.limit ?? 25)
        .map(stripRatingEntryIndex);
    },
    findRatingEntriesByIdentity: async (identity) => {
      const lists = await idbRatingLists();
      const priority = new Map(lists.map((list) => [list.id, list.priority]));
      const ready = authoritativeRatingListIds(lists);
      const candidates = new Map<string, IndexedRatingLibraryEntry>();
      const add = (entries: IndexedRatingLibraryEntry[]): void => {
        for (const entry of entries) candidates.set(entry.id, entry);
      };
      if (identity.fideId != null) {
        add(
          await idbGetAll<IndexedRatingLibraryEntry>(
            STORES.ratingEntries,
            'fideId',
            identity.fideId
          )
        );
      }
      if (identity.chessResultsUid != null) {
        add(
          await idbGetAll<IndexedRatingLibraryEntry>(
            STORES.ratingEntries,
            'chessResultsUid',
            identity.chessResultsUid
          )
        );
      }
      if (identity.nationalId) {
        add(
          await idbGetAll<IndexedRatingLibraryEntry>(
            STORES.ratingEntries,
            'nationalIdKey',
            normalizedRatingText(identity.nationalId)
          )
        );
      }
      if (identity.name) {
        add(
          await idbGetAll<IndexedRatingLibraryEntry>(
            STORES.ratingEntries,
            'nameKey',
            ratingNameKey(identity.name)
          )
        );
      }
      return dedupeRatingEntriesByPlayer(
        [...candidates.values()]
          .filter((entry) => entry.listId && ready.has(entry.listId))
          .sort((a, b) =>
            compareRatingIdentityEntries(
              a,
              b,
              identity,
              (entry) =>
                (entry.listId ? priority.get(entry.listId) : undefined) ??
                Number.MAX_SAFE_INTEGER
            )
          )
          .map(stripRatingEntryIndex)
      );
    },
    beginRatingListImport: async ({
      name,
      source,
      sourceKey,
      provenance,
      importedAt,
    }) => {
      const listId = `list-${importedAt.toString(36)}-${Math.random()
        .toString(36)
        .slice(2, 10)}`;
      let finished = false;
      const list: StoredRatingList = {
        id: listId,
        name,
        source,
        sourceKey,
        provenance,
        importedAt,
        priority: Number.MAX_SAFE_INTEGER,
        entryCount: 0,
        status: 'importing',
        heartbeatAt: Date.now(),
      };
      {
        const { store, tx } = await idbStore(STORES.ratingLists, 'readwrite');
        store.put(list);
        await idbTransactionDone(tx);
      }
      return {
        listId,
        addEntries: async (entries) => {
          if (finished) throw new Error('rating-list import is already closed');
          await idbPutMany(
            STORES.ratingEntries,
            entries.map((entry) =>
              prepareRatingEntry({
                ...entry,
                listId,
                listName: name,
                importedAt,
              })
            )
          );
          const { store, tx } = await idbStore(STORES.ratingLists, 'readwrite');
          store.put({ ...list, heartbeatAt: Date.now() } as StoredRatingList);
          await idbTransactionDone(tx);
        },
        commit: async () => {
          if (finished) throw new Error('rating-list import is already closed');
          const db = await openDB();
          // Read existing priorities, count the staged rows, shift ready
          // versions, and activate this version in one readwrite transaction.
          // IndexedDB serializes overlapping readwrite transactions on these
          // stores, so concurrent commits cannot both claim priority zero.
          const tx = db.transaction(
            [STORES.ratingLists, STORES.ratingEntries],
            'readwrite'
          );
          const listsStore = tx.objectStore(STORES.ratingLists);
          const entriesStore = tx.objectStore(STORES.ratingEntries);
          const existing = await idbRequest<RatingList[]>(listsStore.getAll());
          const entryCount = await idbRequest<number>(
            entriesStore.index('listId').count(listId)
          );
          for (const candidate of existing) {
            if (candidate.id !== listId && candidate.status === 'ready') {
              listsStore.put({
                ...candidate,
                priority: candidate.priority + 1,
              });
            }
          }
          listsStore.put({
            ...list,
            status: 'ready',
            priority: 0,
            entryCount,
          });
          await idbTransactionDone(tx);
          finished = true;
        },
        abort: async () => {
          if (finished) return;
          finished = true;
          await idbDeleteRatingList(listId);
        },
      };
    },
    setRatingListOrder: async (listIds) => {
      const lists = await idbRatingLists();
      const order = new Map(listIds.map((id, index) => [id, index]));
      const ordered = [...lists].sort((a, b) => {
        const aOrder = order.get(a.id) ?? Number.MAX_SAFE_INTEGER;
        const bOrder = order.get(b.id) ?? Number.MAX_SAFE_INTEGER;
        return aOrder - bOrder || a.priority - b.priority;
      });
      const db = await openDB();
      const tx = db.transaction(STORES.ratingLists, 'readwrite');
      const store = tx.objectStore(STORES.ratingLists);
      ordered.forEach((list, index) => {
        store.put({ ...list, priority: index });
      });
      await idbTransactionDone(tx);
    },
    exportRatingEntries: exportEntries,
    importRatingLibrarySnapshot: replaceSnapshot,
    upsertLegacyRatingEntries: upsertLegacy,
    deleteLegacyRatingEntry: async (id) => {
      const entry = await request_<RatingLibraryEntry | undefined>(
        STORES.ratingEntries,
        'readonly',
        (store) => store.get(id) as IDBRequest<RatingLibraryEntry | undefined>
      );
      await request_<undefined>(STORES.ratingEntries, 'readwrite', (store) =>
        store.delete(id)
      );
      if (entry?.listId) {
        const lists = await idbRatingLists(true);
        const list = lists.find((candidate) => candidate.id === entry.listId);
        if (list) {
          const { store, tx } = await idbStore(STORES.ratingLists, 'readwrite');
          store.put({
            ...list,
            entryCount: Math.max(0, list.entryCount - 1),
          });
          await idbTransactionDone(tx);
        }
      }
    },
    clearRatingLibrary: async () => {
      const db = await openDB();
      const tx = db.transaction(
        [STORES.ratingEntries, STORES.ratingLists],
        'readwrite'
      );
      tx.objectStore(STORES.ratingEntries).clear();
      tx.objectStore(STORES.ratingLists).clear();
      await idbTransactionDone(tx);
    },
  };
};

// --- Backend selection ------------------------------------------------------

const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

let backendPromise: Promise<Backend> | null = null;
const backend = (): Promise<Backend> => {
  backendPromise ??= (isTauri ? sqlBackend() : idbBackend()).catch((e) => {
    backendPromise = null;
    throw e;
  });
  return backendPromise;
};

export const db = {
  getAllTournaments: () =>
    backend().then((b) => b.all<Tournament>(STORES.tournaments)),
  getTournament: (id: string) =>
    backend().then((b) => b.byId<Tournament>(STORES.tournaments, id)),
  createTournament: (data: Tournament) =>
    backend().then((b) => b.create(STORES.tournaments, data)),
  updateTournament: (data: Tournament) =>
    backend().then((b) => b.update(STORES.tournaments, data)),
  deleteTournament: (id: string) =>
    backend().then((b) => b.remove(STORES.tournaments, id)),

  getParticipants: (tournamentId: string) =>
    backend().then((b) =>
      b.byIndex<Participant>(STORES.participants, 'tournamentId', tournamentId)
    ),
  createParticipant: (data: Participant) =>
    backend().then((b) => b.create(STORES.participants, data)),
  createParticipants: (items: Participant[]) =>
    backend().then((b) => b.createBatch(STORES.participants, items)),
  updateParticipant: (data: Participant) =>
    backend().then((b) => b.update(STORES.participants, data)),
  updateParticipants: (items: Participant[]) =>
    backend().then((b) => b.updateBatch(STORES.participants, items)),
  deleteParticipant: (id: string) =>
    backend().then((b) => b.remove(STORES.participants, id)),

  getMatches: (tournamentId: string) =>
    backend().then((b) =>
      b.byIndex<Match>(STORES.matches, 'tournamentId', tournamentId)
    ),
  createMatch: (data: Match) =>
    backend().then((b) => b.create(STORES.matches, data)),
  createMatches: (items: Match[]) =>
    backend().then((b) => b.createBatch(STORES.matches, items)),
  updateMatch: (data: Match) =>
    backend().then((b) => b.update(STORES.matches, data)),
  deleteMatch: (id: string) =>
    backend().then((b) => b.remove(STORES.matches, id)),

  getGroups: (tournamentId: string) =>
    backend().then((b) =>
      b.byIndex<Group>(STORES.groups, 'tournamentId', tournamentId)
    ),
  createGroup: (data: Group) =>
    backend().then((b) => b.create(STORES.groups, data)),
  updateGroup: (data: Group) =>
    backend().then((b) => b.update(STORES.groups, data)),
  deleteGroup: (id: string) =>
    backend().then((b) => b.remove(STORES.groups, id)),

  getSnapshots: (tournamentId: string) =>
    backend().then((b) =>
      b.byIndex<StandingSnapshot>(
        STORES.snapshots,
        'tournamentId',
        tournamentId
      )
    ),
  createSnapshot: (data: StandingSnapshot) =>
    backend().then((b) => b.create(STORES.snapshots, data)),
  deleteSnapshot: (id: string) =>
    backend().then((b) => b.remove(STORES.snapshots, id)),

  // Compatibility methods for the pre-indexed API. New code should use the
  // list/session/query methods below rather than materializing the library.
  getRatingEntries: () => backend().then((b) => b.exportRatingEntries()),
  upsertRatingEntry: (data: RatingLibraryEntry) =>
    backend()
      .then((b) => b.upsertLegacyRatingEntries([data]))
      .then(() => data),
  upsertRatingEntries: (items: RatingLibraryEntry[]) =>
    backend().then((b) => b.upsertLegacyRatingEntries(items)),
  deleteRatingEntry: (id: string) =>
    backend().then((b) => b.deleteLegacyRatingEntry(id)),
  clearRatingEntries: () => backend().then((b) => b.clearRatingLibrary()),

  getRatingLists: () => backend().then((b) => b.ratingLists()),
  getRatingEntryCount: () => backend().then((b) => b.ratingEntryCount()),
  searchRatingEntries: (request: RatingEntrySearchRequest) =>
    backend().then((b) => b.searchRatingEntries(request)),
  findRatingEntriesByIdentity: (identity: RatingIdentityLookup) =>
    backend().then((b) => b.findRatingEntriesByIdentity(identity)),
  beginRatingListImport: (input: {
    name: string;
    source?: string;
    sourceKey?: string;
    provenance?: RatingList['provenance'];
    importedAt: number;
  }) => backend().then((b) => b.beginRatingListImport(input)),
  setRatingListOrder: (listIds: string[]) =>
    backend().then((b) => b.setRatingListOrder(listIds)),
  exportRatingEntries: () => backend().then((b) => b.exportRatingEntries()),
  importRatingLibrarySnapshot: (
    lists: RatingList[],
    entries: RatingLibraryEntry[]
  ) => backend().then((b) => b.importRatingLibrarySnapshot(lists, entries)),
};

export const clearAll = async (): Promise<void> => {
  const b = await backend();
  await Promise.all(
    Object.values(STORES)
      .filter(
        (store) =>
          store !== STORES.ratingEntries &&
          store !== STORES.ratingLists &&
          store !== STORES.ratingMeta
      )
      .map((s) => b.clear(s))
  );
  await b.clearRatingLibrary();
};

export const exportAll = async (): Promise<{
  tournaments: Tournament[];
  participants: Participant[];
  matches: Match[];
  groups: Group[];
  ratingEntries: RatingLibraryEntry[];
  ratingLists: RatingList[];
}> => {
  const b = await backend();
  const [
    tournaments,
    participants,
    matches,
    groups,
    ratingEntries,
    ratingLists,
  ] = await Promise.all([
    b.all<Tournament>(STORES.tournaments),
    b.all<Participant>(STORES.participants),
    b.all<Match>(STORES.matches),
    b.all<Group>(STORES.groups),
    b.exportRatingEntries(),
    b.ratingLists(),
  ]);
  return {
    tournaments,
    participants,
    matches,
    groups,
    ratingEntries,
    ratingLists,
  };
};

export const importAll = async (data: {
  tournaments: Tournament[];
  participants: Participant[];
  matches: Match[];
  groups: Group[];
  ratingEntries?: RatingLibraryEntry[];
  ratingLists?: RatingList[];
}): Promise<void> => {
  await clearAll();
  const b = await backend();
  await Promise.all([
    b.createBatch(STORES.tournaments, data.tournaments),
    b.createBatch(STORES.participants, data.participants),
    b.createBatch(STORES.matches, data.matches),
    b.createBatch(STORES.groups, data.groups),
  ]);
  if (data.ratingEntries?.length) {
    const snapshot = data.ratingLists?.length
      ? {
          lists: data.ratingLists,
          entries: data.ratingEntries.map((entry) =>
            versionedRatingEntry(entry)
          ),
        }
      : ratingSnapshotFromEntries(data.ratingEntries);
    await b.importRatingLibrarySnapshot(snapshot.lists, snapshot.entries);
  }
};
