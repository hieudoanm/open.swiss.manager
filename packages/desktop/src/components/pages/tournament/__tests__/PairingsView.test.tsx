import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { PairingsView } from '@/components/pages/tournament/PairingsView';
import { resyncAfterResult } from '@/lib/schedule';
import type { Match, Participant, Tournament } from '@/types';

jest.mock('@/lib/schedule', () => ({
  resyncAfterResult: jest.fn(async () => undefined),
}));

const mockData = {
  groups: [],
  updateMatch: jest.fn(async (m: Match) => m),
  refresh: jest.fn(async () => undefined),
};

jest.mock('@/providers/DataProvider', () => ({
  useData: () => mockData,
}));

const mockedResync = resyncAfterResult as jest.MockedFunction<
  typeof resyncAfterResult
>;

const tournament: Tournament = {
  id: 't1',
  name: 'Cup',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 8,
  createdAt: 1,
  updatedAt: 1,
};

const participants: Participant[] = [
  { id: 'p1', tournamentId: 't1', name: 'Alpha', seed: 1 },
  { id: 'p2', tournamentId: 't1', name: 'Beta', seed: 2 },
  { id: 'p3', tournamentId: 't1', name: 'Gamma', seed: 3 },
  { id: 'p4', tournamentId: 't1', name: 'Delta', seed: 4, active: false },
];

const match = (overrides: Partial<Match> = {}): Match => ({
  id: 'm1',
  tournamentId: 't1',
  round: 1,
  participant1Id: 'p1',
  participant2Id: 'p2',
  participant1Score: null,
  participant2Score: null,
  winnerId: null,
  status: 'scheduled',
  slotIndex: 0,
  ...overrides,
});

const renderView = (matches: Match[]) =>
  render(
    <PairingsView
      tournament={tournament}
      matches={matches}
      participants={participants}
    />
  );

describe('PairingsView', () => {
  beforeEach(() => {
    jest.clearAllMocks();
  });

  it('shows the empty state without matches', () => {
    renderView([]);
    expect(screen.getByText('No pairings yet')).toBeInTheDocument();
  });

  it('records a win and a draw result', async () => {
    const m1 = match();
    renderView([
      m1,
      match({
        id: 'm2',
        participant1Id: 'p3',
        participant2Id: null,
        slotIndex: 1,
      }),
    ]);

    fireEvent.click(screen.getAllByRole('button', { name: '1:0' })[0]);
    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({
          id: 'm1',
          participant1Score: 1,
          participant2Score: 0,
          winnerId: 'p1',
          status: 'completed',
        })
      )
    );
    expect(mockedResync).toHaveBeenCalled();
  });

  it('records a draw result', async () => {
    renderView([match()]);
    fireEvent.click(screen.getByRole('button', { name: '½:½' }));
    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({
          participant1Score: 0.5,
          participant2Score: 0.5,
          winnerId: null,
          status: 'completed',
        })
      )
    );
  });

  it('edits a pairing manually into a non-bye pairing', async () => {
    renderView([match()]);
    fireEvent.click(screen.getByTitle('Edit pairing'));

    const selects = screen.getAllByLabelText('Manual pairing');
    fireEvent.change(selects[1], { target: { value: 'p3' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({
          participant1Id: 'p1',
          participant2Id: 'p3',
          participant1Score: null,
          winnerId: null,
          status: 'scheduled',
          manual: true,
        })
      )
    );
  });

  it('edits a pairing manually into a bye', async () => {
    renderView([match()]);
    fireEvent.click(screen.getByTitle('Edit pairing'));

    const selects = screen.getAllByLabelText('Manual pairing');
    fireEvent.change(selects[1], { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({
          participant1Id: 'p1',
          participant2Id: null,
          participant1Score: 1,
          participant2Score: 0,
          winnerId: 'p1',
          status: 'completed',
          manual: true,
        })
      )
    );
  });

  it('cancels manual pairing editing', () => {
    renderView([match()]);
    fireEvent.click(screen.getByTitle('Edit pairing'));
    expect(screen.getAllByLabelText('Manual pairing')).toHaveLength(2);
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByLabelText('Manual pairing')).not.toBeInTheDocument();
    expect(mockData.updateMatch).not.toHaveBeenCalled();
  });

  it('swaps colors manually', async () => {
    renderView([match()]);
    fireEvent.click(screen.getByTitle('Swap colors'));
    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({
          participant1Id: 'p2',
          participant2Id: 'p1',
          status: 'scheduled',
          manual: true,
        })
      )
    );
  });

  it('records a walkover', async () => {
    renderView([match()]);
    fireEvent.click(screen.getAllByTitle(/Walkover/)[0]);
    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({ winnerId: 'p1', status: 'walkover' })
      )
    );
  });

  it('renders a completed match and resets it', async () => {
    renderView([
      match({
        participant1Score: 0.5,
        participant2Score: 0.5,
        status: 'completed',
      }),
    ]);
    expect(screen.getByText('0.5 : 0.5')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '↺' }));
    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({ status: 'scheduled', winnerId: null })
      )
    );
  });

  it('renders a completed bye', () => {
    renderView([
      match({
        participant2Id: null,
        participant1Score: 1,
        participant2Score: 0,
        winnerId: 'p1',
        status: 'completed',
      }),
    ]);
    expect(screen.getByText('BYE')).toBeInTheDocument();
  });

  it('switches rounds', () => {
    renderView([
      match({ id: 'r1', round: 1 }),
      match({ id: 'r2', round: 2, participant1Id: 'p3', participant2Id: 'p2' }),
    ]);
    expect(screen.getByText('Gamma')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '1' }));
    expect(screen.getByText('Alpha')).toBeInTheDocument();
  });
});
