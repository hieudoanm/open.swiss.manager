import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ParticipantsView } from '@/components/pages/tournament/ParticipantsView';
import type { Tournament, Participant, Match, Group } from '@/types';
import { clearAll } from '@/lib/db';
import {
  bestRatingEntryForIdentity,
  importRatingEntries,
} from '@/lib/rating-library';

jest.mock('@/lib/import', () => ({
  importParticipantsFromCSV: jest.fn(),
  readFileAsText: jest.fn(),
}));

jest.mock('@/lib/swiss', () => ({
  swissImportPlayers: jest.fn(),
  swissValidateTeamRoster: jest.fn(() => Promise.resolve([])),
}));

import { importParticipantsFromCSV, readFileAsText } from '@/lib/import';
import { swissImportPlayers } from '@/lib/swiss';

const mockedImportParticipantsFromCSV =
  importParticipantsFromCSV as jest.MockedFunction<
    typeof importParticipantsFromCSV
  >;
const mockedReadFileAsText = readFileAsText as jest.MockedFunction<
  typeof readFileAsText
>;
const mockedSwissImportPlayers = swissImportPlayers as jest.MockedFunction<
  typeof swissImportPlayers
>;

let mockPathname = '/';
let mockSearchParams: Record<string, string | null> = {};

const tournament = (overrides: Partial<Tournament> = {}): Tournament => ({
  id: 't1',
  name: 'Cup',
  description: '',
  format: 'single-elimination',
  status: 'draft',
  maxParticipants: 8,
  createdAt: 100,
  updatedAt: 100,
  ...overrides,
});

const participant = (id: string, name?: string): Participant => ({
  id,
  tournamentId: 't1',
  name: name ?? `Player ${id}`,
  seed: 1,
});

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
  updateParticipants: jest.fn(),
  deleteParticipant: jest.fn(),
  createMatch: jest.fn(),
  createMatches: jest.fn(),
  updateMatch: jest.fn(),
  deleteMatch: jest.fn(),
  createGroup: jest.fn(),
  updateGroup: jest.fn(),
  deleteGroup: jest.fn(),
};

jest.mock('@/providers/DataProvider', () => ({
  useData: () => mockData,
}));

jest.mock('next/navigation', () => ({
  usePathname: () => mockPathname,
  useSearchParams: () => ({
    get: (key: string) => mockSearchParams[key] ?? null,
  }),
}));

beforeEach(async () => {
  await clearAll();
  mockPathname = '/';
  mockSearchParams = { id: 't1' };
  mockData.tournaments = [tournament()];
  mockData.participants = [
    participant('p1', 'Alpha'),
    participant('p2', 'Beta'),
  ];
  mockData.matches = [];
  mockData.groups = [];
  mockData.loading = false;
  Object.values(mockData).forEach((mock) => {
    if (typeof mock === 'function') (mock as jest.Mock).mockClear();
  });
});

