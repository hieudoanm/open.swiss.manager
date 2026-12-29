import {
  clearRatingLibrary,
  ratingEntryScopedId,
  getRatingEntries,
  importRatingEntries,
  ratingEntryFromImport,
  ratingEntryId,
  ratingEntryParticipantPatch,
  ratingEntryToParticipant,
  searchRatingEntries,
} from '@/lib/rating-library';
import { db } from '@/lib/db';

jest.mock('@/lib/db', () => ({
  db: {
    beginRatingListImport: jest.fn(),
    getRatingLists: jest.fn().mockResolvedValue([]),
    exportRatingEntries: jest.fn(),
    clearRatingEntries: jest.fn(),
  },
}));

const mockedDb = db as jest.Mocked<typeof db>;

describe('rating-library', () => {
  beforeEach(() => jest.clearAllMocks());

  it('prefers stable external identifiers in rating entry ids', () => {
    expect(
      ratingEntryId({ name: 'Alice', fide_id: 123, national_id: 'N1' })
    ).toBe('fide:123');
    expect(ratingEntryId({ name: 'Alice', chess_results_uid: 77 })).toBe(
      'cr:77'
    );
    expect(ratingEntryId({ name: 'Alice', national_id: 'N1' })).toBe('nat:N1');
    expect(
      ratingEntryScopedId({ name: 'Alice', fide_id: 123 }, 'March 2026')
    ).toBe('March 2026::fide:123');
  });

  it('normalizes fallback name ids across punctuation, case, and federation', () => {
    expect(
      ratingEntryId({ name: "  ALICE   O'Neil  ", federation: 'ENG' })
    ).toBe('name:alice o neil eng');
    expect(ratingEntryId({ name: 'Bob' })).toBe('name:bob');
  });

  it('maps every supported import metadata field into an entry', () => {
    const entry = ratingEntryFromImport(
      {
        name: 'Alice Smith',
        family_name: 'Smith',
        given_name: 'Alice',
        short_name: 'Smith A',
        title: 'WGM',
        rating: 2300,
        national_rating: 2250,
        fide_id: 123,
        federation: 'ENG',
        sex: 'F',
        birth_date: '1998-02-03',
        club: 'Club',
        club_number: 'C1',
        club_name: 'Club Name',
        national_id: 'N1',
        chess_results_uid: 55,
        k_factor: 20,
        player_type: 'U20',
        board_number: 2,
        team_number: 4,
        rank_correction: -1,
        additional_points: 0.5,
        pairing_order: 12,
        status: 'active',
        source: 'test-source',
      },
      'March list',
      123456
    );

    expect(entry).toEqual({
      id: 'March list::fide:123',
      listId: 'March list',
      listName: 'March list',
      source: 'test-source',
      importedAt: 123456,
      name: 'Alice Smith',
      familyName: 'Smith',
      givenName: 'Alice',
      shortName: 'Smith A',
      title: 'WGM',
      rating: 2300,
      nationalRating: 2250,
      fideId: 123,
      federation: 'ENG',
      sex: 'F',
      birthDate: '1998-02-03',
      club: 'Club',
      clubNumber: 'C1',
      clubName: 'Club Name',
      nationalId: 'N1',
      chessResultsUid: 55,
      kFactor: 20,
      playerType: 'U20',
      boardNumber: 2,
      teamNumber: 4,
      rankCorrection: -1,
      additionalPoints: 0.5,
      pairingOrder: 12,
      playerStatus: 'active',
    });
  });

  it('uses club name as a club fallback', () => {
    expect(
      ratingEntryFromImport({ name: 'A', club_name: 'Fallback' }, 'L').club
    ).toBe('Fallback');
  });

  it('imports entries through an atomic list session and exposes pass-through operations', async () => {
    const added: unknown[][] = [];
    const session = {
      listId: 'April',
      addEntries: jest.fn(async (entries: unknown[]) => {
        added.push(entries);
      }),
      commit: jest.fn(async () => undefined),
      abort: jest.fn(async () => undefined),
    };
    mockedDb.beginRatingListImport.mockResolvedValue(session);
    const players = [
      { name: 'One', fide_id: 1 },
      { name: 'Two', fide_id: 2 },
    ];
    await expect(importRatingEntries(players, 'April')).resolves.toBe(2);
    expect(added[0]).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          id: 'April::fide:1',
          listId: 'April',
          listName: 'April',
        }),
        expect.objectContaining({
          id: 'April::fide:2',
          listId: 'April',
          listName: 'April',
        }),
      ])
    );
    expect(session.commit).toHaveBeenCalled();
    expect(session.abort).not.toHaveBeenCalled();

    mockedDb.exportRatingEntries.mockResolvedValue([]);
    await expect(getRatingEntries()).resolves.toEqual([]);
    await clearRatingLibrary();
    expect(mockedDb.clearRatingEntries).toHaveBeenCalled();
  });

  it('keeps entries from simultaneously installed list versions distinct', async () => {
    const sessions = new Map<string, unknown[]>();
    mockedDb.beginRatingListImport.mockImplementation(async ({ name }) => {
      const rows: unknown[] = [];
      sessions.set(name, rows);
      return {
        listId: name,
        addEntries: async (entries: unknown[]) => {
          rows.push(...entries);
        },
        commit: async () => undefined,
        abort: async () => undefined,
      };
    });
    await importRatingEntries([{ name: 'One', fide_id: 1 }], 'January');
    await importRatingEntries([{ name: 'One', fide_id: 1 }], 'February');
    const first = sessions.get('January')![0] as { id: string };
    const second = sessions.get('February')![0] as { id: string };
    expect(first.id).toBe('January::fide:1');
    expect(second.id).toBe('February::fide:1');
    expect(first.id).not.toBe(second.id);
  });

  it('searches by exact numeric external ids before text metadata', () => {
    const entries = [
      {
        id: 'a',
        listName: 'L',
        importedAt: 1,
        name: 'Zed',
        fideId: 123,
      },
      {
        id: 'b',
        listName: 'L',
        importedAt: 1,
        name: 'Bee',
        chessResultsUid: 123,
      },
    ];
    expect(
      searchRatingEntries(entries, '123').map((entry) => entry.id)
    ).toEqual(['b', 'a']);
  });

  it('searches normalized text metadata, sorts, and applies limit', () => {
    const entries = [
      {
        id: 'old-low',
        listName: 'L',
        importedAt: 1,
        name: 'Alpha Club Player',
        rating: 1800,
        club: 'North Club',
      },
      {
        id: 'new-high',
        listName: 'L',
        importedAt: 2,
        name: 'Alpha Other',
        rating: 2100,
        federation: 'ENG',
      },
      {
        id: 'new-low',
        listName: 'L',
        importedAt: 2,
        name: 'Beta Alpha',
        nationalRating: 1900,
      },
      {
        id: 'irrelevant',
        listName: 'L',
        importedAt: 3,
        name: 'Gamma',
      },
    ];
    expect(
      searchRatingEntries(entries, 'alpha', 2).map((entry) => entry.id)
    ).toEqual(['new-high', 'new-low']);
    expect(searchRatingEntries(entries, 'north club')[0]?.id).toBe('old-low');
    expect(searchRatingEntries(entries, '   ')).toEqual([]);
  });

  it('filters rating ranges and federation without requiring a text query', () => {
    const entries = [
      {
        id: 'low',
        listName: 'L',
        importedAt: 1,
        name: 'Low',
        rating: 1800,
        federation: 'ENG',
      },
      {
        id: 'high',
        listName: 'L',
        importedAt: 1,
        name: 'High',
        rating: 2200,
        federation: 'FRA',
      },
      {
        id: 'national',
        listName: 'L',
        importedAt: 1,
        name: 'National',
        nationalRating: 2100,
        federation: 'ENG',
      },
    ];
    expect(
      searchRatingEntries(entries, '', 10, { minRating: 2000 }).map(
        (entry) => entry.id
      )
    ).toEqual(['high', 'national']);
    expect(
      searchRatingEntries(entries, '', 10, {
        maxRating: 2100,
        federation: 'eng',
      }).map((entry) => entry.id)
    ).toEqual(['national', 'low']);
  });

  it('omits absent metadata from participant patches so existing data is preserved', () => {
    const patch = ratingEntryParticipantPatch({
      id: 'name:alice',
      listName: 'Sparse list',
      importedAt: 1,
      name: 'Alice',
      rating: 2100,
    });

    expect(patch).toMatchObject({
      name: 'Alice',
      rating: 2100,
      source: 'Sparse list',
    });
    expect(Object.prototype.hasOwnProperty.call(patch, 'fideId')).toBe(false);
    expect(Object.prototype.hasOwnProperty.call(patch, 'clubName')).toBe(false);
    expect(Object.prototype.hasOwnProperty.call(patch, 'playerType')).toBe(
      false
    );
  });

  it('converts entries to participant creation and patch shapes', () => {
    const entry = {
      id: 'nat:N1',
      listName: 'List',
      importedAt: 1,
      name: 'Alice',
      title: 'IM',
      rating: 2400,
      fideId: 1,
      federation: 'FRA',
      sex: 'F',
      birthDate: '1990-01-01',
      club: 'Club',
      nationalId: 'N1',
      chessResultsUid: 9,
      familyName: 'Family',
      givenName: 'Given',
      shortName: 'Short',
      nationalRating: 2350,
      kFactor: 10,
      playerType: 'S30',
      clubNumber: 'CN',
      clubName: 'Club Name',
      boardNumber: 1,
      teamNumber: 2,
      rankCorrection: 1,
      additionalPoints: 2,
      pairingOrder: 3,
      playerStatus: 'active',
    };
    expect(ratingEntryToParticipant(entry, 't1', 5)).toEqual({
      tournamentId: 't1',
      seed: 5,
      ...ratingEntryParticipantPatch(entry),
      source: 'List',
    });
    expect(ratingEntryParticipantPatch(entry).source).toBe('List');
  });
});
