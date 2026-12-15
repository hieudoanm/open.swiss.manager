'use client';

import type { FC } from 'react';
import { useRef, useState } from 'react';
import { downloadFile } from '@/lib/export';
import { readFileAsText } from '@/lib/import';
import { toSwissFormat } from '@/lib/schedule';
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
import { useI18n } from '@/lib/i18n';
import { useData } from '@/providers/DataProvider';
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
  const { updateMatch } = useData();
  const chessResultsHtmlInputRef = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [chessResultsNumber, setChessResultsNumber] = useState('');
  const [chessResultsSecurityId, setChessResultsSecurityId] = useState('');
  const latestRound = matches.reduce((max, m) => Math.max(max, m.round), 1);
  const [chessResultsRound, setChessResultsRound] = useState(
    String(latestRound)
  );
  const [printRound, setPrintRound] = useState(String(latestRound));
  const [ecfEventCode, setEcfEventCode] = useState('');
  const [ecfResultsOfficer, setEcfResultsOfficer] = useState(
    tournament.chiefArbiter ?? ''
  );
  const [ecfResultsOfficerAddress, setEcfResultsOfficerAddress] = useState('');
  const [ecfTreasurer, setEcfTreasurer] = useState('');
  const [ecfTreasurerAddress, setEcfTreasurerAddress] = useState('');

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
    setNotice(null);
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

  const exportDwz = (): Promise<void> =>
    run('dwz', async () => {
      const report = await swissReport(
        tournament,
        format,
        participants,
        matches,
        'dwz',
        groupName
      );
      downloadFile(report, `${base}-dwz.xml`, 'application/xml;charset=utf-8');
    });

  const printRoundNumber = (): number => {
    const round = Number.parseInt(printRound, 10);
    if (!Number.isFinite(round) || round < 1) {
      throw new Error('Enter a valid print round number');
    }
    return round;
  };

  const layoutHtml = async (
    kind: 'pairing-sheet' | 'result-slips'
  ): Promise<{ html: string; round: number }> => {
    const round = printRoundNumber();
    const html = await swissPrintLayout(
      tournament,
      format,
      participants,
      matches,
      kind,
      round,
      groupName
    );
    return { html, round };
  };

  const openPrintable = (html: string): void => {
    const win = window.open('', '_blank', 'noopener,noreferrer');
    if (!win) throw new Error('Popup blocked');
    win.document.open();
    win.document.write(html);
    win.document.close();
    win.focus();
    win.print();
  };

  const downloadLayout = (
    kind: 'pairing-sheet' | 'result-slips'
  ): Promise<void> =>
    run(`download-${kind}`, async () => {
      const { html, round } = await layoutHtml(kind);
      downloadFile(
        html,
        `${base}-r${round}-${kind}.html`,
        'text/html;charset=utf-8'
      );
    });

  const printLayout = (kind: 'pairing-sheet' | 'result-slips'): Promise<void> =>
    run(`print-${kind}`, async () => {
      const { html } = await layoutHtml(kind);
      openPrintable(html);
    });

  const exportEcf = (): Promise<void> =>
    run('ecf', async () => {
      const text = await swissEcfReport(
        tournament,
        format,
        participants,
        matches,
        {
          eventCode: ecfEventCode,
          resultsOfficer: ecfResultsOfficer,
          resultsOfficerAddress: ecfResultsOfficerAddress,
          treasurer: ecfTreasurer,
          treasurerAddress: ecfTreasurerAddress,
        },
        groupName
      );
      downloadFile(text, `${base}-ecf.txt`, 'text/plain;charset=utf-8');
    });

  const exportSmXml = (kind: 'players' | 'results'): Promise<void> =>
    run(`sm-${kind}`, async () => {
      const xml = await swissManagerXml(
        format,
        participants,
        matches,
        kind,
        groupName
      );
      downloadFile(
        xml,
        `${base}-swiss-manager-${kind}.xml`,
        'application/xml;charset=utf-8'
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

  const importChessResultsHtml = async (
    event: React.ChangeEvent<HTMLInputElement>
  ): Promise<void> => {
    const file = event.target.files?.[0];
    if (!file) return;
    await run('chess-results-import', async () => {
      const round = Number.parseInt(chessResultsRound, 10);
      if (!Number.isFinite(round) || round < 1) {
        throw new Error('Enter a valid round number');
      }
      const html = await readFileAsText(file);
      const rows = await swissChessResultsDownloaded(html, round);
      let merged = 0;
      let skipped = 0;
      for (const row of rows) {
        const white = participants.find(
          (participant) => participant.seed === row.white_seed
        );
        const black = participants.find(
          (participant) => participant.seed === row.black_seed
        );
        const match = matches.find(
          (candidate) =>
            candidate.round === round &&
            candidate.participant1Id === white?.id &&
            candidate.participant2Id === black?.id
        );
        if (!match) {
          skipped += 1;
          continue;
        }
        const draw = row.score === 0.5;
        const doubleForfeit = row.kind === 'double_forfeit';
        const blackWins =
          row.kind === 'black_forfeit_win' ||
          (row.kind === 'played' && row.score === 0);
        await updateMatch({
          ...match,
          participant1Score:
            row.kind === 'white_forfeit_win' ||
            (row.kind === 'played' && row.score === 1)
              ? 1
              : draw
                ? 0.5
                : 0,
          participant2Score: doubleForfeit ? 0 : blackWins ? 1 : draw ? 0.5 : 0,
          winnerId:
            draw || doubleForfeit
              ? null
              : blackWins
                ? (black?.id ?? null)
                : (white?.id ?? null),
          status: 'completed',
        });
        merged += 1;
      }
      if (merged === 0) {
        throw new Error(
          'No chess-results.com rows matched local pairings for this round'
        );
      }
      setNotice(
        t('tournament.chessResultsImported', {
          count: String(merged),
          skipped: String(skipped),
        })
      );
    });
    if (chessResultsHtmlInputRef.current)
      chessResultsHtmlInputRef.current.value = '';
  };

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
    { key: 'dwz', label: 'tournament.exportDwz', action: exportDwz },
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
        <details className="border-base-content/10 mt-4 rounded-xl border p-3">
          <summary className="cursor-pointer font-medium">
            {t('tournament.ecfTitle')}
          </summary>
          <p className="text-base-content/60 mt-2 mb-3 text-sm">
            {t('tournament.ecfDescription')}
          </p>
          <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-5">
            <label className="form-control">
              <span className="label-text mb-1">
                {t('tournament.ecfEventCode')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={ecfEventCode}
                onChange={(event) => setEcfEventCode(event.target.value)}
              />
            </label>
            <label className="form-control">
              <span className="label-text mb-1">
                {t('tournament.ecfResultsOfficer')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={ecfResultsOfficer}
                onChange={(event) => setEcfResultsOfficer(event.target.value)}
              />
            </label>
            <label className="form-control">
              <span className="label-text mb-1">
                {t('tournament.ecfResultsOfficerAddress')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={ecfResultsOfficerAddress}
                onChange={(event) =>
                  setEcfResultsOfficerAddress(event.target.value)
                }
              />
            </label>
            <label className="form-control">
              <span className="label-text mb-1">
                {t('tournament.ecfTreasurer')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={ecfTreasurer}
                onChange={(event) => setEcfTreasurer(event.target.value)}
              />
            </label>
            <label className="form-control">
              <span className="label-text mb-1">
                {t('tournament.ecfTreasurerAddress')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={ecfTreasurerAddress}
                onChange={(event) => setEcfTreasurerAddress(event.target.value)}
              />
            </label>
          </div>
          <button
            onClick={() => void exportEcf()}
            disabled={
              busy !== null ||
              participants.length === 0 ||
              !ecfEventCode.trim() ||
              !ecfResultsOfficerAddress.trim() ||
              !ecfTreasurer.trim() ||
              !ecfTreasurerAddress.trim()
            }
            className="btn btn-outline btn-sm mt-3">
            {busy === 'ecf' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.exportEcf')}
          </button>
        </details>
      </div>

      <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
        <h3 className="mb-2 font-semibold">{t('tournament.printLayouts')}</h3>
        <p className="text-base-content/60 mb-4 text-sm">
          Print arbiters' pairing sheets and player result slips for a round,
          including games whose results have not yet been entered.
        </p>
        <div className="mb-3 max-w-48">
          <label className="form-control">
            <span className="label-text mb-1">
              {t('tournament.printRound')}
            </span>
            <input
              className="input input-bordered input-sm"
              type="number"
              min={1}
              value={printRound}
              onChange={(e) => setPrintRound(e.target.value)}
            />
          </label>
        </div>
        <div className="grid gap-3 md:grid-cols-2">
          {(['pairing-sheet', 'result-slips'] as const).map((kind) => (
            <div
              key={kind}
              className="border-base-content/10 rounded-xl border p-3">
              <h4 className="mb-3 font-medium">
                {kind === 'pairing-sheet'
                  ? t('tournament.pairingSheet')
                  : t('tournament.resultSlips')}
              </h4>
              <div className="flex flex-wrap gap-2">
                <button
                  onClick={() => void downloadLayout(kind)}
                  disabled={busy !== null || participants.length === 0}
                  className="btn btn-outline btn-sm">
                  {busy === `download-${kind}` ? (
                    <span className="loading loading-spinner loading-xs" />
                  ) : null}
                  {t('tournament.downloadLayout')}
                </button>
                <button
                  onClick={() => void printLayout(kind)}
                  disabled={busy !== null || participants.length === 0}
                  className="btn btn-neutral btn-sm">
                  {busy === `print-${kind}` ? (
                    <span className="loading loading-spinner loading-xs" />
                  ) : null}
                  {t('tournament.printLayout')}
                </button>
              </div>
            </div>
          ))}
        </div>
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
              type="password"
              autoComplete="off"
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
          <button
            onClick={() => void exportSmXml('players')}
            disabled={busy !== null || participants.length === 0}
            className="btn btn-outline btn-sm">
            {busy === 'sm-players' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.exportSmPlayersXml')}
          </button>
          <button
            onClick={() => void exportSmXml('results')}
            disabled={busy !== null || participants.length === 0}
            className="btn btn-outline btn-sm">
            {busy === 'sm-results' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.exportSmResultsXml')}
          </button>
        </div>
        <div className="border-base-content/10 mt-4 rounded-xl border p-3">
          <p className="text-base-content/60 mb-3 text-sm">
            {t('tournament.chessResultsDownloadHelp')}
          </p>
          <input
            ref={chessResultsHtmlInputRef}
            type="file"
            accept=".html,.htm,text/html"
            className="hidden"
            aria-label={t('tournament.importChessResultsHtml')}
            onChange={(event) => void importChessResultsHtml(event)}
          />
          <button
            onClick={() => chessResultsHtmlInputRef.current?.click()}
            disabled={busy !== null || participants.length === 0}
            className="btn btn-outline btn-sm">
            {busy === 'chess-results-import' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.importChessResultsHtml')}
          </button>
          {notice && <p className="text-success mt-3 text-sm">{notice}</p>}
        </div>
      </div>
    </div>
  );
};
