import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ReportsView } from '@/components/pages/tournament/ReportsView';
import { downloadFile } from '@/lib/export';
import type { Match, Participant, Tournament } from '@/types';

jest.mock('@/lib/export', () => ({
  downloadFile: jest.fn(),
}));

jest.mock('@/providers/DataProvider', () => ({
  useData: () => ({
    updateMatch: jest.fn(async (match: Match) => match),
    updateParticipant: jest.fn(async (participant: Participant) => participant),
    createParticipant: jest.fn(),
    createMatch: jest.fn(),
  }),
}));

const mockedDownload = downloadFile as jest.MockedFunction<typeof downloadFile>;

const tournament: Tournament = {
  id: 'scale-report-ui-tournament',
  name: 'Scale Report UI Championship',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 2000,
  rounds: 23,
  createdAt: 1,
  updatedAt: 1,
};

const participants: Participant[] = Array.from({ length: 2000 }, (_, index) => {
  const seed = index + 1;
  return {
    id: `p${seed}`,
    tournamentId: tournament.id,
    name: `Scale UI Player ${seed}`,
    seed,
    rating: 2600 - (seed % 1400),
    fideId: 200000 + seed,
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

describe('large tournament report UI scale', () => {
  beforeEach(() => {
    jest.clearAllMocks();
  });

  it('exports a 23-round/2,000-player report from the reports UI within a generous ceiling', async () => {
    render(
      <ReportsView
        tournament={tournament}
        participants={participants}
        matches={matches}
        groups={[]}
      />
    );

    const started = performance.now();
    fireEvent.click(screen.getByRole('button', { name: 'Export text' }));
    await waitFor(() => expect(mockedDownload).toHaveBeenCalledTimes(1), {
      timeout: 10000,
    });
    const exportMs = performance.now() - started;
    const [report, filename] = mockedDownload.mock.calls[0];

    expect(filename).toBe('scale-report-ui-championship-report.txt');
    expect(String(report)).toContain('Scale Report UI Championship');
    expect(String(report)).toContain('Scale UI Player');
    console.log(
      `[desktop-scale] report UI export players=2000 rounds=23 ms=${exportMs.toFixed(1)} bytes=${String(report).length}`
    );
    expect(exportMs).toBeLessThan(3000);
  }, 30000);
});
