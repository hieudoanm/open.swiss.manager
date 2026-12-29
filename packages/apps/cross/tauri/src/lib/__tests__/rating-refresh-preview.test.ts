import { clearAll } from '@/lib/db';
import {
  importRatingEntries,
  planParticipantRatingRefreshRow,
  planParticipantsRatingRefresh,
} from '@/lib/rating-library';
import type { RatingLibraryEntry } from '@/types';

interface TestParticipant {
  id: string;
  name: string;
  seed: number;
  title?: string;
  rating?: number;
  fideId?: number;
  federation?: string;
  club?: string;
  nationalId?: string;
  chessResultsUid?: number;
  boardNumber?: number;
  teamNumber?: number;
  rankCorrection?: number;
  additionalPoints?: number;
  pairingOrder?: number;
  playerStatus?: string;
}

const entry = (input: Partial<RatingLibraryEntry>): RatingLibraryEntry => ({
  id: input.id ?? `entry-${input.name ?? 'x'}`,
  listName: 'List',
  importedAt: 1,
  name: input.name ?? 'Player',
  ...input,
});

describe('rating refresh preview planning', () => {
  beforeEach(async () => {
    await clearAll();
  });

  it('preserves differing identifiers as conflicts unless explicitly overwritten', () => {
    const participant: TestParticipant = {
      id: 'p1',
      name: 'Alice Example',
      seed: 1,
      fideId: 111,
      nationalId: 'LOCAL-1',
      chessResultsUid: 900,
      rating: 2000,
    };
    const matches = [
      entry({
        name: 'Alice Example',
        fideId: 111,
        nationalId: 'FED-1',
        chessResultsUid: 901,
        rating: 2100,
      }),
    ];

    const conservative = planParticipantRatingRefreshRow(participant, matches);
    expect(conservative.status).toBe('updated');
    expect(conservative.conflicts.map((item) => item.field)).toEqual([
      'nationalId',
      'chessResultsUid',
    ]);
    expect(conservative.updatedParticipant).toMatchObject({
      nationalId: 'LOCAL-1',
      chessResultsUid: 900,
      rating: 2100,
    });

    const overwrite = planParticipantRatingRefreshRow(
      participant,
      matches,
      true
    );
    expect(overwrite.conflicts).toEqual([]);
    expect(overwrite.updatedParticipant).toMatchObject({
      nationalId: 'FED-1',
      chessResultsUid: 901,
    });
  });

  it('uses staged FIDE, national, chess-results, then exact-name precedence', async () => {
    await importRatingEntries(
      [
        {
          name: 'FIDE matched official spelling',
          fide_id: 111,
          rating: 2100,
        },
        {
          name: 'Alice Example',
          national_id: 'NAT-1',
          chess_results_uid: 55,
          rating: 1900,
        },
      ],
      'Precedence list'
    );
    const participant: TestParticipant = {
      id: 'p1',
      name: 'Alice Example',
      seed: 1,
      fideId: 111,
      nationalId: 'NAT-1',
      chessResultsUid: 55,
    };

    const [row] = await planParticipantsRatingRefresh([participant]);
    expect(row.matchKind).toBe('fideId');
    expect(row.matchedEntryName).toBe('FIDE matched official spelling');
  });

  it('marks distinct exact-name identities ambiguous instead of guessing', async () => {
    await importRatingEntries(
      [
        { name: 'Same Name', fide_id: 1, rating: 2000 },
        { name: 'Same Name', fide_id: 2, rating: 2100 },
      ],
      'Ambiguous list'
    );
    const [row] = await planParticipantsRatingRefresh([
      { id: 'p1', name: 'same   name', seed: 1 },
    ]);

    expect(row.status).toBe('ambiguous');
    expect(row.matchKind).toBe('exactIdentity');
    expect(row.candidateCount).toBe(2);
    expect(row.updatedParticipant).toBeUndefined();
  });

  it('deduplicates immutable versions of the same player while using the authoritative version', async () => {
    await importRatingEntries(
      [{ name: 'Alice Example', fide_id: 111, rating: 2000 }],
      'January'
    );
    await importRatingEntries(
      [{ name: 'Alice Example', fide_id: 111, rating: 2200 }],
      'February'
    );

    const [row] = await planParticipantsRatingRefresh([
      { id: 'p1', name: 'Alice Example', seed: 1, fideId: 111, rating: 2000 },
    ]);
    expect(row.status).toBe('updated');
    expect(row.candidateCount).toBe(1);
    expect(row.updatedParticipant).toMatchObject({ rating: 2200 });
  });

  it('sparse source rows do not erase local metadata', async () => {
    await importRatingEntries(
      [{ name: 'Alice Example', fide_id: 111, rating: 2200 }],
      'Sparse list'
    );
    const participant: TestParticipant = {
      id: 'p1',
      name: 'Alice Example',
      seed: 1,
      fideId: 111,
      rating: 2000,
      title: 'IM',
      federation: 'ENG',
      club: 'Local Club',
    };

    const [row] = await planParticipantsRatingRefresh([participant]);
    expect(row.updatedParticipant).toMatchObject({
      rating: 2200,
      title: 'IM',
      federation: 'ENG',
      club: 'Local Club',
    });
  });

  it('does not refresh tournament-specific pairing or rank administration', async () => {
    await importRatingEntries(
      [
        {
          name: 'Alice Example',
          fide_id: 111,
          rating: 2200,
          board_number: 9,
          team_number: 8,
          rank_correction: -2,
          additional_points: 3,
          pairing_order: 7,
          status: '-',
        },
      ],
      'TRF-like list'
    );
    const participant: TestParticipant = {
      id: 'p1',
      name: 'Alice Example',
      seed: 1,
      fideId: 111,
      rating: 2000,
      boardNumber: 1,
      teamNumber: 2,
      rankCorrection: 0,
      additionalPoints: 0.5,
      pairingOrder: 3,
      playerStatus: '+',
    };

    const [row] = await planParticipantsRatingRefresh([participant]);
    expect(row.changes.map((item) => item.field)).not.toEqual(
      expect.arrayContaining([
        'boardNumber',
        'teamNumber',
        'rankCorrection',
        'additionalPoints',
        'pairingOrder',
        'playerStatus',
      ])
    );
    expect(row.updatedParticipant).toMatchObject({
      boardNumber: 1,
      teamNumber: 2,
      rankCorrection: 0,
      additionalPoints: 0.5,
      pairingOrder: 3,
      playerStatus: '+',
    });
  });
});
