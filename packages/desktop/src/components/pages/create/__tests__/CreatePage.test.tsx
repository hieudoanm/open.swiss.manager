import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { CreatePage } from '@/components/pages/create/CreatePage';
import type { Tournament, Participant, Match, Group } from '@/types';

let mockPathname = '/';
let mockSearchParams: Record<string, string | null> = {};
const mockRouter = { push: jest.fn(), back: jest.fn() };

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
  DataProvider: ({ children }: { children: ReactNode }) => <>{children}</>,
}));

jest.mock('next/navigation', () => ({
  usePathname: () => mockPathname,
  useSearchParams: () => ({
    get: (key: string) => mockSearchParams[key] ?? null,
  }),
  useRouter: () => mockRouter,
}));

const adminControl = (label: string): HTMLElement => {
  const container = screen.getByText(label).closest('div');
  const control = container?.querySelector(
    label === 'Prizes'
      ? 'textarea'
      : label === 'Prize redistribution'
        ? 'select'
        : 'input, select, textarea'
  );
  if (!control) throw new Error(`No control found for ${label}`);
  return control as HTMLElement;
};

describe('CreatePage', () => {
  beforeEach(() => {
    mockRouter.push.mockClear();
    mockRouter.back.mockClear();
    mockData.createTournament.mockClear();
  });

  it('creates a tournament with the selected options', async () => {
    const { container } = render(<CreatePage />);
    fireEvent.change(screen.getByPlaceholderText('Tournament name'), {
      target: { value: 'Summer Cup' },
    });
    fireEvent.change(screen.getByPlaceholderText('Optional description'), {
      target: { value: 'Big event' },
    });
    fireEvent.click(screen.getByText('Double Elimination'));
    fireEvent.click(screen.getByRole('button', { name: '32' }));
    const dateInput = container.querySelector(
      'input[type="date"]'
    ) as HTMLInputElement;
    fireEvent.change(dateInput, {
      target: { value: '2025-06-01' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));

    await waitFor(() =>
      expect(mockData.createTournament).toHaveBeenCalledWith(
        expect.objectContaining({
          name: 'Summer Cup',
          description: 'Big event',
          format: 'double-elimination',
          status: 'draft',
          maxParticipants: 32,
          startDate: new Date('2025-06-01').getTime(),
          endDate: undefined,
          city: undefined,
          federation: undefined,
          chiefArbiter: undefined,
          deputyArbiter: undefined,
          timeControl: undefined,
          rounds: 7,
          acceleration: 'none',
          groups: 4,
          legs: 1,
          boardCount: 4,
          bestOf: 1,
          scoringRule: 'standard',
          thirdPlacePlayoff: false,
          tiebreakers: [
            'buchholz',
            'sonneborn-berger',
            'average',
            'progress',
            'rating',
          ],
        })
      )
    );
    expect(mockRouter.push).toHaveBeenCalledWith('/');
  });

  it('creates a tournament without a start date', async () => {
    render(<CreatePage />);
    fireEvent.change(screen.getByPlaceholderText('Tournament name'), {
      target: { value: 'Quick Cup' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));

    await waitFor(() =>
      expect(mockData.createTournament).toHaveBeenCalledWith(
        expect.objectContaining({ startDate: undefined })
      )
    );
  });

  it('disables the submit button when the name is blank', () => {
    render(<CreatePage />);
    expect(screen.getByRole('button', { name: 'Create' })).toBeDisabled();
  });

  it('goes back when cancelled', () => {
    render(<CreatePage />);
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(mockRouter.back).toHaveBeenCalled();
  });

  it('falls back to defaults when using a template missing optional fields', async () => {
    window.localStorage.setItem(
      'swiss-manager-templates',
      JSON.stringify([
        {
          id: 'tpl-1',
          name: 'Minimal',
          description: '',
          format: 'round-robin',
          maxParticipants: 8,
        },
      ])
    );
    render(<CreatePage />);
    fireEvent.click(screen.getByRole('button', { name: 'Use' }));
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));

    await waitFor(() =>
      expect(mockData.createTournament).toHaveBeenCalledWith(
        expect.objectContaining({
          name: 'Minimal',
          format: 'round-robin',
          maxParticipants: 8,
          bestOf: 1,
          scoringRule: 'standard',
          thirdPlacePlayoff: false,
          tiebreakers: [
            'direct_encounter',
            'sonneborn-berger',
            'games_won',
            'rating',
          ],
        })
      )
    );
  });

  it('creates a tournament with complete Swiss administration configuration', async () => {
    render(<CreatePage />);
    fireEvent.change(screen.getByPlaceholderText('Tournament name'), {
      target: { value: 'Configured Open' },
    });
    fireEvent.change(adminControl('Initial rating sorting'), {
      target: { value: 'national' },
    });
    fireEvent.change(adminControl('Team point basis'), {
      target: { value: 'gamepoints' },
    });
    fireEvent.change(adminControl('Age cutoff date'), {
      target: { value: '2026-01-01' },
    });
    fireEvent.change(adminControl('Bye points'), {
      target: { value: '0.5' },
    });
    fireEvent.change(adminControl('Team bye points'), {
      target: { value: '0' },
    });
    fireEvent.change(adminControl('Min. games for board list'), {
      target: { value: '4' },
    });
    fireEvent.click(screen.getByLabelText('Validate continuous board order'));
    fireEvent.change(adminControl('Report status line'), {
      target: { value: 'Chief arbiter decisions are final' },
    });
    fireEvent.change(adminControl('Playing sites'), {
      target: { value: 'Hall A\nHall B' },
    });
    fireEvent.change(adminControl('Round dates/times'), {
      target: { value: '2026-01-02 10:00\n2026-01-02 15:00' },
    });
    fireEvent.change(adminControl('Age groups'), {
      target: { value: 'U12, U20, S50' },
    });
    fireEvent.change(adminControl('Private remarks'), {
      target: { value: 'Use accelerated registration' },
    });
    fireEvent.change(adminControl('Rating categories'), {
      target: {
        value: 'U20|||U20|2\nAmateur|0|1800||3\nInvalid|\n|bad|ignored|',
      },
    });
    fireEvent.change(adminControl('Prizes'), {
      target: {
        value: 'First|500||1|shared\nBest U20|100|U20|1|split\n',
      },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));

    await waitFor(() =>
      expect(mockData.createTournament).toHaveBeenCalledWith(
        expect.objectContaining({
          name: 'Configured Open',
          sorting: 'national',
          teamPoints: 'gamepoints',
          cutoffDate: '2026-01-01',
          byePoints: 0.5,
          teamByePoints: 0,
          minGamesBoardList: 4,
          checkBoardOrder: true,
          statusline: 'Chief arbiter decisions are final',
          sites: ['Hall A', 'Hall B'],
          roundDates: ['2026-01-02 10:00', '2026-01-02 15:00'],
          ageGroups: ['U12', 'U20', 'S50'],
          remarks: 'Use accelerated registration',
          ratingCategories: [
            {
              name: 'U20',
              min_rating: undefined,
              max_rating: undefined,
              types: ['U20'],
              lines: 2,
            },
            {
              name: 'Amateur',
              min_rating: 0,
              max_rating: 1800,
              types: [],
              lines: 3,
            },
            {
              name: 'Invalid',
              min_rating: undefined,
              max_rating: undefined,
              types: [],
              lines: undefined,
            },
          ],
          moneyPrizes: [
            {
              name: 'First',
              amount: 500,
              category: undefined,
              place: 1,
              ties: 'shared',
            },
            {
              name: 'Best U20',
              amount: 100,
              category: 'U20',
              place: 1,
              ties: 'split',
            },
          ],
        })
      )
    );
  });

  it('rejects a scoring scale whose implicit draw exceeds the configured win', async () => {
    render(<CreatePage />);
    fireEvent.change(screen.getByPlaceholderText('Tournament name'), {
      target: { value: 'Invalid Scale Open' },
    });
    fireEvent.change(adminControl('Scoring win points'), {
      target: { value: '0.25' },
    });

    expect(
      screen.getByText(
        'Scoring draw points must be zero or greater and must not exceed win points.'
      )
    ).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Create' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));
    await waitFor(() =>
      expect(mockData.createTournament).not.toHaveBeenCalled()
    );
  });

  it('creates structured prize definitions and tournament prize rules', async () => {
    render(<CreatePage />);
    fireEvent.change(screen.getByPlaceholderText('Tournament name'), {
      target: { value: 'Prize Open' },
    });
    const prize = {
      name: 'Best junior',
      amount: 150,
      currency: 'EUR',
      priority: 2,
      series: 'junior-series',
      tiePolicy: 'share_adjacent_places',
      eligibility: {
        category: 'U2000',
        minRating: 1200,
        maxRating: 2000,
        playerTypes: ['U20'],
        sexes: ['F'],
      },
      manualAllocations: [{ player: '1', amount: 75 }],
    };
    fireEvent.change(adminControl('Prizes'), {
      target: { value: JSON.stringify(prize) },
    });
    fireEvent.click(adminControl('One prize per player'));
    fireEvent.change(adminControl('Prize redistribution'), {
      target: { value: 'share_among_tied' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));

    await waitFor(() =>
      expect(mockData.createTournament).toHaveBeenCalledWith(
        expect.objectContaining({
          name: 'Prize Open',
          moneyPrizes: [
            expect.objectContaining({
              name: 'Best junior',
              amount: 150,
              currency: 'EUR',
              priority: 2,
              series: 'junior-series',
              tiePolicy: 'share_adjacent_places',
              eligibility: expect.objectContaining({
                category: 'U2000',
                minRating: 1200,
                maxRating: 2000,
                playerTypes: ['U20'],
                sexes: ['F'],
              }),
              manualAllocations: [{ player: '1', amount: 75 }],
            }),
          ],
          prizeRules: {
            onePrizePerPlayer: true,
            redistribution: 'share_among_tied',
          },
        })
      )
    );
  });

  it('rejects structurally invalid prize definitions', async () => {
    render(<CreatePage />);
    fireEvent.change(screen.getByPlaceholderText('Tournament name'), {
      target: { value: 'Invalid Prize Open' },
    });
    fireEvent.change(adminControl('Prizes'), {
      target: {
        value: JSON.stringify({ name: 'Bad', amount: -1, place: 1 }),
      },
    });

    expect(
      screen.getByText(
        'Prize amounts and manual allocations must be non-negative, places must be positive, eligibility ranges must be valid, and non-money prizes need an award description.'
      )
    ).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Create' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));
    await waitFor(() =>
      expect(mockData.createTournament).not.toHaveBeenCalled()
    );

    fireEvent.change(adminControl('Prizes'), {
      target: {
        value: JSON.stringify({
          name: 'Wrong types',
          amount: '150',
          tiePolicy: 'sometimes',
        }),
      },
    });
    expect(screen.getByRole('button', { name: 'Create' })).toBeDisabled();
    expect(mockData.createTournament).not.toHaveBeenCalled();

    fireEvent.change(adminControl('Prizes'), {
      target: { value: 'Bad policy|100|Open|1|sometimes' },
    });
    expect(screen.getByRole('button', { name: 'Create' })).toBeDisabled();
    expect(mockData.createTournament).not.toHaveBeenCalled();
  });
});
