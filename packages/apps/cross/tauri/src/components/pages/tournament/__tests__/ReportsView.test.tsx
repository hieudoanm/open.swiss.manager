import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ReportsView } from '@/components/pages/tournament/ReportsView';
import { downloadFile } from '@/lib/export';
import { standardPrintTemplate } from '@/lib/print-templates';
import {
  swissAdminReport,
  swissAdjustPgn,
  swissApplyPrintTemplate,
  swissChessResultsDownloaded,
  swissChessResultsXml,
  swissEcfReport,
  swissManagerXml,
  swissOfflineMerge,
  swissOfflinePackage,
  swissPlanPgnImport,
  swissPgn,
  swissPrintLayout,
  swissPrizeAllocation,
  swissReport,
  swissTrf16,
} from '@/lib/swiss';
import type { Group, Match, Participant, Tournament } from '@/types';

jest.mock('@/lib/export', () => ({
  downloadFile: jest.fn(),
}));

jest.mock('@/lib/swiss', () => ({
  swissAdminReport: jest.fn(),
  swissAdjustPgn: jest.fn(),
  swissApplyPrintTemplate: jest.fn(),
  swissValidatePrintTemplate: jest.fn(),
  swissOfflineMerge: jest.fn(),
  swissOfflinePackage: jest.fn(),
  swissPlanPgnImport: jest.fn(),
  swissPgn: jest.fn(),
  swissReport: jest.fn(),
  swissTrf16: jest.fn(),
  swissChessResultsDownloaded: jest.fn(),
  swissChessResultsXml: jest.fn(),
  swissEcfReport: jest.fn(),
  swissManagerXml: jest.fn(),
  swissPrintLayout: jest.fn(),
  swissPrizeAllocation: jest.fn(),
}));

jest.mock('@/lib/schedule', () => ({
  toSwissFormat: jest.fn(() => 'swiss'),
}));

const mockData = {
  updateMatch: jest.fn(async (m: Match) => m),
  updateParticipant: jest.fn(async (p: Participant) => p),
  createParticipant: jest.fn(async (p: Omit<Participant, 'id'>) => ({
    ...p,
    id: 'created-participant',
  })),
  createMatch: jest.fn(async (m: Omit<Match, 'id'>) => ({
    ...m,
    id: `created-match-${m.round}-${m.participant1Id}-${m.participant2Id ?? 'bye'}`,
  })),
};

jest.mock('@/providers/DataProvider', () => ({
  useData: () => mockData,
}));

const mockedDownload = downloadFile as jest.MockedFunction<typeof downloadFile>;
const mockedAdminReport = swissAdminReport as jest.MockedFunction<
  typeof swissAdminReport
>;
const mockedAdjustPgn = swissAdjustPgn as jest.MockedFunction<
  typeof swissAdjustPgn
>;
const mockedApplyPrintTemplate = swissApplyPrintTemplate as jest.MockedFunction<
  typeof swissApplyPrintTemplate
>;
const mockedOfflineMerge = swissOfflineMerge as jest.MockedFunction<
  typeof swissOfflineMerge
>;
const mockedOfflinePackage = swissOfflinePackage as jest.MockedFunction<
  typeof swissOfflinePackage
>;
const mockedPlanPgnImport = swissPlanPgnImport as jest.MockedFunction<
  typeof swissPlanPgnImport
>;
const mockedPgn = swissPgn as jest.MockedFunction<typeof swissPgn>;
const mockedReport = swissReport as jest.MockedFunction<typeof swissReport>;
const mockedTrf = swissTrf16 as jest.MockedFunction<typeof swissTrf16>;
const mockedChessResultsDownloaded =
  swissChessResultsDownloaded as jest.MockedFunction<
    typeof swissChessResultsDownloaded
  >;
const mockedChessResults = swissChessResultsXml as jest.MockedFunction<
  typeof swissChessResultsXml
>;
const mockedEcf = swissEcfReport as jest.MockedFunction<typeof swissEcfReport>;
const mockedManagerXml = swissManagerXml as jest.MockedFunction<
  typeof swissManagerXml
