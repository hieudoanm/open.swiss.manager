import '@testing-library/jest-dom';

class FakeRequest {
  result: unknown = undefined;
  error: unknown = null;
  transaction: FakeTransaction | null = null;
  onsuccess: ((ev: { target: FakeRequest }) => void) | null = null;
  onerror: ((ev: { target: FakeRequest }) => void) | null = null;
  onupgradeneeded: ((ev: { target: FakeRequest }) => void) | null = null;

  succeed(value: unknown): FakeRequest {
    this.result = value;
    queueMicrotask(() => this.onsuccess?.({ target: this }));
    return this;
  }

  fail(error: unknown): FakeRequest {
    this.error = error;
    queueMicrotask(() => this.onerror?.({ target: this }));
    return this;
  }
}

class FakeIndex {
  constructor(
    private store: FakeObjectStore,
    private name: string
  ) {}

  getAll(value?: unknown): FakeRequest {
    return this.store.getIndexAll(this.name, value);
  }

  count(value?: unknown): FakeRequest {
    return this.store.countIndex(this.name, value);
  }
}

class FakeObjectStore {
  private records = new Map<unknown, Record<string, unknown>>();
  private indexDefinitions = new Map<
    string,
    { keyPath: string; multiEntry: boolean }
  >();

  constructor(
    private keyPath: string,
    private db: FakeDatabase
  ) {}

  indexNames = {
    contains: (name: string): boolean => this.indexDefinitions.has(name),
  };

  private op<T>(run: () => T): FakeRequest {
    const req = new FakeRequest();
    if (this.db.failOps) return req.fail(new Error('operation failed'));
    return req.succeed(run());
  }

  createIndex(
    name: string,
    keyPath: string,
    options?: { multiEntry?: boolean }
  ): FakeIndex {
    this.indexDefinitions.set(name, {
      keyPath,
      multiEntry: options?.multiEntry ?? false,
    });
    return new FakeIndex(this, name);
  }

  index(name: string): FakeIndex {
    return new FakeIndex(this, name);
  }

  getIndexAll(name: string, value: unknown): FakeRequest {
    const definition = this.indexDefinitions.get(name);
    if (!definition) return new FakeRequest().succeed([]);
    const data = Array.from(this.records.values()).filter((record) => {
      const indexed = record[definition.keyPath];
      if (value === undefined) return indexed !== undefined;
      if (definition.multiEntry && Array.isArray(indexed)) {
        return indexed.includes(value);
      }
      return indexed === value;
    });
    return this.op(() => data);
  }

  countIndex(name: string, value: unknown): FakeRequest {
    const definition = this.indexDefinitions.get(name);
    if (!definition) return new FakeRequest().succeed(0);
    const count = Array.from(this.records.values()).filter((record) => {
      const indexed = record[definition.keyPath];
      if (value === undefined) return indexed !== undefined;
      if (definition.multiEntry && Array.isArray(indexed)) {
        return indexed.includes(value);
      }
      return indexed === value;
    }).length;
    return this.op(() => count);
  }

  getAll(): FakeRequest {
    return this.op(() => Array.from(this.records.values()));
  }

  count(value?: unknown): FakeRequest {
    return this.op(() =>
      value === undefined
        ? this.records.size
        : Array.from(this.records.values()).filter((record) => record === value)
            .length
    );
  }

  get(key: unknown): FakeRequest {
    return this.op(() => this.records.get(key));
  }

  add(data: Record<string, unknown>): FakeRequest {
    return this.op(() => {
      const key = data[this.keyPath];
      this.records.set(key, data);
      return key;
    });
  }

  put(data: Record<string, unknown>): FakeRequest {
    return this.op(() => {
      const key = data[this.keyPath];
      this.records.set(key, data);
      return key;
    });
  }

  delete(key: unknown): FakeRequest {
    return this.op(() => {
      this.records.delete(key);
      return undefined;
    });
  }

  openCursor(): FakeRequest {
    const request = new FakeRequest();
    const compareKeys = (a: unknown, b: unknown): number =>
      String(a).localeCompare(String(b));
    const keys = (): unknown[] =>
      Array.from(this.records.keys()).sort(compareKeys);
    let currentKey: unknown;
    const makeCursor = (): unknown => {
      if (currentKey === undefined || !this.records.has(currentKey)) {
        return null;
      }
      const key = currentKey;
      const store = this;
      return {
        key,
        value: this.records.get(key),
        update(data: Record<string, unknown>): FakeRequest {
          store.records.set(key, data);
          return new FakeRequest().succeed(key);
        },
        delete(): FakeRequest {
          store.records.delete(key);
          return new FakeRequest().succeed(undefined);
        },
        continue(): void {
          // IndexedDB cursors retain their position even when the current key
          // is deleted. Advance to the first live key strictly after that
          // position rather than using a numeric index into a mutable array.
          currentKey = keys().find(
            (candidate) => compareKeys(candidate, key) > 0
          );
          request.result = makeCursor();
          queueMicrotask(() => request.onsuccess?.({ target: request }));
        },
      };
    };
    [currentKey] = keys();
    request.result = makeCursor();
    queueMicrotask(() => request.onsuccess?.({ target: request }));
    return request;
  }

