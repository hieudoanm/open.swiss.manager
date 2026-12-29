import { swissImportPlayers } from '@/lib/swiss';
import type { SwissImportedPlayer } from '@/lib/swiss-types';

export interface RatingImportProgress {
  bytesRead: number;
  totalBytes: number;
  playersImported: number;
}

export interface RatingImportBatchHandler {
  (
    players: SwissImportedPlayer[],
    progress: Omit<RatingImportProgress, 'playersImported'>
  ): void | Promise<void>;
}

const abortError = (): Error => {
  const error = new Error('Rating-list import cancelled');
  error.name = 'AbortError';
  return error;
};

const throwIfAborted = (signal?: AbortSignal): void => {
  if (signal?.aborted) throw abortError();
};

type RatingFileFormat = 'csv' | 'trf' | 'xml';

const detectFormat = (sample: string, fileName: string): RatingFileFormat => {
  const extension = fileName.toLowerCase().split('.').pop() ?? '';
  if (extension === 'trf' || extension === 'trf16') return 'trf';
  const first = sample.replace(/^\uFEFF/, '').trimStart();
  if (first.startsWith('<')) return 'xml';
  if (/^001\s/m.test(sample)) return 'trf';
  return 'csv';
};

const RATING_IMPORT_CHUNK_BYTES = 256 * 1024;
/** A quoted CSV record, XML player block, or newline-delimited row larger than
 * this is treated as malformed. The cap is far above realistic player metadata
 * and prevents corrupt files from defeating the importer's bounded-memory
 * behavior merely by omitting a closing quote/tag/newline. */
const MAX_RATING_RECORD_CHARS = 1024 * 1024;

const readBlobBytes = async (blob: Blob): Promise<Uint8Array> => {
  if (typeof blob.arrayBuffer === 'function') {
    return new Uint8Array(await blob.arrayBuffer());
  }
  const buffer = await new Promise<ArrayBuffer>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as ArrayBuffer);
    reader.onerror = () => reject(reader.error);
    reader.readAsArrayBuffer(blob);
  });
  return new Uint8Array(buffer);
};

const readTextChunks = async function* (
  file: Blob,
  signal?: AbortSignal
): AsyncGenerator<{ text: string; bytesRead: number; flush: boolean }> {
  const decoder = new TextDecoder();
  let bytesRead = 0;
  if (typeof file.slice === 'function') {
    while (bytesRead < file.size) {
      throwIfAborted(signal);
      const end = Math.min(file.size, bytesRead + RATING_IMPORT_CHUNK_BYTES);
      const bytes = await readBlobBytes(file.slice(bytesRead, end));
      bytesRead = end;
      yield {
        text: decoder.decode(bytes, { stream: true }),
        bytesRead,
        flush: false,
      };
    }
    yield { text: decoder.decode(), bytesRead, flush: true };
    return;
  }

  // Legacy test/fallback environments without Blob.slice necessarily
  // materialize the file once. Production browser and Tauri runtimes use the
  // fixed-size chunked path above, which keeps the importer bounded even if
  // the platform's Blob.stream implementation uses very large chunks.
  throwIfAborted(signal);
  const text =
    typeof file.text === 'function'
      ? await file.text()
      : await new Promise<string>((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result ?? ''));
          reader.onerror = () => reject(reader.error);
          reader.readAsText(file);
        });
  throwIfAborted(signal);
  bytesRead = file.size;
  yield { text, bytesRead, flush: true };
};

interface CsvSplitState {
  inQuotes: boolean;
}

const splitCsvRecords = (
  input: string,
  state: CsvSplitState,
  flush: boolean
): { records: string[]; rest: string } => {
  const records: string[] = [];
  let start = 0;
  let inQuotes = state.inQuotes;
  for (let index = 0; index < input.length; index += 1) {
    const char = input[index];
    if (char === '"') {
      if (inQuotes && input[index + 1] === '"') {
        index += 1;
      } else {
        inQuotes = !inQuotes;
      }
    } else if (char === '\n' && !inQuotes) {
      records.push(input.slice(start, index).replace(/\r$/, ''));
      start = index + 1;
    }
  }
  state.inQuotes = inQuotes;
  const rest = input.slice(start);
  if (flush && rest.trim()) {
    records.push(rest.replace(/\r$/, ''));
    return { records, rest: '' };
  }
  return { records, rest };
};

const xmlStarts = [
  { open: '<player', close: '</player>' },
  { open: '<row', close: '</row>' },
] as const;

