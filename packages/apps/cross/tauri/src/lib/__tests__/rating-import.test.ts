import { parseRatingListFileInBatches } from '@/lib/rating-import';
import { swissImportPlayers } from '@/lib/swiss';

jest.mock('@/lib/swiss', () => ({
  swissImportPlayers: jest.fn(),
}));

const mockedImport = swissImportPlayers as jest.MockedFunction<
  typeof swissImportPlayers
>;

describe('streaming rating-list import parser', () => {
  beforeEach(() => {
    mockedImport.mockReset();
    mockedImport.mockImplementation(async (input) =>
      input
        .split('\n')
        .slice(1)
        .filter(Boolean)
        .map((row) => ({ name: row.split(',')[0] }))
    );
  });

  it('keeps CSV headers and batches complete records without materializing all players', async () => {
    const csv = [
      'name,rating',
      'One,2000',
      'Two,2010',
      'Three,2020',
      'Four,2030',
      'Five,2040',
    ].join('\n');
    const batches: string[][] = [];
    await parseRatingListFileInBatches(
      new File([csv], 'ratings.csv'),
      async (players) => {
        batches.push(players.map((player) => player.name));
      },
      2
    );

    expect(batches).toEqual([['One', 'Two'], ['Three', 'Four'], ['Five']]);
    expect(mockedImport).toHaveBeenCalledTimes(3);
    for (const call of mockedImport.mock.calls) {
      expect(call[0]).toMatch(/^name,rating\n/);
    }
  });

  it('treats quoted multiline CSV fields as one record boundary', async () => {
    mockedImport.mockImplementation(async (input) => {
      const rows = input.split('\n').slice(1).filter(Boolean);
      return rows.map((row) => ({ name: row.split(',')[0] }));
    });
    const inputs: string[] = [];
    await parseRatingListFileInBatches(
      new File(['name,club\nAlice,"North\nClub"\nBeta,Club'], 'ratings.csv'),
      async () => undefined,
      1
    );
    expect(mockedImport).toHaveBeenCalledTimes(2);
    inputs.push(...mockedImport.mock.calls.map(([input]) => input));
    expect(inputs[0]).toContain('Alice,"North\nClub"');
    expect(inputs[1]).toContain('Beta,Club');
  });

  it('streams paired XML player blocks independently of the root document', async () => {
    mockedImport.mockImplementation(async (input) => [
      { name: /<name>([^<]+)/.exec(input)?.[1] ?? 'unknown' },
    ]);
    const xml =
      '<players><player><name>One</name></player><player><name>Two</name></player></players>';
    const names: string[] = [];
    await parseRatingListFileInBatches(
      new File([xml], 'ratings.xml'),
      async (players) => {
        names.push(...players.map((player) => player.name));
      },
      1
    );
    expect(names).toEqual(['One', 'Two']);
    expect(mockedImport).toHaveBeenCalledTimes(2);
    expect(mockedImport.mock.calls[0][0].startsWith('<player')).toBe(true);
  });

  it('streams chess-results self-closing Daten rows', async () => {
    mockedImport.mockImplementation(async (input) =>
      [...input.matchAll(/Firstname="([^"]+)/g)].map((match) => ({
        name: match[1],
      }))
    );
    const xml =
      '<Alphabetic><Daten Firstname="One" Lastname="A" Uid="1"/><Daten Firstname="Two" Lastname="B" Uid="2"/></Alphabetic>';
    const names: string[] = [];
    await parseRatingListFileInBatches(
      new File([xml], 'alphabetic.xml'),
      async (players) => {
        names.push(...players.map((player) => player.name));
      },
      2
    );
    expect(names).toEqual(['One', 'Two']);
  });

  it('parses fixed-size byte chunks without splitting UTF-8 characters', async () => {
    const rows = ['name,rating'];
    for (let index = 0; index < 12000; index += 1) {
      rows.push(`José Müller ${index},${1800 + (index % 200)}`);
    }
    let count = 0;
    await parseRatingListFileInBatches(
      new File([rows.join('\n')], 'unicode.csv'),
      async (players) => {
        count += players.length;
      },
      500
    );
    expect(count).toBe(12000);
    expect(mockedImport).toHaveBeenCalledTimes(24);
  });

  it('reads large files in bounded fixed-size slices', async () => {
    const rows = ['name,rating'];
    for (let index = 0; index < 20000; index += 1) {
      rows.push(`Bounded Player ${index},${1800 + (index % 200)}`);
    }
    const file = new File([rows.join('\n')], 'bounded.csv');
    const originalSlice = file.slice.bind(file);
    const sliceSizes: number[] = [];
    Object.defineProperty(file, 'slice', {
      value: (start?: number, end?: number, contentType?: string) => {
        const sliced = originalSlice(start, end, contentType);
        sliceSizes.push((end ?? file.size) - (start ?? 0));
        return sliced;
      },
    });

    let count = 0;
    await parseRatingListFileInBatches(
      file,
      async (players) => {
        count += players.length;
      },
      500
    );

    expect(count).toBe(20000);
    expect(sliceSizes.length).toBeGreaterThan(1);
    expect(Math.max(...sliceSizes)).toBeLessThanOrEqual(256 * 1024);
  });

  it('rejects corrupt oversized unterminated records instead of buffering without bound', async () => {
    const csv = `name,club\nAlice,"${'x'.repeat(1024 * 1024 + 10)}`;
    await expect(
      parseRatingListFileInBatches(
        new File([csv], 'corrupt.csv'),
        () => undefined
      )
    ).rejects.toThrow('maximum supported size');
    expect(mockedImport).not.toHaveBeenCalled();
  });

  it('honors cancellation before parsing or storing a batch', async () => {
    const controller = new AbortController();
    controller.abort();
    await expect(
      parseRatingListFileInBatches(
        new File(['name\nOne'], 'ratings.csv'),
        () => undefined,
        500,
        controller.signal
      )
    ).rejects.toMatchObject({ name: 'AbortError' });
    expect(mockedImport).not.toHaveBeenCalled();
  });
});
