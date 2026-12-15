'use client';

import type { FC } from 'react';
import { useState } from 'react';
import { downloadFile } from '@/lib/export';
import { toSwissFormat } from '@/lib/schedule';
import {
  swissChessResultsXml,
  swissPgn,
  swissReport,
  swissTrf16,
} from '@/lib/swiss';
import { useI18n } from '@/lib/i18n';
import type { Group, Match, Participant, Tournament } from '@/types';

interface ReportsViewProps {
  tournament: Tournament;
  participants: Participant[];
  matches: Match[];
  groups: Group[];
}

const safeName = (name: string): string =>
  name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '') || 'tournament';

export const ReportsView: FC<ReportsViewProps> = ({
  tournament,
  participants,
  matches,
  groups,
}) => {
  const { t } = useI18n();
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [chessResultsNumber, setChessResultsNumber] = useState('');
  const [chessResultsSecurityId, setChessResultsSecurityId] = useState('');
  const latestRound = matches.reduce((max, m) => Math.max(max, m.round), 1);
  const [chessResultsRound, setChessResultsRound] = useState(
    String(latestRound)
  );

  const groupName = (groupId: string): string | undefined =>
    groups.find((g) => g.id === groupId)?.name;
  const base = safeName(tournament.name);
  const format = toSwissFormat(tournament.format);

  const run = async (
    key: string,
    action: () => Promise<void>
  ): Promise<void> => {
    setBusy(key);
    setError(null);
    try {
      await action();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const exportTrf = (): Promise<void> =>
    run('trf', async () => {
      const trf = await swissTrf16(
        tournament,
        format,
        participants,
        matches,
        groupName
      );
      downloadFile(trf, `${base}.trf`, 'text/plain;charset=utf-8');
    });

  const exportPgn = (): Promise<void> =>
    run('pgn', async () => {
      const pgn = await swissPgn(
        tournament,
        format,
        participants,
        matches,
        groupName
      );
      downloadFile(pgn, `${base}.pgn`, 'application/x-chess-pgn;charset=utf-8');
    });

  const exportText = (): Promise<void> =>
    run('text', async () => {
      const report = await swissReport(
        tournament,
        format,
        participants,
        matches,
        'text',
        groupName
      );
      downloadFile(report, `${base}-report.txt`, 'text/plain;charset=utf-8');
    });

  const exportHtml = (): Promise<void> =>
    run('html', async () => {
      const report = await swissReport(
        tournament,
        format,
        participants,
        matches,
        'html',
        groupName
      );
      downloadFile(report, `${base}-report.html`, 'text/html;charset=utf-8');
    });

  const exportExcel = (): Promise<void> =>
    run('excel', async () => {
      const report = await swissReport(
        tournament,
        format,
        participants,
        matches,
        'excel',
        groupName
      );
      downloadFile(
        report,
        `${base}-report.xls`,
        'application/vnd.ms-excel;charset=utf-8'
      );
    });

  const chessResultsInput = async (): Promise<{
    xml: string;
    round: number;
  }> => {
    const round = Number.parseInt(chessResultsRound, 10);
    if (!chessResultsNumber.trim() || !chessResultsSecurityId.trim()) {
      throw new Error(
        'Enter the chess-results.com tournament number and security ID'
      );
    }
    if (!Number.isFinite(round) || round < 1) {
      throw new Error('Enter a valid round number');
    }
    const xml = await swissChessResultsXml(
      tournament,
      format,
      participants,
      matches,
      chessResultsNumber.trim(),
      chessResultsSecurityId.trim(),
      round,
      groupName
    );
    return { xml, round };
  };

  const exportChessResults = (): Promise<void> =>
    run('chess-results', async () => {
      const { xml, round } = await chessResultsInput();
      downloadFile(
        xml,
        `${base}-chess-results-r${round}.xml`,
        'application/xml;charset=utf-8'
      );
    });

  const exportChessResultsPost = (): Promise<void> =>
    run('chess-results-post', async () => {
      const { xml, round } = await chessResultsInput();
      downloadFile(
        xml.replaceAll('<', '{').replaceAll('>', '}'),
        `${base}-chess-results-r${round}-post.txt`,
        'text/plain;charset=utf-8'
      );
    });

  const printReport = (): Promise<void> =>
    run('print', async () => {
      const report = await swissReport(
        tournament,
        format,
        participants,
        matches,
        'html',
        groupName
      );
      const win = window.open('', '_blank', 'noopener,noreferrer');
      if (!win) throw new Error('Popup blocked');
      win.document.open();
      win.document.write(report);
      win.document.close();
      win.focus();
      win.print();
    });

  const buttons: {
    key: string;
    label: Parameters<typeof t>[0];
    action: () => Promise<void>;
  }[] = [
    { key: 'trf', label: 'tournament.exportTrf', action: exportTrf },
    { key: 'pgn', label: 'tournament.exportPgn', action: exportPgn },
    { key: 'text', label: 'tournament.exportText', action: exportText },
    { key: 'html', label: 'tournament.exportHtml', action: exportHtml },
    { key: 'excel', label: 'tournament.exportExcel', action: exportExcel },
    { key: 'print', label: 'tournament.printReport', action: printReport },
  ];

  return (
    <div className="flex flex-col gap-4">
      <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
        <h3 className="mb-2 font-semibold">{t('tournament.reports')}</h3>
        <p className="text-base-content/60 mb-4 text-sm">
          TRF16 is the fixed-width FIDE rating report. HTML and Excel exports
          use the same ranking table as the printed report.
        </p>
        <div className="flex flex-wrap gap-2">
          {buttons.map((button) => (
            <button
              key={button.key}
              onClick={() => void button.action()}
              disabled={busy !== null || participants.length === 0}
              className="btn btn-neutral btn-sm">
              {busy === button.key ? (
                <span className="loading loading-spinner loading-xs" />
              ) : null}
              {t(button.label)}
            </button>
          ))}
        </div>
        {participants.length === 0 && (
          <p className="text-base-content/50 mt-3 text-sm">
            {t('players.empty')}
          </p>
        )}
        {error && <p className="text-error mt-3 text-sm">{error}</p>}
      </div>

      <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
        <h3 className="mb-2 font-semibold">
          {t('tournament.chessResultsUpload')}
        </h3>
        <p className="text-base-content/60 mb-4 text-sm">
          Export the result-upload XML for chess-results.com. Player Uids are
          populated by importing the server&apos;s alphabetic XML player list;
          players without a Uid are skipped. Use the POST-body export for the
          interface's required angle-bracket-to-brace transport encoding.
        </p>
        <div className="mb-3 grid gap-3 md:grid-cols-3">
          <label className="form-control">
            <span className="label-text mb-1">
              {t('tournament.chessResultsNumber')}
            </span>
            <input
              className="input input-bordered input-sm"
              value={chessResultsNumber}
              onChange={(e) => setChessResultsNumber(e.target.value)}
              inputMode="numeric"
            />
          </label>
          <label className="form-control">
            <span className="label-text mb-1">
              {t('tournament.chessResultsSecurityId')}
            </span>
            <input
              className="input input-bordered input-sm"
              value={chessResultsSecurityId}
              onChange={(e) => setChessResultsSecurityId(e.target.value)}
            />
          </label>
          <label className="form-control">
            <span className="label-text mb-1">
              {t('tournament.chessResultsRound')}
            </span>
            <input
              className="input input-bordered input-sm"
              type="number"
              min={1}
              value={chessResultsRound}
              onChange={(e) => setChessResultsRound(e.target.value)}
            />
          </label>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            onClick={() => void exportChessResults()}
            disabled={busy !== null || participants.length === 0}
            className="btn btn-neutral btn-sm">
            {busy === 'chess-results' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.exportChessResultsXml')}
          </button>
          <button
            onClick={() => void exportChessResultsPost()}
            disabled={busy !== null || participants.length === 0}
            className="btn btn-outline btn-sm">
            {busy === 'chess-results-post' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.exportChessResultsPost')}
          </button>
        </div>
      </div>
    </div>
  );
};
