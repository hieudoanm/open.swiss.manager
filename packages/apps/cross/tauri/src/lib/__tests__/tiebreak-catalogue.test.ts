import { swissStandingsConfigured } from '@/lib/swiss';
import type { Match, Participant, Tournament } from '@/types';

const makeTournament = (
  id: string,
  format: Tournament['format'],
  rounds: number,
  tiebreakers: Tournament['tiebreakers']
): Tournament => ({
  id,
  name: 'Tiebreak Catalogue Test',
  description: '',
  format,
  status: 'in-progress',
  maxParticipants: 16,
  rounds,
  tiebreakers,
  createdAt: 1,
  updatedAt: 1,
});

const player = (
  tournamentId: string,
  seed: number,
  rating = 2000
): Participant => ({
  id: `p${seed}`,
  tournamentId,
  name: `Player ${seed}`,
  seed,
  rating,
});

const game = (
  tournamentId: string,
  round: number,
  whiteSeed: number,
  blackSeed: number,
  whiteScore: number,
  blackScore: number
): Match => ({
  id: `r${round}-${whiteSeed}-${blackSeed}`,
  tournamentId,
  round,
  participant1Id: `p${whiteSeed}`,
  participant2Id: `p${blackSeed}`,
  participant1Score: whiteScore,
  participant2Score: blackScore,
  winnerId:
    whiteScore > blackScore
      ? `p${whiteSeed}`
      : blackScore > whiteScore
        ? `p${blackSeed}`
        : null,
  status: 'completed',
});

describe('extended tie-break catalogue through the desktop WASM path', () => {
  it('ranks a round-robin by Koya against participants at half the maximum', async () => {
    // A beat B, A/C drew, A beat D, B beat C, B/D drew, C beat D.
    // Scores: A=2.5 B=1.5 C=1.5 D=0.5. Koya: B=1.0, C=0.5.
    const tournament = makeTournament('rr', 'round-robin', 3, [
      'points',
      'koya',
    ]);
    const participants = [1, 2, 3, 4].map((seed) => player('rr', seed));
    const matches = [
      game('rr', 1, 1, 2, 1, 0),
      game('rr', 1, 3, 4, 1, 0),
      game('rr', 2, 1, 3, 0.5, 0.5),
      game('rr', 2, 2, 4, 0.5, 0.5),
      game('rr', 3, 2, 3, 1, 0),
      game('rr', 3, 1, 4, 1, 0),
    ];
    const standings = await swissStandingsConfigured(
      participants,
      matches,
      tournament.tiebreakers,
      undefined,
      false,
      tournament
    );
    expect(standings.map((row) => row.player.name)).toEqual([
      'Player 1',
      'Player 2',
      'Player 3',
      'Player 4',
    ]);
  });

  it('computes Fore Buchholz counterfactual final-round draws in Swiss', async () => {
    // Round 1: A beat C, B beat D. Round 2 (final): A beat B, C/D drew.
    // Buchholz(A) = 1.5; Fore Buchholz(A) = 2.0 because B's final-round
    // loss is counted as a draw.
    const tournament = makeTournament('swiss-fb', 'swiss', 2, [
      'points',
      'fore_buchholz',
    ]);
    const participants = [1, 2, 3, 4].map((seed) => player('swiss-fb', seed));
    const matches = [
      game('swiss-fb', 1, 1, 3, 1, 0),
      game('swiss-fb', 1, 2, 4, 1, 0),
      game('swiss-fb', 2, 1, 2, 1, 0),
      game('swiss-fb', 2, 3, 4, 0.5, 0.5),
    ];
    const standings = await swissStandingsConfigured(
      participants,
      matches,
      tournament.tiebreakers,
      undefined,
      false,
      tournament
    );
    const alpha = standings.find((row) => row.player.name === 'Player 1');
    expect(alpha?.tiebreak_values?.[1]).toBeCloseTo(2.0, 6);
  });

  it('computes performance-based tie-break values without errors', async () => {
    const tournament = makeTournament('swiss-perf', 'swiss', 2, [
      'points',
      'perfect_performance',
      'average_opponent_performance',
      'average_perfect_opponent_performance',
      'match_points',
    ]);
    const participants = [
      player('swiss-perf', 1, 2400),
      player('swiss-perf', 2, 2000),
      player('swiss-perf', 3, 2100),
      player('swiss-perf', 4, 2200),
    ];
    const matches = [
      game('swiss-perf', 1, 1, 2, 1, 0),
      game('swiss-perf', 1, 3, 4, 1, 0),
    ];
    const standings = await swissStandingsConfigured(
      participants,
      matches,
      tournament.tiebreakers,
      undefined,
      false,
      tournament
    );
    const winner = standings.find((row) => row.player.name === 'Player 1');
    expect(winner).toBeDefined();
    // PTP of a 1/1 score against 2000 exceeds the opponent's rating; the
    // opponent performance averages and match points are finite numbers.
    expect(winner?.tiebreak_values?.[1]).toBeGreaterThan(2000);
    expect(winner?.tiebreak_values?.[4]).toBeCloseTo(2.0, 6);
    expect(Number.isFinite(winner?.tiebreak_values?.[2])).toBe(true);
    expect(Number.isFinite(winner?.tiebreak_values?.[3])).toBe(true);
  });
});
