import { clearAll } from '@/lib/db';
import {
  importRatingEntries,
  refreshParticipantsFromRatingLibrary,
} from '@/lib/rating-library';

interface ScaleParticipant {
  name: string;
  fideId: number;
  seed: number;
  rating?: number;
  federation?: string;
  club?: string;
}

describe('large tournament rating-library refresh scale', () => {
  beforeEach(async () => {
    await clearAll();
  });

  it('refreshes 2,000 participants through indexed lookups and batched writes', async () => {
    const size = 2000;
    await importRatingEntries(
      Array.from({ length: size }, (_, index) => {
        const id = index + 1;
        return {
          name: `Refresh Player ${id}`,
          fide_id: id,
          rating: 1400 + (id % 1200),
          federation: ['ENG', 'FRA', 'GER', 'AUT'][id % 4],
        };
      }),
      'Scale ratings'
    );
    const participants: ScaleParticipant[] = Array.from(
      { length: size },
      (_, index) => {
        const id = index + 1;
        return {
          name: `Refresh Player ${id}`,
          fideId: id,
          seed: id,
          club: 'Club metadata is preserved',
        };
      }
    );
    const batches: ScaleParticipant[][] = [];
    let singleWrites = 0;

    const started = performance.now();
    const updated = await refreshParticipantsFromRatingLibrary(
      participants,
      async () => {
        singleWrites += 1;
      },
      {
        updateParticipants: async (rows) => {
          batches.push(rows.map((row) => ({ ...row })));
        },
      }
    );
    const refreshMs = performance.now() - started;

    expect(updated).toBe(size);
    expect(singleWrites).toBe(0);
    expect(batches).toHaveLength(size / 100);
    expect(batches.flat()).toHaveLength(size);
    expect(batches[0][0]).toMatchObject({
      rating: 1401,
      club: 'Club metadata is preserved',
      seed: 1,
    });
    console.log(
      `[desktop-scale] rating refresh participants=${size} refreshMs=${refreshMs.toFixed(1)} batches=${batches.length}`
    );
    // Generous regression ceiling; the measured value is logged above.
    expect(refreshMs).toBeLessThan(3000);
  }, 60000);
});
