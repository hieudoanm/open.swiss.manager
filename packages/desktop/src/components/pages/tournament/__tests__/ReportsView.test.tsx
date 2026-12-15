import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ReportsView } from '@/components/pages/tournament/ReportsView';
import { downloadFile } from '@/lib/export';
import {
  swissChessResultsDownloaded,
  swissChessResultsXml,
  swissEcfReport,
  swissManagerXml,
  swissPgn,
  swissPrintLayout,
  swissReport,
  swissTrf16,
} from '@/lib/swiss';
import type { Group, Match, Participant, Tournament } from '@/types';

jest.mock('@/lib/export', () => ({
  downloadFile: jest.fn(),
}));

jest.mock('@/lib/swiss', () => ({
  swissPgn: jest.fn(),
  swissReport: jest.fn(),
  swissTrf16: jest.fn(),
  swissChessResultsDownloaded: jest.fn(),
  swissChessResultsXml: jest.fn(),
  swissEcfReport: jest.fn(),
  swissManagerXml: jest.fn(),
  swissPrintLayout: jest.fn(),
}));

jest.mock('@/lib/schedule', () => ({
  toSwissFormat: jest.fn(() => 'swiss'),
}));

const mockData = {
  updateMatch: jest.fn(async (m: Match) => m),
};

jest.mock('@/providers/DataProvider', () => ({
  useData: () => mockData,
}));

const mockedDownload = downloadFile as jest.MockedFunction<typeof downloadFile>;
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
    mockedPgn.mockResolvedValue('[Event "Open Championship"]');
    mockedTrf.mockResolvedValue('012 Open Championship');
    mockedChessResults.mockResolvedValue('<Pairing />');
    mockedChessResultsDownloaded.mockResolvedValue([]);
    mockedEcf.mockResolvedValue('#EVENT DETAILS');
    mockedManagerXml.mockResolvedValue('<Players />');
    mockedPrintLayout.mockResolvedValue('<html><body>layout</body></html>');
    mockedReport.mockResolvedValue('<html><body>report</body></html>');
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
    expect(print).toHaveBeenCalled();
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
        expect.any(Function)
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
});
