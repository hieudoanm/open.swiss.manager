import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { PairingsView } from '@/components/pages/tournament/PairingsView';
import {
  previewSwissPairings,
  resyncAfterResult,
  syncSchedule,
  type SchedulePlan,
} from '@/lib/schedule';
import type { Match, Participant, Tournament } from '@/types';

jest.mock('@/lib/schedule', () => ({
  resyncAfterResult: jest.fn(async () => ({ created: 0, updated: 0 })),
  previewSwissPairings: jest.fn(),
  syncSchedule: jest.fn(async () => ({ created: 0, updated: 0 })),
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
const mockedPreview = previewSwissPairings as jest.MockedFunction<
  typeof previewSwissPairings
>;
const mockedSync = syncSchedule as jest.MockedFunction<typeof syncSchedule>;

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
    window.localStorage.clear();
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

  it('reviews and publishes the next exact Swiss round explicitly', async () => {
    window.localStorage.setItem(
      'swiss-manager-pairing-settings',
      JSON.stringify({ engine: 'bbp' })
    );
    const roundOne = [
      match({
        participant1Score: 1,
        participant2Score: 0,
        winnerId: 'p1',
        status: 'completed',
      }),
      match({
        id: 'm2',
        participant1Id: 'p3',
        participant2Id: null,
        participant1Score: 1,
        participant2Score: 0,
        winnerId: 'p3',
        status: 'completed',
        slotIndex: 1,
      }),
    ];
    const plan = { readOnlyPlan: true } as unknown as SchedulePlan;
    mockedPreview.mockResolvedValue({
      round: 2,
      rows: [
        {
          board: 1,
          whiteParticipantId: 'p1',
          blackParticipantId: 'p3',
          bye: false,
        },
      ],
      pairing: { requested: 'bbp', engine: 'bbp', exact: true },
      plan,
    });

    renderView(roundOne);
    fireEvent.click(
      await screen.findByRole('button', { name: 'Pair Next Round' })
    );

    expect(mockedPreview).toHaveBeenCalledWith(
      tournament,
      participants,
      roundOne,
      []
    );
    expect(await screen.findByTestId('pairing-preview')).toBeInTheDocument();
    expect(screen.getByText('Round 2 pairing preview')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Publish pairings' }));
    await waitFor(() =>
      expect(mockedSync).toHaveBeenCalledWith(
        tournament,
        participants,
        roundOne,
        [],
        plan
      )
    );
    expect(mockData.refresh).toHaveBeenCalled();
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

  it('assigns tables to unassigned matches in board order', async () => {
    mockData.updateMatch.mockClear();
    renderView([
      match({ id: 'm1', slotIndex: 0 }),
      match({ id: 'm2', slotIndex: 1, participant1Id: 'p3' }),
    ]);
    fireEvent.click(screen.getByRole('button', { name: 'Assign tables' }));
    await waitFor(() => expect(mockData.updateMatch).toHaveBeenCalledTimes(2));
    expect(mockData.updateMatch).toHaveBeenCalledWith(
      expect.objectContaining({ id: 'm1', table: 1 })
    );
    expect(mockData.updateMatch).toHaveBeenCalledWith(
      expect.objectContaining({ id: 'm2', table: 2 })
    );
  });

  it('skips occupied numbers when assigning tables', async () => {
    mockData.updateMatch.mockClear();
    renderView([
      match({ id: 'm1', slotIndex: 0, table: 1 }),
      match({ id: 'm2', slotIndex: 1, participant1Id: 'p3' }),
    ]);
    fireEvent.click(screen.getByRole('button', { name: 'Assign tables' }));
    await waitFor(() => expect(mockData.updateMatch).toHaveBeenCalledTimes(1));
    expect(mockData.updateMatch).toHaveBeenCalledWith(
      expect.objectContaining({ id: 'm2', table: 2 })
    );
  });

  it('edits a table number inline', async () => {
    mockData.updateMatch.mockClear();
    renderView([match({ id: 'm1' })]);
    const input = screen.getByLabelText('Table');
    fireEvent.change(input, { target: { value: '7' } });
    fireEvent.blur(input);
    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({ id: 'm1', table: 7 })
      )
    );
  });

  it('clears a table assignment when the input is emptied', async () => {
    mockData.updateMatch.mockClear();
    renderView([match({ id: 'm1', table: 3 })]);
    const input = screen.getByLabelText('Table');
    fireEvent.change(input, { target: { value: '' } });
    fireEvent.blur(input);
    await waitFor(() => expect(mockData.updateMatch).toHaveBeenCalled());
    const updated = mockData.updateMatch.mock.calls[0][0] as Match;
    expect(updated.table).toBeUndefined();
  });

  it('rejects non-positive table numbers', async () => {
    mockData.updateMatch.mockClear();
    renderView([match({ id: 'm1' })]);
    const input = screen.getByLabelText('Table');
    fireEvent.change(input, { target: { value: '0' } });
    fireEvent.blur(input);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(mockData.updateMatch).not.toHaveBeenCalled();
  });

  it('warns about duplicate venue tables in the active round', () => {
    renderView([
      match({ id: 'm1', table: 1 }),
      match({ id: 'm2', table: 1, participant1Id: 'p3' }),
    ]);
    expect(screen.getByTestId('venue-conflict-warning')).toBeInTheDocument();
  });

  describe('keyboard-first result entry', () => {
    const boards = (): Match[] => [
      match(),
      match({
        id: 'm2',
        participant1Id: 'p3',
        participant2Id: 'p1',
        slotIndex: 1,
      }),
    ];

    it('enters a white win with the 1 key', async () => {
      renderView(boards());
      fireEvent.keyDown(window, { key: '1' });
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
    });

    it('enters a black win with the 0 key', async () => {
      renderView(boards());
      fireEvent.keyDown(window, { key: '0' });
      await waitFor(() =>
        expect(mockData.updateMatch).toHaveBeenCalledWith(
          expect.objectContaining({
            id: 'm1',
            participant1Score: 0,
            participant2Score: 1,
            winnerId: 'p2',
          })
        )
      );
    });

    it('enters a draw with the 5 and d keys', async () => {
      renderView(boards());
      fireEvent.keyDown(window, { key: '5' });
      await waitFor(() =>
        expect(mockData.updateMatch).toHaveBeenCalledWith(
          expect.objectContaining({
            participant1Score: 0.5,
            participant2Score: 0.5,
          })
        )
      );
      mockData.updateMatch.mockClear();
      fireEvent.keyDown(window, { key: 'd' });
      await waitFor(() => expect(mockData.updateMatch).toHaveBeenCalled());
    });

    it('ignores unrelated keys', async () => {
      renderView(boards());
      fireEvent.keyDown(window, { key: 'x' });
      await new Promise((resolve) => setTimeout(resolve, 50));
      expect(mockData.updateMatch).not.toHaveBeenCalled();
    });

    it('moves the active board with arrow keys before entering', async () => {
      renderView(boards());
      fireEvent.keyDown(window, { key: 'ArrowDown' });
      fireEvent.keyDown(window, { key: '1' });
      await waitFor(() =>
        expect(mockData.updateMatch).toHaveBeenCalledWith(
          expect.objectContaining({ id: 'm2' })
        )
      );
    });

    it('wraps arrow navigation at the list ends', async () => {
      renderView(boards());
      fireEvent.keyDown(window, { key: 'ArrowUp' });
      fireEvent.keyDown(window, { key: '1' });
      await waitFor(() =>
        expect(mockData.updateMatch).toHaveBeenCalledWith(
          expect.objectContaining({ id: 'm2' })
        )
      );
    });

    it('ignores keys pressed while typing in an input', async () => {
      renderView(boards());
      const input = document.createElement('input');
      document.body.appendChild(input);
      fireEvent.keyDown(input, { key: '1' });
      await new Promise((resolve) => setTimeout(resolve, 50));
      expect(mockData.updateMatch).not.toHaveBeenCalled();
      input.remove();
    });

    it('renders ratings beside player names', () => {
      renderView([
        match(),
        match({
          id: 'm2',
          participant1Id: 'p3',
          participant2Id: 'p1',
          slotIndex: 1,
        }),
      ]);
      // participants fixture has no ratings; render with ratings via props
      const rated: Participant[] = participants.map((p, i) => ({
        ...p,
        rating: 2400 + i,
      }));
      render(
        <PairingsView
          tournament={tournament}
          matches={[match({ id: 'm9' })]}
          participants={rated}
        />
      );
      expect(screen.getAllByText('2400').length).toBeGreaterThanOrEqual(1);
    });
  });
});