>;
const mockedPrintLayout = swissPrintLayout as jest.MockedFunction<
  typeof swissPrintLayout
>;
const mockedPrizeAllocation = swissPrizeAllocation as jest.MockedFunction<
  typeof swissPrizeAllocation
>;

const tournament: Tournament = {
  id: 't1',
  name: 'Open Championship',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 16,
  createdAt: 1,
  updatedAt: 1,
};

const participant: Participant = {
  id: 'p1',
  tournamentId: 't1',
  name: 'Alice',
};

const match: Match = {
  id: 'm1',
  tournamentId: 't1',
  round: 1,
  participant1Id: 'p1',
  participant2Id: null,
  participant1Score: 1,
  participant2Score: 0,
  winnerId: 'p1',
  status: 'completed',
};

const groups: Group[] = [];

const renderView = (participants = [participant]) =>
  render(
    <ReportsView
      tournament={tournament}
      participants={participants}
      matches={[match]}
      groups={groups}
    />
  );

describe('ReportsView', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    window.localStorage.clear();
    mockedPgn.mockResolvedValue('[Event "Open Championship"]');
    mockedTrf.mockResolvedValue('012 Open Championship');
    mockedChessResults.mockResolvedValue('<Pairing />');
    mockedChessResultsDownloaded.mockResolvedValue([]);
    mockedEcf.mockResolvedValue('#EVENT DETAILS');
    mockedManagerXml.mockResolvedValue('<Players />');
    mockedPrintLayout.mockResolvedValue('<html><body>layout</body></html>');
    mockedPrizeAllocation.mockResolvedValue({
      allocations: [],
      audit: [],
      warnings: [],
    });
    mockedReport.mockResolvedValue('<html><body>report</body></html>');
    mockedAdminReport.mockResolvedValue(
      '<html><body>admin report</body></html>'
    );
    mockedApplyPrintTemplate.mockImplementation(async (html) => html);
    mockedAdjustPgn.mockResolvedValue('[Event "Adjusted"]');
    mockedOfflinePackage.mockResolvedValue(
      JSON.stringify({
        format: 'openswissmanager-offline-tournament',
        players: [],
      })
    );
    mockedOfflineMerge.mockResolvedValue([]);
    mockedPlanPgnImport.mockResolvedValue({
      total_games: 0,
      ready: 0,
      rejected_invalid: 0,
      rejected_mismatch: 0,
      duplicates: 0,
      unmatched_players: 0,
      unmatched_pairings: 0,
      ambiguous_pairings: 0,
      no_movetext: 0,
      items: [],
    });
  });

  it('exports TRF, text, HTML, and Excel reports', async () => {
    renderView();

    fireEvent.click(screen.getByRole('button', { name: 'Export TRF16' }));
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        '012 Open Championship',
        'open-championship.trf',
        'text/plain;charset=utf-8'
      )
    );

    fireEvent.click(screen.getByRole('button', { name: 'Export PGN' }));
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        '[Event "Open Championship"]',
        'open-championship.pgn',
        'application/x-chess-pgn;charset=utf-8'
      )
    );

    fireEvent.click(screen.getByRole('button', { name: 'Export text' }));
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        '<html><body>report</body></html>',
        'open-championship-report.txt',
        'text/plain;charset=utf-8'
      )
    );
    expect(mockedReport).toHaveBeenLastCalledWith(
      tournament,
      'swiss',
      [participant],
      [match],
      'text',
      expect.any(Function)
    );

    fireEvent.click(screen.getByRole('button', { name: 'Export HTML' }));
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        '<html><body>report</body></html>',
        'open-championship-report.html',
        'text/html;charset=utf-8'
      )
    );

    mockedDownload.mockClear();
    fireEvent.click(screen.getByRole('button', { name: 'Export Excel' }));
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        '<html><body>report</body></html>',
        'open-championship-report.xls',
        'application/vnd.ms-excel;charset=utf-8'
      )
    );
  });

  it('opens the HTML report for printing', async () => {
    const write = jest.fn();
    const print = jest.fn();
    const popup = {
      document: { open: jest.fn(), write, close: jest.fn() },
      focus: jest.fn(),
      print,
    };
    jest.spyOn(window, 'open').mockReturnValue(popup as unknown as Window);
    renderView();

    fireEvent.click(screen.getByRole('button', { name: 'Print report' }));
    await waitFor(() => expect(write).toHaveBeenCalled());
    expect(print).not.toHaveBeenCalled();
    expect(write.mock.calls[0][0]).toContain('print-toolbar');
    expect(write.mock.calls[0][0]).toContain('report');
    (window.open as jest.Mock).mockRestore();
  });

  it('exports chess-results.com upload XML for the selected round', async () => {
    renderView();
    fireEvent.change(screen.getByLabelText('Tournament number'), {
      target: { value: '27289' },
    });
    fireEvent.change(screen.getByLabelText('Security ID'), {
      target: { value: 'security-id' },
    });
    fireEvent.change(screen.getByLabelText('Round'), {
      target: { value: '1' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Export upload XML' }));

    await waitFor(() =>
      expect(mockedChessResults).toHaveBeenCalledWith(
        tournament,
        'swiss',
        [participant],
        [match],
        '27289',
        'security-id',
        1,
        expect.any(Function)
      )
    );
    expect(mockedDownload).toHaveBeenCalledWith(
      '<Pairing />',
      'open-championship-chess-results-r1.xml',
      'application/xml;charset=utf-8'
    );

    await waitFor(() =>
      expect(
        screen.getByRole('button', { name: 'Export POST body' })
      ).toBeEnabled()
    );
    fireEvent.click(screen.getByRole('button', { name: 'Export POST body' }));
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        '{Pairing /}',
        'open-championship-chess-results-r1-post.txt',
        'text/plain;charset=utf-8'
      )
    );
  });

  it('exports DWZ, print layouts, and Swiss-Manager interchange XML', async () => {
    renderView();

    fireEvent.click(screen.getByRole('button', { name: 'DSB DWZ XML' }));
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        '<html><body>report</body></html>',
        'open-championship-dwz.xml',
        'application/xml;charset=utf-8'
      )
    );
    expect(mockedReport).toHaveBeenCalledWith(
      tournament,
      'swiss',
      [participant],
      [match],
      'dwz',
      expect.any(Function)
    );

    fireEvent.change(screen.getByLabelText('Print round'), {
      target: { value: '2' },
    });
    fireEvent.click(
      screen.getAllByRole('button', { name: 'Download layout' })[0]
    );
    await waitFor(() =>
      expect(mockedPrintLayout).toHaveBeenCalledWith(
        tournament,
        'swiss',
        [participant],
        [match],
        'pairing-sheet',
        2,
        expect.any(Function)
      )
    );
    expect(mockedDownload).toHaveBeenCalledWith(
      '<html><body>layout</body></html>',
      'open-championship-r2-pairing-sheet.html',
      'text/html;charset=utf-8'
    );

    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Players XML' })).toBeEnabled()
    );
    fireEvent.click(screen.getByRole('button', { name: 'Players XML' }));
    await waitFor(() =>
      expect(mockedManagerXml).toHaveBeenCalledWith(
        'swiss',
        [participant],
        [match],
        'players',
        expect.any(Function),
        'matchpoints'
      )
    );
    expect(mockedDownload).toHaveBeenCalledWith(
      '<Players />',
      'open-championship-swiss-manager-players.xml',
      'application/xml;charset=utf-8'
    );
  });

  it('imports saved chess-results.com round HTML back into matching pairings', async () => {
    const seededParticipants = [
      { ...participant, seed: 1 },
      { id: 'p2', tournamentId: 't1', name: 'Bob', seed: 2 },
    ];
    const pairedMatch = {
      ...match,
      participant2Id: 'p2',
      participant1Score: null,
      participant2Score: null,
      winnerId: null,
      status: 'scheduled' as const,
    };
    mockedChessResultsDownloaded.mockResolvedValue([
      {
        round: 1,
        white_seed: 1,
        black_seed: 2,
        score: 1,
        kind: 'played',
      },
    ]);
    render(
      <ReportsView
        tournament={tournament}
        participants={seededParticipants}
        matches={[pairedMatch]}
        groups={groups}
      />
    );
    fireEvent.change(screen.getByLabelText('Import round HTML'), {
      target: {
        files: [new File(['<html />'], 'round.html', { type: 'text/html' })],
      },
    });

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
    expect(mockedChessResultsDownloaded).toHaveBeenCalledWith('<html />', 1);
    expect(
      await screen.findByText(
        'Imported 1 chess-results.com results (0 skipped).'
      )
    ).toBeInTheDocument();
  });

  it('exports an ECF rating file with submission details', async () => {
    renderView();
    fireEvent.change(screen.getByLabelText('ECF event code'), {
      target: { value: 'ABTEST26' },
    });
    fireEvent.change(screen.getByLabelText('Officer email/address'), {
      target: { value: 'chief@example.org' },
    });
    fireEvent.change(screen.getByLabelText('Treasurer/contact'), {
      target: { value: 'Treasurer' },
    });
    fireEvent.change(screen.getByLabelText('Treasurer email/address'), {
      target: { value: 'treasurer@example.org' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Download ECF file' }));

    await waitFor(() =>
      expect(mockedEcf).toHaveBeenCalledWith(
        tournament,
        'swiss',
        [participant],
        [match],
        {
          eventCode: 'ABTEST26',
          resultsOfficer: '',
          resultsOfficerAddress: 'chief@example.org',
          treasurer: 'Treasurer',
          treasurerAddress: 'treasurer@example.org',
        },
        expect.any(Function)
      )
    );
    expect(mockedDownload).toHaveBeenCalledWith(
      '#EVENT DETAILS',
      'open-championship-ecf.txt',
      'text/plain;charset=utf-8'
    );
  });

  it('exports the structured prize allocation document', async () => {
    renderView();
    fireEvent.click(
      screen.getByRole('button', { name: 'Export prize allocation JSON' })
    );
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        JSON.stringify({ allocations: [], audit: [], warnings: [] }, null, 2),
        'open-championship-prize-allocation.json',
        'application/json;charset=utf-8'
      )
    );
    expect(mockedPrizeAllocation).toHaveBeenCalledWith(
      tournament,
      'swiss',
      [participant],
      [match],
      expect.any(Function)
    );
  });

  it('shows an export error', async () => {
    mockedTrf.mockRejectedValue(new Error('wasm failed'));
    renderView();
    fireEvent.click(screen.getByRole('button', { name: 'Export TRF16' }));
    expect(await screen.findByText('wasm failed')).toBeInTheDocument();
  });

  it('disables exports when there are no participants', () => {
    renderView([]);
    expect(screen.getByRole('button', { name: 'Export TRF16' })).toBeDisabled();
    expect(screen.getByText('No participants yet')).toBeInTheDocument();
  });

  it('downloads, prints, and batch-prints local administration reports', async () => {
    const write = jest.fn();
    const print = jest.fn();
    const popup = {
      document: { open: jest.fn(), write, close: jest.fn() },
      focus: jest.fn(),
      print,
    };
    jest.spyOn(window, 'open').mockReturnValue(popup as unknown as Window);
    renderView();

    fireEvent.change(screen.getByLabelText('List type'), {
      target: { value: 'category-prizes' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Download list' }));
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        '<html><body>admin report</body></html>',
        'open-championship-category-prizes.html',
        'text/html;charset=utf-8'
      )
    );
    expect(mockedAdminReport).toHaveBeenCalledWith(
      tournament,
      'swiss',
      [participant],
      [match],
      'category-prizes',
      1,
      expect.any(Function)
    );

    fireEvent.click(screen.getByRole('button', { name: 'Print list' }));
    await waitFor(() => expect(write).toHaveBeenCalled());
    expect(print).not.toHaveBeenCalled();
    expect(write.mock.calls[0][0]).toContain('print-toolbar');
    expect(write.mock.calls[0][0]).toContain('admin report');

    write.mockClear();
    print.mockClear();
    fireEvent.click(screen.getByRole('button', { name: 'Print batch' }));
    await waitFor(() => expect(write).toHaveBeenCalled());
    expect(print).not.toHaveBeenCalled();
    expect(mockedAdminReport).toHaveBeenCalledTimes(18);
    expect(write.mock.calls[0][0]).toContain('batch-page');
    expect(write.mock.calls[0][0]).toContain('admin report');
    (window.open as jest.Mock).mockRestore();
  });

  it('uses the assigned persistent print template for report printing', async () => {
    const write = jest.fn();
    const popup = {
      document: { open: jest.fn(), write, close: jest.fn() },
      focus: jest.fn(),
      print: jest.fn(),
    };
    jest.spyOn(window, 'open').mockReturnValue(popup as unknown as Window);
    const custom = {
      ...standardPrintTemplate(),
      id: 'assigned-cross-table',
      name: 'Assigned cross table',
    };
    window.localStorage.setItem(
      'swiss-manager-print-templates',
      JSON.stringify([standardPrintTemplate(), custom])
    );
    window.localStorage.setItem(
      'swiss-manager-print-template-assignments',
      JSON.stringify({ default: 'standard', 'cross-table': custom.id })
    );
    renderView();

    fireEvent.click(screen.getByRole('button', { name: 'Print list' }));

    await waitFor(() => expect(write).toHaveBeenCalled());
    expect(mockedApplyPrintTemplate).toHaveBeenCalledWith(
      '<html><body>admin report</body></html>',
      expect.objectContaining({ id: custom.id }),
      expect.objectContaining({
        report: 'cross-table',
        suppress_header_footer: false,
      })
    );
    (window.open as jest.Mock).mockRestore();
  });

  it('suppresses individual running headers while composing batch reports', async () => {
    const write = jest.fn();
    const popup = {
      document: { open: jest.fn(), write, close: jest.fn() },
      focus: jest.fn(),
      print: jest.fn(),
    };
    jest.spyOn(window, 'open').mockReturnValue(popup as unknown as Window);
    renderView();

    fireEvent.click(screen.getByRole('button', { name: 'Print batch' }));

    await waitFor(() => expect(write).toHaveBeenCalled());
    const individualCalls = mockedApplyPrintTemplate.mock.calls.filter(
      (call) => call[2].report !== 'batch'
    );
    expect(individualCalls.length).toBeGreaterThan(0);
    expect(
      individualCalls.every((call) => call[2].suppress_header_footer === true)
    ).toBe(true);
    expect(
      individualCalls.find((call) => call[2].report === 'pairings')?.[2].round
    ).toBe(1);
    expect(
      individualCalls.find((call) => call[2].report === 'cross-table')?.[2]
        .round
    ).toBeNull();
    expect(mockedApplyPrintTemplate).toHaveBeenCalledWith(
      expect.stringContaining('batch-page'),
      expect.objectContaining({ id: 'standard' }),
      expect.objectContaining({ report: 'batch', round: null })
    );
    (window.open as jest.Mock).mockRestore();
  });

  it('imports PGN movetext into matching pairings and downloads adjusted PGN', async () => {
    const players = [
      { ...participant, name: 'Alice', seed: 1 },
      { id: 'p2', tournamentId: 't1', name: 'Bob', seed: 2 },
    ];
    const pairedMatch = {
      ...match,
      participant2Id: 'p2',
      participant1Score: null,
      participant2Score: null,
      winnerId: null,
      status: 'scheduled' as const,
    };
    mockedPlanPgnImport.mockResolvedValue({
      total_games: 2,
      ready: 1,
      rejected_invalid: 0,
      rejected_mismatch: 0,
      duplicates: 0,
      unmatched_players: 1,
      unmatched_pairings: 0,
      ambiguous_pairings: 0,
      no_movetext: 0,
      items: [
        {
          game_index: 0,
          white: 'Alice',
          black: 'Bob',
          round: 1,
          white_id: 1,
          black_id: 2,
          target_round: 1,
          movetext: '1. e4 e5',
          result: '1-0',
          status: 'ready',
          reason: null,
          overwrite_existing: false,
          error_count: 0,
          warning_count: 0,
          diagnostics: [],
        },
        {
          game_index: 1,
          white: 'Unknown',
          black: 'Missing',
          round: 1,
          white_id: null,
          black_id: null,
          target_round: null,
          movetext: '1. d4',
          result: '1-0',
          status: 'unmatched_players',
          reason: 'player name does not match the tournament roster',
          overwrite_existing: false,
          error_count: 0,
          warning_count: 0,
          diagnostics: [],
        },
      ],
    });
    render(
      <ReportsView
        tournament={tournament}
        participants={players}
        matches={[pairedMatch]}
        groups={groups}
      />
    );

    fireEvent.change(screen.getByLabelText('Import/adjust PGN'), {
      target: {
        files: [new File(['pgn'], 'games.pgn', { type: 'text/plain' })],
      },
    });

    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({ id: 'm1', movesPgn: '1. e4 e5' })
      )
    );
    expect(mockedAdjustPgn).toHaveBeenCalledWith(
      tournament,
      'swiss',
      players,
      [pairedMatch],
      'pgn',
      false,
      expect.any(Function)
    );
    expect(mockedDownload).toHaveBeenCalledWith(
      '[Event "Adjusted"]',
      'open-championship-adjusted.pgn',
      'application/x-chess-pgn;charset=utf-8'
    );
    expect(
      await screen.findByText(
        'Merged movetext for 1 of 2 PGN games; adjusted PGN downloaded'
      )
    ).toBeInTheDocument();
    expect(
      screen.getByText(/2 games, 1 ready, 1 imported/)
    ).toBeInTheDocument();
    expect(
      screen.getByText('player name does not match the tournament roster')
    ).toBeInTheDocument();
    expect(screen.getByText('unmatched players')).toBeInTheDocument();
  });

  it('does not overwrite annotated movetext unless explicitly enabled', async () => {
    const players = [
      { ...participant, name: 'Alice', seed: 1 },
      { id: 'p2', tournamentId: 't1', name: 'Bob', seed: 2 },
    ];
    const pairedMatch = {
      ...match,
      participant2Id: 'p2',
      participant1Score: null,
      participant2Score: null,
      winnerId: null,
      status: 'scheduled' as const,
      movesPgn: '1. d4! {existing}',
    };
    mockedPlanPgnImport.mockResolvedValue({
      total_games: 1,
      ready: 1,
      rejected_invalid: 0,
      rejected_mismatch: 0,
      duplicates: 0,
      unmatched_players: 0,
      unmatched_pairings: 0,
      ambiguous_pairings: 0,
      no_movetext: 0,
      items: [
        {
          game_index: 0,
          white: 'Alice',
          black: 'Bob',
          round: 1,
          white_id: 1,
          black_id: 2,
          target_round: 1,
          movetext: '1. e4 e5',
          result: '1-0',
          status: 'ready',
          reason: null,
          overwrite_existing: true,
          error_count: 0,
          warning_count: 0,
          diagnostics: [],
        },
      ],
    });
    render(
      <ReportsView
        tournament={tournament}
        participants={players}
        matches={[pairedMatch]}
        groups={groups}
      />
    );

    const chooseFile = () =>
      fireEvent.change(screen.getByLabelText('Import/adjust PGN'), {
        target: {
          files: [new File(['pgn'], 'games.pgn', { type: 'text/plain' })],
        },
      });
    chooseFile();
    await waitFor(() =>
      expect(screen.getByText(/existing movetext skipped/)).toBeInTheDocument()
    );
    expect(mockData.updateMatch).not.toHaveBeenCalledWith(
      expect.objectContaining({ movesPgn: '1. e4 e5' })
    );

    fireEvent.click(screen.getByLabelText('Overwrite existing movetext'));
    chooseFile();
    await waitFor(() =>
      expect(mockData.updateMatch).toHaveBeenCalledWith(
        expect.objectContaining({ id: 'm1', movesPgn: '1. e4 e5' })
      )
    );
  });

  it('exports and merges offline state packages', async () => {
    renderView();
    fireEvent.click(
      screen.getByRole('button', { name: 'Export offline package' })
    );
    await waitFor(() =>
      expect(mockedDownload).toHaveBeenCalledWith(
        expect.stringContaining('openswissmanager-offline-tournament'),
        'open-championship-offline-state.json',
        'application/json;charset=utf-8'
      )
    );

    const mergedPlayer = {
      player: {
        id: 1,
        name: 'Alice',
        seed: 1,
        title: null,
        rating: 2100,
        fide_id: 123,
        federation: null,
        sex: null,
        birth_date: null,
        club: null,
        national_id: null,
        chess_results_uid: null,
        k_factor: 20,
        player_type: 'U20',
        board_number: 1,
        rank_correction: -1,
        additional_points: 0.5,
        pairing_order: 2,
      },
      points: 1,
      games: [
        {
          round: 1,
          opponent_id: -1,
          opponent_name: 'BYE',
          color: 'White',
          points: 1,
          kind: 'played',
          moves: '1. e4',
        },
      ],
    };
    mockedOfflineMerge.mockResolvedValue([mergedPlayer] as never);
    const remotePackage = JSON.stringify({
      format: 'openswissmanager-offline-tournament',
      players: [mergedPlayer],
    });
    fireEvent.change(screen.getByLabelText('Import offline package'), {
      target: {
        files: [
          new File([remotePackage], 'state.json', { type: 'application/json' }),
        ],
      },
    });

    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith(
        expect.objectContaining({
          id: 'p1',
          rating: 2100,
          fideId: 123,
          kFactor: 20,
          playerType: 'U20',
          boardNumber: 1,
          rankCorrection: -1,
          additionalPoints: 0.5,
          pairingOrder: 2,
        })
      )
    );
    expect(mockData.updateMatch).toHaveBeenCalledWith(
      expect.objectContaining({
        id: 'm1',
        participant1Score: 1,
        participant2Score: 0,
        status: 'completed',
      })
    );
    expect(
      await screen.findByText('Merged 1 game records and 1 player records')
    ).toBeInTheDocument();
  });

  it('merges structured team rosters and board-level results from offline packages', async () => {
    const teamTournament: Tournament = {
      ...tournament,
      format: 'team-swiss',
      boardCount: 2,
    };
    const teamA: Participant = {
      id: 'p1',
      tournamentId: 't1',
      name: 'Team A',
      roster: ['Anna'],
      rosterPlayers: [{ id: 'a1', name: 'Anna', boardNumber: 1, active: true }],
    };
    const teamB: Participant = {
      id: 'p2',
      tournamentId: 't1',
      name: 'Team B',
    };
    const teamMatch: Match = {
      ...match,
      participant2Id: 'p2',
      participant1Score: null,
      participant2Score: null,
      winnerId: null,
      status: 'scheduled',
    };
    render(
      <ReportsView
        tournament={teamTournament}
        participants={[teamA, teamB]}
        matches={[teamMatch]}
        groups={groups}
      />
    );

    const rosterA = [
      { id: 'a1', name: 'Anna', board_number: 1, active: true },
      { id: 'a2', name: 'Boris', board_number: 2, active: true },
    ];
    const rosterB = [
      { id: 'b1', name: 'Carla', board_number: 1, active: true },
      { id: 'b2', name: 'David', board_number: 2, active: true },
    ];
    const boardGames = [
      {
        board: 1,
        white_player_id: 'a1',
        black_player_id: 'b1',
        white_player_name: 'Anna',
        black_player_name: 'Carla',
        white_points: 1,
        black_points: 0,
        kind: 'played',
      },
      {
        board: 2,
        white_player_id: 'b2',
        black_player_id: 'a2',
        white_player_name: 'David',
        black_player_name: 'Boris',
        white_points: 0.5,
        black_points: 0.5,
        kind: 'played',
      },
    ];
    const mergedA = {
      player: { id: 1, name: 'Team A', seed: 1, roster: rosterA },
      points: 2,
      games: [
        {
          round: 1,
          opponent_id: 2,
          opponent_name: 'Team B',
          color: 'White',
          points: 2,
          kind: 'played',
          board_games: boardGames,
        },
      ],
    };
    const mergedB = {
      player: { id: 2, name: 'Team B', seed: 2, roster: rosterB },
      points: 0,
      games: [
        {
          round: 1,
          opponent_id: 1,
          opponent_name: 'Team A',
          color: 'Black',
          points: 0,
          kind: 'played',
          board_games: boardGames,
        },
      ],
    };
    mockedOfflineMerge.mockResolvedValue([mergedA, mergedB] as never);
    fireEvent.change(screen.getByLabelText('Import offline package'), {
      target: {
        files: [
          new File(
            [
              JSON.stringify({
                format: 'openswissmanager-offline-tournament',
                players: [mergedA, mergedB],
              }),
            ],
            'state.json',
            { type: 'application/json' }
          ),
        ],
      },
    });

    await waitFor(() =>
      expect(mockData.updateParticipant).toHaveBeenCalledWith(
        expect.objectContaining({
          id: 'p1',
          roster: ['Anna', 'Boris'],
          rosterPlayers: [
            expect.objectContaining({ id: 'a1', name: 'Anna' }),
            expect.objectContaining({ id: 'a2', name: 'Boris' }),
          ],
        })
      )
    );
    expect(mockData.updateParticipant).toHaveBeenCalledWith(
      expect.objectContaining({
        id: 'p2',
        roster: ['Carla', 'David'],
      })
    );
    expect(mockData.updateMatch).toHaveBeenCalledWith(
      expect.objectContaining({
        id: 'm1',
        participant1Score: 1.5,
        participant2Score: 0.5,
        sets: [
          expect.objectContaining({
            board: 1,
            p1PlayerId: 'a1',
            p2PlayerId: 'b1',
            p1Score: 1,
            p2Score: 0,
          }),
          expect.objectContaining({
            board: 2,
            p1PlayerId: 'a2',
            p2PlayerId: 'b2',
            p1Score: 0.5,
            p2Score: 0.5,
          }),
        ],
      })
    );
  });

  it('creates missing offline participants and pairings during merge', async () => {
    renderView();
    const alice = {
      player: { id: 1, name: 'Alice', seed: 1 },
      points: 1,
      games: [
        {
          round: 2,
          opponent_id: 2,
          opponent_name: 'Bob',
          color: 'White',
          points: 1,
          kind: 'played',
        },
      ],
    };
    const bob = {
      player: { id: 2, name: 'Bob', seed: 2, rating: 2000 },
      points: 0,
      games: [],
    };
    mockedOfflineMerge.mockResolvedValue([alice, bob] as never);
    fireEvent.change(screen.getByLabelText('Import offline package'), {
      target: {
        files: [
          new File(
            [
              JSON.stringify({
                format: 'openswissmanager-offline-tournament',
                players: [alice, bob],
              }),
            ],
            'state.json',
            { type: 'application/json' }
          ),
        ],
      },
    });

    await waitFor(() =>
      expect(mockData.createParticipant).toHaveBeenCalledWith(
        expect.objectContaining({ name: 'Bob', rating: 2000 })
      )
    );
    expect(mockData.createMatch).toHaveBeenCalledWith(
      expect.objectContaining({
        round: 2,
        participant1Id: 'p1',
        participant2Id: 'created-participant',
        status: 'scheduled',
      })
    );
    expect(mockData.updateMatch).toHaveBeenCalledWith(
      expect.objectContaining({
        participant1Score: 1,
        participant2Score: 0,
        winnerId: 'p1',
        status: 'completed',
      })
    );
  });

  it('rejects files that are not offline state packages', async () => {
    renderView();
    fireEvent.change(screen.getByLabelText('Import offline package'), {
      target: {
        files: [
          new File(['{"format":"other","players":[]}'], 'bad.json', {
            type: 'application/json',
          }),
        ],
      },
    });
    expect(
      await screen.findByText(
        'Not an OpenSwissManager offline tournament package'
      )
    ).toBeInTheDocument();
  });
});