  clear(): FakeRequest {
    return this.op(() => {
      this.records.clear();
      return undefined;
    });
  }
}

class FakeTransaction {
  oncomplete: ((ev: { target: FakeTransaction }) => void) | null = null;
  onerror: ((ev: { target: FakeTransaction }) => void) | null = null;
  onabort: ((ev: { target: FakeTransaction }) => void) | null = null;
  error: unknown = null;
  completed = false;
  failed = false;

  constructor(
    private names: string[],
    private db: FakeDatabase,
    passive = false
  ) {
    if (!passive) {
      setTimeout(() => {
        if (this.db.failOps) {
          this.error = new Error('transaction failed');
          this.failed = true;
          this.onerror?.({ target: this });
        } else {
          this.completed = true;
          this.oncomplete?.({ target: this });
        }
      });
    }
  }

  objectStore(name?: string): FakeObjectStore {
    const storeName = name ?? this.names[0];
    const store = this.db.getStore(storeName);
    if (!store) throw new Error('store not found');
    return store;
  }
}

class FakeDatabase {
  private stores = new Map<string, FakeObjectStore>();

  constructor(private owner: FakeIndexedDB) {}

  get failOps(): boolean {
    return this.owner.failOps;
  }

  getStore(name: string): FakeObjectStore | undefined {
    return this.stores.get(name);
  }

  objectStoreNames = {
    contains: (name: string): boolean => this.stores.has(name),
  };

  createObjectStore(
    name: string,
    options: { keyPath?: string }
  ): FakeObjectStore {
    const store = new FakeObjectStore(options.keyPath ?? 'id', this);
    this.stores.set(name, store);
    return store;
  }

  transaction(names: string | string[]): FakeTransaction {
    return new FakeTransaction(Array.isArray(names) ? names : [names], this);
  }
}

class FakeIndexedDB {
  failOpen = false;
  failOps = false;
  preExistingStores: string[] = [];
  preExistingData: Record<string, Array<Record<string, unknown>>> = {};
  lastDb: FakeDatabase | null = null;

  open(): FakeRequest {
    const req = new FakeRequest();
    const db = new FakeDatabase(this);
    this.lastDb = db;
    req.result = db;
    req.transaction = new FakeTransaction([], db, true);

    for (const name of this.preExistingStores) {
      const store = db.createObjectStore(name, { keyPath: 'id' });
      if (name === 'tournaments') {
        store.createIndex('status', 'status');
      }
      if (name !== 'tournaments') {
        store.createIndex('tournamentId', 'tournamentId');
      }
      for (const row of this.preExistingData[name] ?? []) {
        store.add(row);
      }
    }

    queueMicrotask(() => {
      if (this.failOpen) {
        req.fail(new Error('open failed'));
        return;
      }
      req.onupgradeneeded?.({ target: req });
      req.succeed(db);
    });

    return req;
  }
}

const fakeIndexedDB = new FakeIndexedDB();
(globalThis as unknown as { indexedDB: unknown }).indexedDB = fakeIndexedDB;

Object.defineProperty(URL, 'createObjectURL', {
  value: jest.fn(() => 'blob:fake'),
  configurable: true,
});
Object.defineProperty(URL, 'revokeObjectURL', {
  value: jest.fn(),
  configurable: true,
});

// jsdom lacks TextEncoder/TextDecoder (needed by @swiss-manager/wasm glue)
import { TextDecoder, TextEncoder } from 'util';
Object.assign(globalThis, { TextDecoder, TextEncoder });

// jsdom lacks fetch — wasm-bindgen loads its .wasm via fetch(file://…).
// Serve local files so @swiss-manager/wasm initializes in tests.
import { readFile } from 'fs/promises';
import { fileURLToPath } from 'url';
if (typeof globalThis.fetch !== 'function') {
  globalThis.fetch = (async (input: unknown) => {
    const url =
      typeof input === 'string'
        ? input
        : input instanceof URL
          ? input.href
          : (input as { url: string }).url;
    // return raw bytes: with no Response global the wasm glue feeds them
    // straight to WebAssembly.instantiate
    return (await readFile(fileURLToPath(url))) as unknown as Response;
  }) as typeof fetch;
}
