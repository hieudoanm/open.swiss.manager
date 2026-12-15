import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ReportsView } from '@/components/pages/tournament/ReportsView';
import { downloadFile } from '@/lib/export';
import {
  swissChessResultsXml,
  swissPgn,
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
  swissChessResultsXml: jest.fn(),
}));

jest.mock('@/lib/schedule', () => ({
  toSwissFormat: jest.fn(() => 'swiss'),
}));

const mockedDownload = downloadFile as jest.MockedFunction<typeof downloadFile>;
const mockedPgn = swissPgn as jest.MockedFunction<typeof swissPgn>;
const mockedReport = swissReport as jest.MockedFunction<typeof swissReport>;
const mockedTrf = swissTrf16 as jest.MockedFunction<typeof swissTrf16>;
const mockedChessResults = swissChessResultsXml as jest.MockedFunction<
  typeof swissChessResultsXml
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