const extractXmlBlocks = (
  input: string
): { blocks: string[]; rest: string } => {
  const blocks: string[] = [];
  let rest = input;
  for (;;) {
    const lower = rest.toLowerCase();
    let best: { start: number; end: number } | undefined;
    for (const pattern of xmlStarts) {
      const start = lower.indexOf(pattern.open);
      if (start < 0) continue;
      const closeAt = lower.indexOf(pattern.close, start);
      if (closeAt < 0) continue;
      const end = closeAt + pattern.close.length;
      if (!best || start < best.start) best = { start, end };
    }

    const datenStart = lower.indexOf('<daten');
    if (datenStart >= 0) {
      const datenEnd = lower.indexOf('/>', datenStart);
      if (datenEnd >= 0) {
        const end = datenEnd + 2;
        if (!best || datenStart < best.start) {
          best = { start: datenStart, end };
        }
      }
    }

    if (!best) {
      // Discard XML root/prologue text already scanned, but retain a trailing
      // '<' because it may be the beginning of a block split across chunks.
      const lastOpen = rest.lastIndexOf('<');
      const scannedStart = xmlStarts
        .map((pattern) => lower.indexOf(pattern.open))
        .filter((position) => position >= 0)
        .sort((a, b) => a - b)[0];
      if (scannedStart === undefined && lastOpen >= 0) {
        rest = rest.slice(lastOpen);
      } else if (scannedStart === undefined && lower.indexOf('<daten') < 0) {
        rest = rest.slice(Math.max(0, rest.length - 16));
      }
      return { blocks, rest };
    }

    blocks.push(rest.slice(best.start, best.end));
    rest = rest.slice(best.end);
  }
};

/**
 * Parse CSV/TRF/XML rating lists incrementally and invoke `onBatch` for at
 * most `batchSize` source records at a time. Parsing itself remains delegated
 * to the shared WASM/core parser so file-format behavior cannot diverge.
 */
export const parseRatingListFileInBatches = async (
  file: Blob & { name?: string },
  onBatch: RatingImportBatchHandler,
  batchSize = 500,
  signal?: AbortSignal
): Promise<void> => {
  let format: RatingFileFormat | null = null;
  let rest = '';
  let csvHeader = '';
  let records: string[] = [];
  const csvState: CsvSplitState = { inQuotes: false };

  const flushBatch = async (
    bytesRead: number,
    totalBytes: number
  ): Promise<void> => {
    if (!records.length || !format) return;
    const input =
      format === 'csv'
        ? `${csvHeader}\n${records.join('\n')}`
        : records.join('\n');
    const parsed = await swissImportPlayers(input);
    records = [];
    if (parsed.length) {
      await onBatch(parsed, { bytesRead, totalBytes });
    }
  };

  for await (const chunk of readTextChunks(file, signal)) {
    throwIfAborted(signal);
    rest += chunk.text;
    format ??= detectFormat(rest, file.name ?? 'rating-list');

    if (format === 'csv') {
      const split = splitCsvRecords(rest, csvState, chunk.flush);
      rest = split.rest;
      for (const record of split.records) {
        if (!record.trim() || record.trim().startsWith('#')) continue;
        if (!csvHeader) {
          csvHeader = record;
        } else {
          records.push(record);
        }
        if (records.length >= batchSize) {
          await flushBatch(chunk.bytesRead, file.size);
          throwIfAborted(signal);
        }
      }
    } else if (format === 'trf') {
      const lines = rest.split('\n');
      rest = chunk.flush ? '' : (lines.pop() ?? '');
      for (const line of lines) {
        if (line.startsWith('001')) records.push(line.replace(/\r$/, ''));
        if (records.length >= batchSize) {
          await flushBatch(chunk.bytesRead, file.size);
          throwIfAborted(signal);
        }
      }
      if (chunk.flush && rest.startsWith('001')) {
        records.push(rest.replace(/\r$/, ''));
        rest = '';
      }
    } else {
      const extracted = extractXmlBlocks(rest);
      rest = extracted.rest;
      for (const block of extracted.blocks) {
        records.push(block);
        if (records.length >= batchSize) {
          await flushBatch(chunk.bytesRead, file.size);
          throwIfAborted(signal);
        }
      }
    }

    if (rest.length > MAX_RATING_RECORD_CHARS) {
      throw new Error(
        'Rating-list record exceeds the maximum supported size; the file may be malformed'
      );
    }

    if (chunk.flush) {
      if (format === 'csv' && rest.trim() && csvHeader) {
        records.push(rest.replace(/\r$/, ''));
        rest = '';
      }
      await flushBatch(chunk.bytesRead, file.size);
      throwIfAborted(signal);
    }
  }
};