describe('ParticipantsView', () => {
  it('adds a participant when pressing Enter', async () => {
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.change(screen.getByPlaceholderText('Participant name'), {
      target: { value: 'Charlie' },
    });
    fireEvent.keyDown(screen.getByPlaceholderText('Participant name'), {
      key: 'Enter',
    });
    await waitFor(() =>
      expect(mockData.createParticipant).toHaveBeenCalledWith({
        tournamentId: 't1',
        name: 'Charlie',
        seed: 3,
      })
    );
  });

  it('imports participants from a CSV file', async () => {
    mockedReadFileAsText.mockResolvedValue('name,seed\n');
    mockedImportParticipantsFromCSV.mockReturnValue([
      { name: 'Ivy', seed: 7, rating: 1000 },
    ]);
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Import CSV' }));
    fireEvent.change(screen.getByLabelText('Import participants CSV'), {
      target: { files: [new File([''], 'p.csv', { type: 'text/csv' })] },
    });
    await waitFor(() =>
      expect(mockData.createParticipants).toHaveBeenCalledWith([
        {
          tournamentId: 't1',
          name: 'Ivy',
          seed: 7,
          rating: 1000,
        },
      ])
    );
  });

  it('does nothing when a CSV file change has no file', async () => {
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.change(screen.getByLabelText('Import participants CSV'), {
      target: { files: [] },
    });
    await waitFor(() =>
      expect(mockData.createParticipants).not.toHaveBeenCalled()
    );
  });

  it('withdraws and re-enters a participant', async () => {
    const matches: Match[] = [
      {
        id: 'm1',
        tournamentId: 't1',
        round: 2,
        participant1Id: 'p1',
        participant2Id: 'p2',
        participant1Score: null,
        participant2Score: null,
        winnerId: null,
        status: 'scheduled',
      },
    ];
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
        matches={matches}
      />
    );
    fireEvent.click(screen.getAllByRole('button', { name: 'Withdraw' })[0]);
    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith({
        ...mockData.participants[0],
        active: false,
        withdrawnRound: 2,
      })
    );
  });

  it('preserves the earliest missed round when a re-entered participant withdraws again', async () => {
    const reentered = {
      ...participant('p1', 'Alpha'),
      active: true,
      withdrawnRound: 2,
    };
    const matches: Match[] = [
      {
        id: 'm4',
        tournamentId: 't1',
        round: 4,
        participant1Id: 'p1',
        participant2Id: 'p2',
        participant1Score: null,
        participant2Score: null,
        winnerId: null,
        status: 'scheduled',
      },
    ];
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={[reentered]}
        matches={matches}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Withdraw' }));
    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith({
        ...reentered,
        active: false,
        withdrawnRound: 2,
      })
    );
  });

  it('re-enters a withdrawn participant', async () => {
    const withdrawn = {
      ...participant('p1', 'Alpha'),
      active: false,
      withdrawnRound: 2,
    };
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={[withdrawn]}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Re-enter' }));
    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith({
        ...withdrawn,
        active: true,
        withdrawnRound: 2,
      })
    );
  });

  it('imports a FIDE/XML/TRF rating list with player metadata', async () => {
    mockedReadFileAsText.mockResolvedValue('<players />');
    mockedSwissImportPlayers.mockResolvedValue([
      {
        name: 'Ivy',
        seed: 7,
        rating: 2100,
        title: 'FM',
        fide_id: 123456,
        federation: 'AUT',
        sex: 'f',
        birth_date: '1990/01/01',
        club: 'Wien',
      },
    ]);
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Import rating list' }));
    fireEvent.change(screen.getByLabelText('Import rating list'), {
      target: { files: [new File([''], 'players.xml', { type: 'text/xml' })] },
    });
    await waitFor(() =>
      expect(mockData.createParticipants).toHaveBeenCalledWith([
        {
          tournamentId: 't1',
          name: 'Ivy',
          seed: 7,
          rating: 2100,
          title: 'FM',
          fideId: 123456,
          federation: 'AUT',
          sex: 'f',
          birthDate: '1990/01/01',
          club: 'Wien',
        },
      ])
    );
  });

  it('merges chess-results.com Uids into existing players by seed or reversed name', async () => {
    const existing = { ...participant('p1', 'Ceschia Ivano'), seed: 2 };
    mockData.participants = [existing];
    mockedReadFileAsText.mockResolvedValue('<Alphabetic />');
    mockedSwissImportPlayers.mockResolvedValue([
      {
        name: 'Ivano Ceschia',
        seed: 2,
        chess_results_uid: 21,
      },
    ]);
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.change(screen.getByLabelText('Import rating list'), {
      target: {
        files: [new File([''], 'alphabetic.xml', { type: 'text/xml' })],
      },
    });

    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith(
        expect.objectContaining({
          id: 'p1',
          seed: 2,
          chessResultsUid: 21,
        })
      )
    );
    expect(mockData.createParticipants).not.toHaveBeenCalled();
  });

  it('does not create players for an empty rating list import', async () => {
    mockedReadFileAsText.mockResolvedValue('name,rating\n');
    mockedSwissImportPlayers.mockResolvedValue([]);
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.change(screen.getByLabelText('Import rating list'), {
      target: { files: [new File([''], 'players.csv', { type: 'text/csv' })] },
    });
    await waitFor(() => expect(mockedSwissImportPlayers).toHaveBeenCalled());
    expect(mockData.createParticipants).not.toHaveBeenCalled();
  });

  it('batch adds participants', async () => {
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Batch Add' }));
    fireEvent.change(screen.getByPlaceholderText('One name per line'), {
      target: { value: 'Charlie\nDana' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add All' }));
    await waitFor(() =>
      expect(mockData.createParticipants).toHaveBeenCalledWith([
        { tournamentId: 't1', name: 'Charlie', seed: 3 },
        { tournamentId: 't1', name: 'Dana', seed: 4 },
      ])
    );
  });

  it('searches the indexed rating library and applies a result', async () => {
    await importRatingEntries(
      [
        {
          name: 'Ivy Smith',
          fide_id: 123,
          rating: 2100,
          federation: 'ENG',
          club: 'North Club',
        },
      ],
      'March'
    );
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Rating library' }));
    fireEvent.change(
      screen.getByPlaceholderText('Search name, ID, federation, club…'),
      { target: { value: 'smith' } }
    );

    expect(await screen.findByText('Ivy Smith')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Use' }));
    await waitFor(() =>
      expect(mockData.createParticipant).toHaveBeenCalledWith(
        expect.objectContaining({
          tournamentId: 't1',
          name: 'Ivy Smith',
          rating: 2100,
          fideId: 123,
          seed: 3,
        })
      )
    );
  });

  it('reorders rating-list precedence from the library UI', async () => {
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2000 }],
      'January'
    );
    await importRatingEntries(
      [{ name: 'Alice', fide_id: 123, rating: 2200 }],
      'February'
    );
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Rating library' }));

    const februaryRow = (await screen.findByText(/February/)).closest('div');
    expect(februaryRow).not.toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Move February down' }));
    await waitFor(() =>
      expect(
        bestRatingEntryForIdentity({ fideId: 123 })
      ).resolves.toMatchObject({ listName: 'January', rating: 2000 })
    );
  });

  it('refreshes participants from the rating library through the UI', async () => {
    await importRatingEntries(
      [{ name: 'Alpha', fide_id: 123, rating: 2200 }],
      'February'
    );
    const existing = {
      ...participant('p1', 'Alpha'),
      fideId: 123,
      rating: 2000,
      club: 'Current Club',
    };
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={[existing]}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Rating library' }));
    const refreshButton = await screen.findByRole('button', {
      name: 'Update players from library',
    });
    await waitFor(() => expect(refreshButton).not.toBeDisabled());
    fireEvent.click(refreshButton);

    expect(
      await screen.findByText('Rating refresh preview')
    ).toBeInTheDocument();
    expect(screen.getByText('rating: 2000 → 2200')).toBeInTheDocument();
    expect(mockData.updateParticipants).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Apply 1 updates' }));

    await waitFor(() =>
      expect(mockData.updateParticipants).toHaveBeenCalledWith([
        expect.objectContaining({
          id: 'p1',
          rating: 2200,
          club: 'Current Club',
        }),
      ])
    );
    expect(mockData.updateParticipant).not.toHaveBeenCalledWith(
      expect.objectContaining({ id: 'p1', rating: 2200 })
    );
  });

  it('reviews identifier conflicts before optionally overwriting them', async () => {
    await importRatingEntries(
      [
        {
          name: 'Alpha',
          fide_id: 123,
          national_id: 'FED-1',
          chess_results_uid: 77,
          rating: 2200,
        },
      ],
      'February'
    );
    const existing = {
      ...participant('p1', 'Alpha'),
      fideId: 123,
      nationalId: 'LOCAL-1',
      chessResultsUid: 76,
      rating: 2200,
    };
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={[existing]}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Rating library' }));
    const refreshButton = await screen.findByRole('button', {
      name: 'Update players from library',
    });
    await waitFor(() => expect(refreshButton).not.toBeDisabled());
    fireEvent.click(refreshButton);

    expect(
      await screen.findByText('Rating refresh preview')
    ).toBeInTheDocument();
    expect(
      screen.getAllByText(/identifier preserved/).length
    ).toBeGreaterThanOrEqual(2);
    fireEvent.click(
      screen.getByRole('checkbox', {
        name: 'Replace conflicting identifiers after review',
      })
    );
    await waitFor(() =>
      expect(screen.queryAllByText(/identifier preserved/)).toHaveLength(0)
    );
    fireEvent.click(screen.getByRole('button', { name: 'Apply 1 updates' }));

    await waitFor(() =>
      expect(mockData.updateParticipants).toHaveBeenCalledWith([
        expect.objectContaining({
          id: 'p1',
          nationalId: 'FED-1',
          chessResultsUid: 77,
        }),
      ])
    );
  });

  it('splits participants into contiguous section tournaments', async () => {
    mockData.createTournament
      .mockResolvedValueOnce({ ...tournament(), id: 'section-a' })
      .mockResolvedValueOnce({ ...tournament(), id: 'section-b' });
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.click(
      screen.getByRole('button', { name: 'Split into sections' })
    );
    fireEvent.click(screen.getByRole('button', { name: 'Create sections' }));

    await waitFor(() =>
      expect(mockData.createTournament).toHaveBeenCalledTimes(2)
    );
    expect(mockData.createTournament).toHaveBeenCalledWith(
      expect.objectContaining({ name: 'Cup — A', status: 'draft' })
    );
    expect(mockData.createParticipants).toHaveBeenCalledWith([
      expect.objectContaining({
        tournamentId: 'section-a',
        name: 'Alpha',
        seed: 1,
      }),
    ]);
    expect(mockData.createParticipants).toHaveBeenCalledWith([
      expect.objectContaining({
        tournamentId: 'section-b',
        name: 'Beta',
        seed: 1,
      }),
    ]);
  });

  it('edits chess and national rating metadata', async () => {
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={mockData.participants}
      />
    );
    fireEvent.click(screen.getAllByRole('button', { name: 'Edit' })[0]);
    fireEvent.change(screen.getByLabelText('National ID'), {
      target: { value: '123456A' },
    });
    fireEvent.change(screen.getByLabelText('chess-results Uid'), {
      target: { value: '21' },
    });
    fireEvent.change(screen.getByLabelText('Birth date'), {
      target: { value: '1990/01/01' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith(
        expect.objectContaining({
          id: 'p1',
          nationalId: '123456A',
          chessResultsUid: 21,
          birthDate: '1990/01/01',
        })
      )
    );
  });

  it('edits a team roster in board order', async () => {
    const teamTournament = tournament({ format: 'team-swiss', boardCount: 4 });
    render(
      <ParticipantsView
        tournament={teamTournament}
        participants={mockData.participants}
      />
    );
    fireEvent.click(screen.getAllByRole('button', { name: 'Roster' })[0]);
    for (const name of ['Anna', 'Boris', 'Carla', 'David']) {
      fireEvent.click(
        screen.getByRole('button', { name: 'Add roster player' })
      );
    }
    ['Anna', 'Boris', 'Carla', 'David'].forEach((name, index) => {
      fireEvent.change(screen.getByLabelText(`Player ${index + 1}`), {
        target: { value: name },
      });
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith(
        expect.objectContaining({
          ...mockData.participants[0],
          roster: ['Anna', 'Boris', 'Carla', 'David'],
          rosterPlayers: [
            expect.objectContaining({ name: 'Anna', boardNumber: 1 }),
            expect.objectContaining({ name: 'Boris', boardNumber: 2 }),
            expect.objectContaining({ name: 'Carla', boardNumber: 3 }),
            expect.objectContaining({ name: 'David', boardNumber: 4 }),
          ],
        })
      )
    );
  });

  it('saves complete participant administration metadata and infers age category', async () => {
    const agedTournament = tournament({
      cutoffDate: '2026-01-01',
      ageGroups: ['U12', 'U20'],
    });
    render(
      <ParticipantsView
        tournament={agedTournament}
        participants={[participant('p1', 'Alpha')]}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    const changes: Array<[string, string]> = [
      ['Participant name', 'Alpha Junior'],
      ['Rating', '2100'],
      ['Title', 'FM'],
      ['FIDE ID', '123456'],
      ['Federation', 'AUT'],
      ['Birth date', '2010-06-01'],
      ['Club', 'Wien'],
      ['National ID', 'NAT1'],
      ['chess-results Uid', '99'],
      ['Family name', 'Junior'],
      ['Given name', 'Alpha'],
      ['Short name', 'Junior A'],
      ['National rating', '2050'],
      ['K-factor', '20'],
      ['Club number', 'C10'],
      ['Club name', 'Wien Club'],
      ['Board number', '2'],
      ['Team number', '3'],
      ['Rank correction', '1'],
      ['Additional points', '0.5'],
      ['Pairing order', '7'],
      ['Player status', 'active'],
      ['Data source', 'manual'],
    ];
    for (const [label, value] of changes) {
      fireEvent.change(screen.getByLabelText(label), { target: { value } });
    }
    fireEvent.change(screen.getByLabelText('Sex'), { target: { value: 'w' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith(
        expect.objectContaining({
          id: 'p1',
          name: 'Alpha Junior',
          rating: 2100,
          title: 'FM',
          fideId: 123456,
          federation: 'AUT',
          sex: 'w',
          birthDate: '2010-06-01',
          club: 'Wien',
          nationalId: 'NAT1',
          chessResultsUid: 99,
          familyName: 'Junior',
          givenName: 'Alpha',
          shortName: 'Junior A',
          nationalRating: 2050,
          kFactor: 20,
          playerType: 'U20',
          clubNumber: 'C10',
          clubName: 'Wien Club',
          boardNumber: 2,
          teamNumber: 3,
          rankCorrection: 1,
          additionalPoints: 0.5,
          pairingOrder: 7,
          playerStatus: 'active',
          source: 'manual',
        })
      )
    );
  });

  it('keeps a manually entered player category instead of inferring one', async () => {
    const agedTournament = tournament({
      cutoffDate: '2026-01-01',
      ageGroups: ['U12', 'U20'],
    });
    render(
      <ParticipantsView
        tournament={agedTournament}
        participants={[participant('p1', 'Alpha')]}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    fireEvent.change(screen.getByLabelText('Birth date'), {
      target: { value: '2010-01-01' },
    });
    fireEvent.change(screen.getByLabelText('Player type/category'), {
      target: { value: 'Manual' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith(
        expect.objectContaining({ playerType: 'Manual' })
      )
    );
  });

  it('splits participants into snake-balanced sections', async () => {
    const seeded = [1, 2, 3, 4].map((seed) => ({
      ...participant(`p${seed}`, `P${seed}`),
      seed,
    }));
    mockData.participants = seeded;
    mockData.createTournament
      .mockResolvedValueOnce({ ...tournament(), id: 'snake-a' })
      .mockResolvedValueOnce({ ...tournament(), id: 'snake-b' });
    render(
      <ParticipantsView
        tournament={mockData.tournaments[0]}
        participants={seeded}
      />
    );
    fireEvent.click(
      screen.getByRole('button', { name: 'Split into sections' })
    );
    fireEvent.change(screen.getByLabelText('Distribution'), {
      target: { value: 'snake' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create sections' }));

    await waitFor(() =>
      expect(mockData.createTournament).toHaveBeenCalledTimes(2)
    );
    expect(mockData.createParticipants).toHaveBeenNthCalledWith(1, [
      expect.objectContaining({ tournamentId: 'snake-a', name: 'P1' }),
      expect.objectContaining({ tournamentId: 'snake-a', name: 'P4' }),
    ]);
    expect(mockData.createParticipants).toHaveBeenNthCalledWith(2, [
      expect.objectContaining({ tournamentId: 'snake-b', name: 'P2' }),
      expect.objectContaining({ tournamentId: 'snake-b', name: 'P3' }),
    ]);
  });
});
