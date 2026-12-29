import { act, fireEvent, render, screen } from '@testing-library/react';
import { ProjectorPage } from '@/components/pages/projector/ProjectorPage';
import type { Tournament, Participant, Match, Group } from '@/types';

const tournament = (overrides: Partial<Tournament> = {}): Tournament => ({
  id: 't1',
  name: 'Winter Open',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 8,
  createdAt: 0,
  updatedAt: 0,
  city: 'Bern',
  ...overrides,
});

const participant = (id: string): Participant => ({
  id,
  tournamentId: 't1',
  name: `Player ${id}`,
  seed: 1,
});

const swissMatch = (
  id: string,
  round: number,
  p1: string | null,
  p2: string | null,
  overrides: Partial<Match> = {}
): Match => ({
  id,
  tournamentId: 't1',
  round,
  participant1Id: p1,
  participant2Id: p2,
  participant1Score: null,
  participant2Score: null,
  winnerId: null,
  status: 'scheduled',
  ...overrides,
});

let mockSearchParams: Record<string, string | null> = {};

const mockData = {
  tournaments: [] as Tournament[],
  participants: [] as Participant[],
  matches: [] as Match[],
  groups: [] as Group[],
  loading: false,
  refresh: jest.fn(),
  createTournament: jest.fn(),
  updateTournament: jest.fn(),
  deleteTournament: jest.fn(),
  createParticipant: jest.fn(),
  createParticipants: jest.fn(),
  updateParticipant: jest.fn(),
  deleteParticipant: jest.fn(),
  createMatch: jest.fn(),
  createMatches: jest.fn(),
  updateMatch: jest.fn(),
  deleteMatch: jest.fn(),
  createGroup: jest.fn(),
  updateGroup: jest.fn(),
  deleteGroup: jest.fn(),
  snapshots: [] as import('@/types').StandingSnapshot[],
  createSnapshot: jest.fn(),
  deleteSnapshot: jest.fn(),
  cloneTournament: jest.fn(),
};

jest.mock('@/providers/DataProvider', () => ({
  useData: () => mockData,
}));

jest.mock('next/navigation', () => ({
  useSearchParams: () => ({
    get: (key: string) => mockSearchParams[key] ?? null,
  }),
}));

const seed = (): void => {
  mockSearchParams = { id: 't1' };
  mockData.tournaments = [tournament()];
  mockData.participants = ['a', 'b', 'c', 'd'].map(participant);
  mockData.matches = [
    swissMatch('m1', 1, 'a', 'b', {
      table: 2,
      participant1Score: 1,
      participant2Score: 0,
      winnerId: 'a',
      status: 'completed',
    }),
    swissMatch('m2', 1, 'c', 'd', { table: 1 }),
    swissMatch('m3', 2, 'a', 'c', { table: 1 }),
    swissMatch('m4', 2, 'b', null, {
      table: 2,
      participant1Score: 1,
      participant2Score: 0,
      winnerId: 'b',
      status: 'walkover',
    }),
  ];
};

describe('ProjectorPage', () => {
  beforeEach(() => {
    jest.useRealTimers();
    mockData.groups = [];
    seed();
  });

  it('shows the not-found state for an unknown tournament', async () => {
    mockSearchParams = { id: 'missing' };
    render(<ProjectorPage />);
    expect(await screen.findByText('Tournament not found')).toBeInTheDocument();
  });

  it('renders the latest round pairings in table order with live results', async () => {
    render(<ProjectorPage />);
    expect(await screen.findByText('Winter Open')).toBeInTheDocument();
    expect(screen.getByText('Round 2 pairings')).toBeInTheDocument();
    expect(screen.getByText('Player a')).toBeInTheDocument();
    expect(screen.getByText('Player c')).toBeInTheDocument();
    // Walkover result renders as a numeric score.
    expect(screen.getByText('1 : 0')).toBeInTheDocument();
    // Scheduled board renders the em-dash placeholder.
    expect(screen.getByText('–')).toBeInTheDocument();
  });

  it('switches to live standings and back', async () => {
    render(<ProjectorPage />);
    fireEvent.click(await screen.findByText('Standings'));
    expect(await screen.findByText('Live standings')).toBeInTheDocument();
    fireEvent.click(screen.getByText('Pairings'));
    expect(await screen.findByText('Round 2 pairings')).toBeInTheDocument();
  });

  it('auto-rotates between pairings and standings on a timer', async () => {
    jest.useFakeTimers();
    render(<ProjectorPage />);
    fireEvent.click(await screen.findByText('Pairings'));
    fireEvent.click(screen.getByLabelText(/Rotate/i, { exact: false }));
    act(() => {
      jest.advanceTimersByTime(15_000);
    });
    expect(await screen.findByText('Live standings')).toBeInTheDocument();
    act(() => {
      jest.advanceTimersByTime(15_000);
    });
    expect(await screen.findByText('Round 2 pairings')).toBeInTheDocument();
  });

  it('requests fullscreen when the fullscreen button is clicked', async () => {
    const requestFullscreen = jest.fn().mockResolvedValue(undefined);
    Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', {
      configurable: true,
      value: requestFullscreen,
    });
    render(<ProjectorPage />);
    fireEvent.click(await screen.findByText('Fullscreen'));
    expect(requestFullscreen).toHaveBeenCalled();
  });

  it('shows an empty-state message when no pairings exist', async () => {
    mockData.matches = [];
    render(<ProjectorPage />);
    expect(
      await screen.findByText('No pairings published yet.')
    ).toBeInTheDocument();
    expect(screen.getByText('Round 0 pairings')).toBeInTheDocument();
  });
});
