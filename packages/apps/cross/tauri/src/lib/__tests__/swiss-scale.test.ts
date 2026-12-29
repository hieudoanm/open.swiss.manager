import {
  swissReport,
  swissStandingsConfigured,
  toWasmPlayers,
} from '@/lib/swiss';
import type { Match, Participant, Tournament } from '@/types';

const tournament: Tournament = {
  id: 'scale-report-tournament',
  name: 'Scale Report Championship',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 2000,
  rounds: 23,
  tiebreakers: [
    'buchholz',
    'buchholz_cut1',
    'sonneborn_berger',
    'progressive_score',
    'rating',
  ],
  createdAt: 1,
  updatedAt: 1,
};

const participants: Participant[] = Array.from({ length: 2000 }, (_, index) => {
  const seed = index + 1;
  return {
    id: `p${seed}`,
    tournamentId: tournament.id,
    name: `Scale Report Player ${seed}`,
    seed,
    rating: 2600 - (seed % 1400),
    fideId: 100000 + seed,
    federation: ['ENG', 'FRA', 'GER', 'AUT'][seed % 4],
  };
});

const matches: Match[] = [];
for (let round = 1; round <= 23; round += 1) {
  for (let board = 0; board < 1000; board += 1) {
    const whiteIndex = ((board * 2 + round) % 2000) + 1;
    const blackIndex = ((board * 2 + round + 1) % 2000) + 1;
    const outcome = (board + round) % 3;
    matches.push({
      id: `r${round}b${board}`,
      tournamentId: tournament.id,
      round,
      participant1Id: `p${whiteIndex}`,
      participant2Id: `p${blackIndex}`,
      participant1Score: outcome === 0 ? 1 : outcome === 1 ? 0.5 : 0,
      participant2Score: outcome === 0 ? 0 : outcome === 1 ? 0.5 : 1,
      winnerId:
        outcome === 0
          ? `p${whiteIndex}`
          : outcome === 2
            ? `p${blackIndex}`
            : null,
      status: 'completed',
      slotIndex: board,
    });
  }
}

describe('desktop WASM scale reports', () => {
  it('converts 23 rounds and computes configured standings within a generous ceiling', async () => {
    const started = performance.now();
    const standings = await swissStandingsConfigured(
      participants,
      matches,
      tournament.tiebreakers,
      undefined,
      false,
      tournament
    );
    const standingsMs = performance.now() - started;

    expect(standings).toHaveLength(2000);
    expect(standings[0].rank).toBe(1);
    console.log(
      `[desktop-scale] wasm standings players=2000 rounds=23 ms=${standingsMs.toFixed(1)}`
    );
    expect(standingsMs).toBeLessThan(3000);
  }, 60000);

  it('generates a full 2,000-player report through the desktop WASM path', async () => {
    const started = performance.now();
    const report = await swissReport(
      tournament,
      'swiss',
      participants,
      matches,
      'text'
    );
    const reportMs = performance.now() - started;

    expect(report).toContain('Scale Report Championship');
    expect(report).toContain('Scale Report Player');
    console.log(
      `[desktop-scale] wasm report players=2000 rounds=23 ms=${reportMs.toFixed(1)} bytes=${report.length}`
    );
    expect(reportMs).toBeLessThan(3000);
  }, 60000);

  it('serializes large result history without quadratic per-player array copying', () => {
    const started = performance.now();
    const players = toWasmPlayers(participants, matches);
    const conversionMs = performance.now() - started;

    expect(players).toHaveLength(2000);
    expect(players[0].games.length).toBeGreaterThan(0);
    expect(
      players.reduce((total, player) => total + player.games.length, 0)
    ).toBe(46000);
    console.log(
      `[desktop-scale] wasm conversion players=2000 games=46000 ms=${conversionMs.toFixed(1)}`
    );
    expect(conversionMs).toBeLessThan(1000);
  });
});
