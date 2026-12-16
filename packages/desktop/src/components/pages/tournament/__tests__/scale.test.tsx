import { render, screen } from '@testing-library/react';
import { PairingsView } from '@/components/pages/tournament/PairingsView';
import { ParticipantsView } from '@/components/pages/tournament/ParticipantsView';
import type { Match, Participant, Tournament } from '@/types';

jest.mock('@/lib/schedule', () => ({
  resyncAfterResult: jest.fn(async () => undefined),
}));

jest.mock('@/lib/import', () => ({
  importParticipantsFromCSV: jest.fn(),
  readFileAsText: jest.fn(),
}));

jest.mock('@/lib/swiss', () => ({
  swissImportPlayers: jest.fn(),
}));

const mockData = {
  groups: [],
  updateMatch: jest.fn(async (match: Match) => match),
  refresh: jest.fn(async () => undefined),
  createTournament: jest.fn(),
  createParticipant: jest.fn(),
  createParticipants: jest.fn(),
  updateParticipant: jest.fn(),
  updateParticipants: jest.fn(),
  deleteParticipant: jest.fn(),
};

jest.mock('@/providers/DataProvider', () => ({
  useData: () => mockData,
}));

const tournament: Tournament = {
  id: 'scale-tournament',
  name: 'Scale Championship',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 2000,
  createdAt: 1,
  updatedAt: 1,
};

const largeParticipants = (count = 2000): Participant[] =>
  Array.from({ length: count }, (_, index) => {
    const seed = index + 1;
    return {
      id: `p${seed}`,
      tournamentId: tournament.id,
      name: `Scale Player ${seed}`,
      seed,
      rating: 2600 - (seed % 1400),
    };
  });

const roundOneMatches = (participants: Participant[]): Match[] =>
  Array.from({ length: participants.length / 2 }, (_, index) => {
    const white = index + 1;
    const black = index + 1 + participants.length / 2;
    return {
      id: `m${index + 1}`,
      tournamentId: tournament.id,
      round: 1,
      participant1Id: `p${white}`,
      participant2Id: `p${black}`,
      participant1Score: index % 3 === 0 ? 1 : index % 3 === 1 ? 0.5 : 0,
      participant2Score: index % 3 === 0 ? 0 : index % 3 === 1 ? 0.5 : 1,
      winnerId:
        index % 3 === 0 ? `p${white}` : index % 3 === 2 ? `p${black}` : null,
      status: 'completed',
      slotIndex: index,
    };
  });

describe('large tournament desktop rendering scale', () => {
  it('renders a 2,000-participant list within a generous regression ceiling', () => {
    const participants = largeParticipants();
    const started = performance.now();
    render(
      <ParticipantsView tournament={tournament} participants={participants} />
    );
    const renderMs = performance.now() - started;

    expect(screen.getByText('Scale Player 1')).toBeInTheDocument();
    expect(screen.getByText('Scale Player 2000')).toBeInTheDocument();
    console.log(`[desktop-scale] participants renderMs=${renderMs.toFixed(1)}`);
    expect(renderMs).toBeLessThan(3000);
  }, 30000);

  it('renders a 1,000-board pairing/result round within a generous regression ceiling', () => {
    const participants = largeParticipants();
    const matches = roundOneMatches(participants);
    const started = performance.now();
    render(
      <PairingsView
        tournament={tournament}
        participants={participants}
        matches={matches}
      />
    );
    const renderMs = performance.now() - started;

    expect(screen.getByText('Scale Player 1')).toBeInTheDocument();
    expect(screen.getByText('Scale Player 2000')).toBeInTheDocument();
    console.log(`[desktop-scale] pairings renderMs=${renderMs.toFixed(1)}`);
    expect(renderMs).toBeLessThan(3000);
  }, 30000);
});
