'use client';

import type { FC } from 'react';
import { useRef, useState } from 'react';
import { downloadFile } from '@/lib/export';
import { readFileAsText } from '@/lib/import';
import { toSwissFormat } from '@/lib/schedule';
import {
  swissAdminReport,
  swissAdjustPgn,
  swissApplyPrintTemplate,
  swissChessResultsDownloaded,
  swissChessResultsXml,
  swissOfflineMerge,
  swissOfflinePackage,
  swissPlanPgnImport,
  swissEcfReport,
  swissIcuReport,
  swissKnsbReport,
  swissManagerXml,
  swissPgn,
  swissPrizeAllocation,
  swissPrintLayout,
  swissReport,
  swissTrf16,
  swissUscfReportZip,
} from '@/lib/swiss';
import { useI18n } from '@/lib/i18n';
import {
  usePrintTemplateStore,
  type StoredPrintTemplate,
} from '@/lib/print-templates';
import { PrintTemplateEditor } from './PrintTemplateEditor';
import {
  mergeBoardSets,
  mergeTeamRosters,
  teamBoardTotals,
  teamPlayerFromSwiss,
  teamRoster,
} from '@/lib/team-model';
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

interface OfflinePackageFile {
  format: string;
  players: import('@/lib/swiss-types').SwissTournamentPlayer[];
}

interface PgnImportFeedback {
  plan: import('@/lib/swiss-types').SwissPgnImportPlan;
  imported: number;
  updateFailures: number;
  skippedOverwrites: number;
}

const bodyOfHtml = (html: string): string => {
  const match = /<body[^>]*>([\s\S]*)<\/body>/i.exec(html);
  return match?.[1] ?? html;
};

const roundDependentPrintKinds = new Set([
  'pairing-sheet',
  'result-slips',
  'pairings',
  'results',
  'match-cards',
]);

const templateRound = (kind: string, round: number): number | undefined =>
  roundDependentPrintKinds.has(kind) ? round : undefined;

export const ReportsView: FC<ReportsViewProps> = ({
  tournament,
  participants,
  matches,
  groups,
}) => {
  const { t } = useI18n();
  const { updateMatch, updateParticipant, createParticipant, createMatch } =
    useData();
  const printTemplateStore = usePrintTemplateStore();
  const chessResultsHtmlInputRef = useRef<HTMLInputElement>(null);
  const pgnInputRef = useRef<HTMLInputElement>(null);
  const offlineInputRef = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [pgnLenient, setPgnLenient] = useState(false);
  const [pgnOverwrite, setPgnOverwrite] = useState(false);
  const [pgnFeedback, setPgnFeedback] = useState<PgnImportFeedback | null>(
    null
  );
  const [chessResultsNumber, setChessResultsNumber] = useState('');
  const [chessResultsSecurityId, setChessResultsSecurityId] = useState('');
  const latestRound = matches.reduce((max, m) => Math.max(max, m.round), 1);
  const [chessResultsRound, setChessResultsRound] = useState(
    String(latestRound)
  );
  const [printRound, setPrintRound] = useState(String(latestRound));
  const [adminKind, setAdminKind] =
    useState<import('@/lib/swiss').SwissAdminReportKind>('cross-table');
  const [ecfEventCode, setEcfEventCode] = useState('');
  const [ecfResultsOfficer, setEcfResultsOfficer] = useState(
    tournament.chiefArbiter ?? ''
  );
  const [ecfResultsOfficerAddress, setEcfResultsOfficerAddress] = useState('');
  const [ecfTreasurer, setEcfTreasurer] = useState('');
  const [ecfTreasurerAddress, setEcfTreasurerAddress] = useState('');
  const [knsbContact, setKnsbContact] = useState(tournament.chiefArbiter ?? '');
  const [icuWebsite, setIcuWebsite] = useState('');
  const [uscfEventId, setUscfEventId] = useState('');
  const [uscfAffiliateId, setUscfAffiliateId] = useState('');
  const [uscfState, setUscfState] = useState('');
  const [uscfZipCode, setUscfZipCode] = useState('');
  const [uscfCountry, setUscfCountry] = useState('USA');
  const [uscfChiefTdId, setUscfChiefTdId] = useState('');
  const [uscfAssistantTdId, setUscfAssistantTdId] = useState('');
  const [uscfRatingSystem, setUscfRatingSystem] = useState<'R' | 'D' | 'Q'>(
    'R'
  );
  const [uscfSectionType, setUscfSectionType] = useState<'N' | 'P' | 'J' | 'S'>(
    'N'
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
      const raw = await swissReport(
        tournament,
        format,
        participants,
        matches,
        'html',
        groupName
      );
      const report = await applyPrintTemplate(raw, 'html', 'html');
      downloadFile(report, `${base}-report.html`, 'text/html;charset=utf-8');
    });

  const exportExcel = (): Promise<void> =>
    run('excel', async () => {
      const raw = await swissReport(
        tournament,
        format,
        participants,
        matches,
        'excel',
        groupName
      );
      const report = await applyPrintTemplate(raw, 'html', 'html');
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

  const exportPrizeAllocation = (): Promise<void> =>
    run('prize-allocation', async () => {
      const allocation = await swissPrizeAllocation(
        tournament,
        format,
        participants,
        matches,
        groupName
      );
      downloadFile(
        JSON.stringify(allocation, null, 2),
        `${base}-prize-allocation.json`,
        'application/json;charset=utf-8'
      );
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
    const raw = await swissPrintLayout(
      tournament,
      format,
      participants,
      matches,
      kind,
      round,
      groupName
    );
    const html = await applyPrintTemplate(raw, kind, kind, round);
    return { html, round };
  };

  const previewDocument = (html: string): string => {
    if (html.includes('print-toolbar')) return html;
    const toolbar =
      '<div class="print-toolbar" style="text-align:right;margin:0 0 10px"><button type="button" onclick="window.print()" style="border:1px solid #555;background:#f5f5f5;padding:6px 12px">Print</button></div>';
    const printHide =
      '<style>@media print{.print-toolbar{display:none}}</style>';
    let out = html.includes('</head>')
      ? html.replace('</head>', `${printHide}</head>`)
      : `${printHide}${html}`;
    if (out.includes('<body>'))
      return out.replace('<body>', `<body>${toolbar}`);
    const bodyMatch = /<body[^>]*>/i.exec(out);
    if (bodyMatch) {
      out = out.replace(bodyMatch[0], `${bodyMatch[0]}${toolbar}`);
    }
    return out;
  };

  const openPrintable = (html: string): void => {
    const win = window.open('', '_blank');
    if (!win) throw new Error('Popup blocked');
    win.opener = null;
    win.document.open();
    win.document.write(previewDocument(html));
    win.document.close();
    win.focus();
    // The opened document is a real print preview. The user explicitly starts
    // the browser print dialog from its toolbar after checking pagination and
    // template output.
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

  const exportKnsb = (): Promise<void> =>
    run('knsb', async () => {
      const text = await swissKnsbReport(
        tournament,
        format,
        participants,
        matches,
        { contact: knsbContact },
        groupName
      );
      downloadFile(text, `${base}-knsb.txt`, 'text/plain;charset=utf-8');
    });

  const exportIcu = (): Promise<void> =>
    run('icu', async () => {
      const text = await swissIcuReport(
        tournament,
        format,
        participants,
        matches,
        { website: icuWebsite },
        groupName
      );
      downloadFile(text, `${base}-icu.csv`, 'text/csv;charset=utf-8');
    });

  const exportUscf = (): Promise<void> =>
    run('uscf', async () => {
      const zip = await swissUscfReportZip(
        tournament,
        format,
        participants,
        matches,
        {
          eventId: uscfEventId,
          affiliateId: uscfAffiliateId,
          state: uscfState,
          zipCode: uscfZipCode,
          country: uscfCountry,
          chiefTdId: uscfChiefTdId,
          assistantTdId: uscfAssistantTdId,
          ratingSystem: uscfRatingSystem,
          sectionType: uscfSectionType,
        },
        groupName
      );
      downloadFile(
        new Blob([zip.slice().buffer as ArrayBuffer], {
          type: 'application/zip',
        }),
        `${base}-uscf-dbf.zip`,
        'application/zip'
      );
    });

  const exportSmXml = (kind: 'players' | 'results'): Promise<void> =>
    run(`sm-${kind}`, async () => {
      const xml = await swissManagerXml(
        format,
        participants,
        matches,
        kind,
        groupName,
        tournament.teamPoints ?? 'matchpoints'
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

  const printTemplateContext = (
    report: string,
    round?: number,
    suppressHeaderFooter = false
  ): import('@/lib/swiss-types').SwissPrintTemplateContext => ({
    tournament: tournament.name,
    report,
    round: round ?? null,
    date: tournament.startDate
      ? new Date(tournament.startDate)
          .toISOString()
          .slice(0, 10)
          .replaceAll('-', '/')
      : '',
    site: tournament.city ?? tournament.venue ?? '',
    generated: new Date().toISOString().slice(0, 10),
    suppress_header_footer: suppressHeaderFooter,
  });

  const applyPrintTemplate = async (
    html: string,
    kind: string,
    report: string,
    round?: number,
    suppressHeaderFooter = false
  ): Promise<string> =>
    swissApplyPrintTemplate(
      html,
      printTemplateStore.resolveTemplate(kind),
      printTemplateContext(report, round, suppressHeaderFooter)
    );

  const previewPrintTemplate = async (
    template: StoredPrintTemplate
  ): Promise<void> =>
    run('print-template-preview', async () => {
      const round = printRoundNumber();
      const raw = await swissAdminReport(
        tournament,
        format,
        participants,
        matches,
        adminKind,
        round,
        groupName
      );
      const html = await swissApplyPrintTemplate(
        raw,
        template,
        printTemplateContext(adminKind, templateRound(adminKind, round))
      );
      openPrintable(html);
    });

  const adminReportHtml = async (
    kind: import('@/lib/swiss').SwissAdminReportKind,
    suppressHeaderFooter = false
  ): Promise<string> => {
    const round = printRoundNumber();
    const raw = await swissAdminReport(
      tournament,
      format,
      participants,
      matches,
      kind,
      round,
      groupName
    );
    return applyPrintTemplate(
      raw,
      kind,
      kind,
      templateRound(kind, round),
      suppressHeaderFooter
    );
  };

  const downloadAdminReport = (): Promise<void> =>
    run('admin-report', async () => {
      const html = await adminReportHtml(adminKind);
      downloadFile(
        html,
        `${base}-${adminKind}.html`,
        'text/html;charset=utf-8'
      );
    });

  const printAdminReport = (): Promise<void> =>
    run('print-admin-report', async () => {
      openPrintable(await adminReportHtml(adminKind));
    });

  const printBatchReports = (): Promise<void> =>
    run('print-batch', async () => {
      const kinds: import('@/lib/swiss').SwissAdminReportKind[] = [
        'alphabetical',
        'starting-rank',
        'pairings',
        'results',
        'cross-table',
        'round-robin-cross-table',
        'match-cards',
        'category-prizes',
        'money-prizes',
        'prize-audit',
        'prize-certificates',
        'pairing-checklist',
        'team-composition',
        'board-performance',
        'team-validation',
        'title-norms',
      ];
      const reports: string[] = [];
      for (const kind of kinds) {
        reports.push(bodyOfHtml(await adminReportHtml(kind, true)));
      }
      const batchTemplate = printTemplateStore.resolveTemplate('batch');
      const pageBreaks = batchTemplate.page_breaks.batch_reports;
      const raw = `<!doctype html><html><head><meta charset="utf-8"><title>${base} batch reports</title><style>body{font-family:system-ui,sans-serif;margin:10mm}table{border-collapse:collapse;width:100%;margin:8px 0 18px}th,td{border:1px solid #999;padding:4px 6px;font-size:11px}th{background:#e9eef5}.batch-page{page-break-before:always}.card{display:inline-block;vertical-align:top;width:48%;min-width:300px;border:1px solid #333;margin:5px;padding:10px;page-break-inside:avoid}@media print{@page{size:A4 landscape;margin:9mm}thead{display:table-header-group}tr,.card{page-break-inside:avoid}}</style></head><body>${reports
        .map((body, index) =>
          index === 0 || !pageBreaks
            ? body
            : `<div class="batch-page">${body}</div>`
        )
        .join('')}</body></html>`;
      openPrintable(
        await swissApplyPrintTemplate(
          raw,
          batchTemplate,
          printTemplateContext('batch')
        )
      );
    });

  const importPgn = async (
    event: React.ChangeEvent<HTMLInputElement>
  ): Promise<void> => {
    const file = event.target.files?.[0];
    if (!file) return;
    await run('pgn-import', async () => {
      const input = await readFileAsText(file);
      const plan = await swissPlanPgnImport(
        participants,
        matches,
        input,
        pgnLenient,
        groupName
      );
      if (plan.total_games === 0) {
        throw new Error('No PGN games found in the selected file');
      }
      let imported = 0;
      let updateFailures = 0;
      let skippedOverwrites = 0;
      for (const item of plan.items) {
        if (item.status !== 'ready' || !item.movetext.trim()) continue;
        if (item.overwrite_existing && !pgnOverwrite) {
          skippedOverwrites += 1;
          continue;
        }
        const white =
          typeof item.white_id === 'number'
            ? participants[item.white_id - 1]
            : undefined;
        const black =
          typeof item.black_id === 'number'
            ? participants[item.black_id - 1]
            : undefined;
        if (!white || !black) {
          updateFailures += 1;
          continue;
        }
        const match = matches.find(
          (candidate) =>
            candidate.round === item.target_round &&
            candidate.participant1Id === white.id &&
            candidate.participant2Id === black.id
        );
        if (!match) {
          updateFailures += 1;
          continue;
        }
        try {
          if ((match.movesPgn ?? '') !== item.movetext) {
            await updateMatch({ ...match, movesPgn: item.movetext });
          }
          imported += 1;
        } catch {
          updateFailures += 1;
        }
      }
      const adjusted = await swissAdjustPgn(
        tournament,
        format,
        participants,
        matches,
        input,
        false,
        groupName
      );
      downloadFile(
        adjusted,
        `${base}-adjusted.pgn`,
        'application/x-chess-pgn;charset=utf-8'
      );
      setPgnFeedback({ plan, imported, updateFailures, skippedOverwrites });
      setNotice(
        t('tournament.pgnImportDone', {
          count: String(imported),
          games: String(plan.total_games),
        })
      );
    });
    if (pgnInputRef.current) pgnInputRef.current.value = '';
  };

  const exportOfflinePackage = (): Promise<void> =>
    run('offline-export', async () => {
      const pkg = await swissOfflinePackage(
        tournament,
        format,
        participants,
        matches,
        groupName
      );
      downloadFile(
        pkg,
        `${base}-offline-state.json`,
        'application/json;charset=utf-8'
      );
    });

  const importOfflinePackage = async (
    event: React.ChangeEvent<HTMLInputElement>
  ): Promise<void> => {
    const file = event.target.files?.[0];
    if (!file) return;
    await run('offline-import', async () => {
      const remote = JSON.parse(
        await readFileAsText(file)
      ) as OfflinePackageFile;
      if (remote.format !== 'openswissmanager-offline-tournament') {
        throw new Error('Not an OpenSwissManager offline tournament package');
      }
      const local = JSON.parse(
        await swissOfflinePackage(
          tournament,
          format,
          participants,
          matches,
          groupName
        )
      ) as OfflinePackageFile;
      const mergedPlayers = await swissOfflineMerge({
        local: local.players,
        remote: remote.players,
      });
      let updatedGames = 0;
      let updatedPlayers = 0;
      // swiss-core merge output uses 1-based positional player ids. Build a
      // position map first (instead of mutating the React props array) so
      // newly created remote players can reference each other in either order.
      const participantByPosition = new Map<number, Participant>();
      participants.forEach((participant, index) => {
        participantByPosition.set(index + 1, participant);
      });

      for (const mergedPlayer of mergedPlayers) {
        let participant = participantByPosition.get(mergedPlayer.player.id);
        const remoteRosterPlayers = (mergedPlayer.player.roster ?? []).map(
          teamPlayerFromSwiss
        );
        if (!participant) {
          participant = await createParticipant({
            tournamentId: tournament.id,
            name: mergedPlayer.player.name,
            seed: mergedPlayer.player.seed ?? participants.length + 1,
            title: mergedPlayer.player.title ?? undefined,
            rating: mergedPlayer.player.rating ?? undefined,
            fideId: mergedPlayer.player.fide_id ?? undefined,
            federation: mergedPlayer.player.federation ?? undefined,
            sex: mergedPlayer.player.sex ?? undefined,
            birthDate: mergedPlayer.player.birth_date ?? undefined,
            club: mergedPlayer.player.club ?? undefined,
            nationalId: mergedPlayer.player.national_id ?? undefined,
            chessResultsUid: mergedPlayer.player.chess_results_uid ?? undefined,
            familyName: mergedPlayer.player.family_name ?? undefined,
            givenName: mergedPlayer.player.given_name ?? undefined,
            shortName: mergedPlayer.player.short_name ?? undefined,
            nationalRating: mergedPlayer.player.national_rating ?? undefined,
            kFactor: mergedPlayer.player.k_factor ?? undefined,
            playerType: mergedPlayer.player.player_type ?? undefined,
            clubNumber: mergedPlayer.player.club_number ?? undefined,
            clubName: mergedPlayer.player.club_name ?? undefined,
            boardNumber: mergedPlayer.player.board_number ?? undefined,
            teamNumber: mergedPlayer.player.team_number ?? undefined,
            rankCorrection: mergedPlayer.player.rank_correction ?? undefined,
            additionalPoints:
              mergedPlayer.player.additional_points ?? undefined,
            pairingOrder: mergedPlayer.player.pairing_order ?? undefined,
            playerStatus: mergedPlayer.player.status ?? undefined,
            rosterPlayers:
              remoteRosterPlayers.length > 0 ? remoteRosterPlayers : undefined,
            roster:
              remoteRosterPlayers.length > 0
                ? remoteRosterPlayers.map((player) => player.name)
                : undefined,
            source: mergedPlayer.player.source ?? 'offline-package',
          });
          participantByPosition.set(mergedPlayer.player.id, participant);
          updatedPlayers += 1;
          continue;
        }
        const existingParticipant = participant;
        const mergedRosterPlayers = mergeTeamRosters(
          teamRoster(existingParticipant),
          remoteRosterPlayers
        );
        // Offline copies are synchronized conservatively: existing local
        // values win, while metadata absent locally is filled from the remote
        // package. This mirrors swiss-core's merge_players semantics.
        const patch: Partial<Participant> = {
          title:
            existingParticipant.title ?? mergedPlayer.player.title ?? undefined,
          rating:
            existingParticipant.rating ??
            mergedPlayer.player.rating ??
            undefined,
          fideId:
            existingParticipant.fideId ??
            mergedPlayer.player.fide_id ??
            undefined,
          federation:
            existingParticipant.federation ??
            mergedPlayer.player.federation ??
            undefined,
          sex: existingParticipant.sex ?? mergedPlayer.player.sex ?? undefined,
          birthDate:
            existingParticipant.birthDate ??
            mergedPlayer.player.birth_date ??
            undefined,
          club:
            existingParticipant.club ?? mergedPlayer.player.club ?? undefined,
          nationalId:
            existingParticipant.nationalId ??
            mergedPlayer.player.national_id ??
            undefined,
          chessResultsUid:
            existingParticipant.chessResultsUid ??
            mergedPlayer.player.chess_results_uid ??
            undefined,
          familyName:
            existingParticipant.familyName ??
            mergedPlayer.player.family_name ??
            undefined,
          givenName:
            existingParticipant.givenName ??
            mergedPlayer.player.given_name ??
            undefined,
          shortName:
            existingParticipant.shortName ??
            mergedPlayer.player.short_name ??
            undefined,
          nationalRating:
            existingParticipant.nationalRating ??
            mergedPlayer.player.national_rating ??
            undefined,
          kFactor:
            existingParticipant.kFactor ??
            mergedPlayer.player.k_factor ??
            undefined,
          playerType:
            existingParticipant.playerType ??
            mergedPlayer.player.player_type ??
            undefined,
          clubNumber:
            existingParticipant.clubNumber ??
            mergedPlayer.player.club_number ??
            undefined,
          clubName:
            existingParticipant.clubName ??
            mergedPlayer.player.club_name ??
            undefined,
          boardNumber:
            existingParticipant.boardNumber ??
            mergedPlayer.player.board_number ??
            undefined,
          teamNumber:
            existingParticipant.teamNumber ??
            mergedPlayer.player.team_number ??
            undefined,
          rankCorrection:
            existingParticipant.rankCorrection ??
            mergedPlayer.player.rank_correction ??
            undefined,
          additionalPoints:
            existingParticipant.additionalPoints ??
            mergedPlayer.player.additional_points ??
            undefined,
          pairingOrder:
            existingParticipant.pairingOrder ??
            mergedPlayer.player.pairing_order ??
            undefined,
          playerStatus:
            existingParticipant.playerStatus ??
            mergedPlayer.player.status ??
            undefined,
          rosterPlayers:
            mergedRosterPlayers.length > 0 ? mergedRosterPlayers : undefined,
          roster:
            mergedRosterPlayers.length > 0
              ? mergedRosterPlayers.map((player) => player.name)
              : undefined,
          source:
            existingParticipant.source ??
            mergedPlayer.player.source ??
            undefined,
        };
        const changed = Object.entries(patch).some(([key, value]) => {
          const current = existingParticipant[key as keyof Participant];
          if (key === 'rosterPlayers' || key === 'roster') {
            return (
              value !== undefined &&
              JSON.stringify(current ?? null) !== JSON.stringify(value)
            );
          }
          return value !== undefined && current == null;
        });
        if (changed) {
          participant = await updateParticipant({
            ...existingParticipant,
            ...patch,
          });
          participantByPosition.set(mergedPlayer.player.id, participant);
          updatedPlayers += 1;
        }
      }

      const isTeam =
        tournament.format === 'team-swiss' ||
        tournament.format === 'team-round-robin';
      const teamMatchPoints = isTeam && tournament.teamPoints !== 'gamepoints';
      const matchPointWin = teamMatchPoints ? 2 : 1;
      const fallbackDrawPoints = teamMatchPoints ? 1 : 0.5;
      const localMatches = [...matches];
      const mergedById = new Map(
        mergedPlayers.map((player) => [player.player.id, player])
      );

      for (const mergedPlayer of mergedPlayers) {
        const participant = participantByPosition.get(mergedPlayer.player.id);
        if (!participant) continue;
        for (const game of mergedPlayer.games) {
          // Game records are symmetric. Processing only White records avoids
          // double-entry while still covering both ordinary pairings and byes
          // (which are stored as a White record with opponent -1).
          if (game.color !== 'White') continue;
          const black =
            game.opponent_id >= 0
              ? participantByPosition.get(game.opponent_id)
              : undefined;
          if (game.opponent_id >= 0 && !black) continue;
          let match = localMatches.find(
            (candidate) =>
              candidate.round === game.round &&
              candidate.participant1Id === participant.id &&
              candidate.participant2Id === (black?.id ?? null)
          );
          if (!match) {
            // A synchronizing arbiter may have paired a round on another
            // computer before copying the package. Recreate pairings missing
            // locally instead of silently dropping their results.
            match = await createMatch({
              tournamentId: tournament.id,
              round: game.round,
              participant1Id: participant.id,
              participant2Id: black?.id ?? null,
              participant1Score: null,
              participant2Score: null,
              winnerId: null,
              status: 'scheduled',
            });
            localMatches.push(match);
          }
          // Read the opponent's corresponding record so game-point team
          // matches keep their real board-score aggregate instead of guessing
          // a 1/0 result.
          const opponentPlayer =
            game.opponent_id >= 0
              ? mergedById.get(game.opponent_id)
              : undefined;
          const opponentGame = opponentPlayer?.games.find(
            (candidate) =>
              candidate.round === game.round &&
              candidate.opponent_id === mergedPlayer.player.id
          );
          const opponentPoints =
            game.opponent_id >= 0 ? opponentGame?.points : null;
          const draw =
            game.kind === 'double_forfeit' ||
            (opponentPoints != null
              ? Math.abs(game.points - opponentPoints) < 0.001
              : game.points === fallbackDrawPoints);
          const blackWins =
            opponentPoints != null
              ? game.points < opponentPoints
              : game.points === 0 && game.opponent_id >= 0;
          const fallbackOpponentPoints = draw
            ? game.points
            : blackWins
              ? matchPointWin
              : 0;
          const isResult = game.kind !== 'pending';
          const unplayed =
            game.kind === 'white_forfeit_win' ||
            game.kind === 'black_forfeit_win' ||
            game.kind === 'double_forfeit';
          // In match-point team tournaments swiss-core game points are 2/1/0,
          // while desktop match rows display the board-score aggregate. The
          // authoritative color-accurate board sheet can reconstruct that
          // aggregate exactly for both teams.
          const boardTotals = game.board_games?.length
            ? teamBoardTotals(game.board_games)
            : null;
          const updated = await updateMatch({
            ...match,
            movesPgn: match.movesPgn ?? game.moves ?? undefined,
            sets:
              isResult && black && game.board_games?.length
                ? mergeBoardSets(
                    match.sets,
                    game.board_games,
                    participant,
                    black
                  )
                : match.sets,
            participant1Score: isResult
              ? (boardTotals?.first ?? game.points)
              : match.participant1Score,
            participant2Score: isResult
              ? game.opponent_id >= 0
                ? (boardTotals?.second ??
                  opponentPoints ??
                  fallbackOpponentPoints)
                : 0
              : match.participant2Score,
            winnerId: !isResult
              ? match.winnerId
              : draw || game.kind === 'double_forfeit'
                ? null
                : blackWins
                  ? (black?.id ?? null)
                  : participant.id,
            status: isResult
              ? unplayed
                ? 'walkover'
                : 'completed'
              : match.status,
          });
          const existingIndex = localMatches.findIndex(
            (m) => m.id === updated.id
          );
          if (existingIndex >= 0) localMatches[existingIndex] = updated;
          updatedGames += 1;
        }
      }
      setNotice(
        t('tournament.offlineImportDone', {
          games: String(updatedGames),
          players: String(updatedPlayers),
        })
      );
    });
    if (offlineInputRef.current) offlineInputRef.current.value = '';
  };

  const printReport = (): Promise<void> =>
    run('print', async () => {
      const raw = await swissReport(
        tournament,
        format,
        participants,
        matches,
        'html',
        groupName
      );
      openPrintable(await applyPrintTemplate(raw, 'html', 'html'));
    });

  const adminKinds: {
    kind: import('@/lib/swiss').SwissAdminReportKind;
    label: Parameters<typeof t>[0];
  }[] = [
    { kind: 'alphabetical', label: 'tournament.report.alphabetical' },
    { kind: 'starting-rank', label: 'tournament.report.starting-rank' },
    { kind: 'pairings', label: 'tournament.report.pairings' },
    { kind: 'results', label: 'tournament.report.results' },
    { kind: 'cross-table', label: 'tournament.report.cross-table' },
    {
      kind: 'round-robin-cross-table',
      label: 'tournament.report.round-robin-cross-table',
    },
    { kind: 'match-cards', label: 'tournament.report.match-cards' },
    { kind: 'category-prizes', label: 'tournament.report.category-prizes' },
    { kind: 'money-prizes', label: 'tournament.report.money-prizes' },
    { kind: 'prize-audit', label: 'tournament.report.prize-audit' },
    {
      kind: 'prize-certificates',
      label: 'tournament.report.prize-certificates',
    },
    { kind: 'pairing-checklist', label: 'tournament.report.pairing-checklist' },
    { kind: 'team-composition', label: 'tournament.report.team-composition' },
    { kind: 'board-performance', label: 'tournament.report.board-performance' },
    { kind: 'team-validation', label: 'tournament.report.team-validation' },
    { kind: 'title-norms', label: 'tournament.report.title-norms' },
  ];

  const printTemplateKinds = [
    ...adminKinds.map(({ kind, label }) => ({ kind, label: t(label) })),
    { kind: 'batch', label: t('tournament.printBatch') },
    { kind: 'pairing-sheet', label: t('tournament.pairingSheet') },
    { kind: 'result-slips', label: t('tournament.resultSlips') },
    { kind: 'html', label: t('tournament.exportHtml') },
  ];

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
    {
      key: 'prize-allocation',
      label: 'tournament.exportPrizeAllocation',
      action: exportPrizeAllocation,
    },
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

        <div className="border-base-content/10 mt-4 rounded-xl border p-3">
          <h4 className="font-medium">
            {t('tournament.federationExportsTitle')}
          </h4>
          <p className="text-base-content/60 mt-1 mb-3 text-sm">
            {t('tournament.federationExportsDescription')}
          </p>

          <details className="border-base-content/10 rounded-lg border p-3">
            <summary className="cursor-pointer font-medium">
              {t('tournament.knsbTitle')}
            </summary>
            <p className="text-base-content/60 mt-2 mb-3 text-sm">
              {t('tournament.knsbDescription')}
            </p>
            <label className="form-control max-w-xl">
              <span className="label-text mb-1">
                {t('tournament.knsbContact')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={knsbContact}
                onChange={(event) => setKnsbContact(event.target.value)}
              />
            </label>
            <button
              onClick={() => void exportKnsb()}
              disabled={
                busy !== null ||
                participants.length === 0 ||
                !knsbContact.trim()
              }
              className="btn btn-outline btn-sm mt-3">
              {busy === 'knsb' ? (
                <span className="loading loading-spinner loading-xs" />
              ) : null}
              {t('tournament.exportKnsb')}
            </button>
          </details>

          <details className="border-base-content/10 mt-3 rounded-lg border p-3">
            <summary className="cursor-pointer font-medium">
              {t('tournament.icuTitle')}
            </summary>
            <p className="text-base-content/60 mt-2 mb-3 text-sm">
              {t('tournament.icuDescription')}
            </p>
            <label className="form-control max-w-xl">
              <span className="label-text mb-1">
                {t('tournament.icuWebsite')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={icuWebsite}
                onChange={(event) => setIcuWebsite(event.target.value)}
              />
            </label>
            <button
              onClick={() => void exportIcu()}
              disabled={
                busy !== null || participants.length === 0 || !icuWebsite.trim()
              }
              className="btn btn-outline btn-sm mt-3">
              {busy === 'icu' ? (
                <span className="loading loading-spinner loading-xs" />
              ) : null}
              {t('tournament.exportIcu')}
            </button>
          </details>

          <details className="border-base-content/10 mt-3 rounded-lg border p-3">
            <summary className="cursor-pointer font-medium">
              {t('tournament.uscfTitle')}
            </summary>
            <p className="text-base-content/60 mt-2 mb-3 text-sm">
              {t('tournament.uscfDescription')}
            </p>
            <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
              <label className="form-control">
                <span className="label-text mb-1">
                  {t('tournament.uscfEventId')}
                </span>
                <input
                  className="input input-bordered input-sm"
                  value={uscfEventId}
                  maxLength={12}
                  onChange={(event) => setUscfEventId(event.target.value)}
                />
              </label>
              <label className="form-control">
                <span className="label-text mb-1">
                  {t('tournament.uscfAffiliateId')}
                </span>
                <input
                  className="input input-bordered input-sm"
                  value={uscfAffiliateId}
                  maxLength={8}
                  onChange={(event) => setUscfAffiliateId(event.target.value)}
                />
              </label>
              <label className="form-control">
                <span className="label-text mb-1">
                  {t('tournament.uscfState')}
                </span>
                <input
                  className="input input-bordered input-sm"
                  value={uscfState}
                  maxLength={2}
                  onChange={(event) =>
                    setUscfState(event.target.value.toUpperCase())
                  }
                />
              </label>
              <label className="form-control">
                <span className="label-text mb-1">
                  {t('tournament.uscfZipCode')}
                </span>
                <input
                  className="input input-bordered input-sm"
                  value={uscfZipCode}
                  maxLength={10}
                  onChange={(event) => setUscfZipCode(event.target.value)}
                />
              </label>
              <label className="form-control">
                <span className="label-text mb-1">
                  {t('tournament.uscfCountry')}
                </span>
                <input
                  className="input input-bordered input-sm"
                  value={uscfCountry}
                  onChange={(event) => setUscfCountry(event.target.value)}
                />
              </label>
              <label className="form-control">
                <span className="label-text mb-1">
                  {t('tournament.uscfChiefTdId')}
                </span>
                <input
                  className="input input-bordered input-sm"
                  value={uscfChiefTdId}
                  maxLength={8}
                  onChange={(event) => setUscfChiefTdId(event.target.value)}
                />
              </label>
              <label className="form-control">
                <span className="label-text mb-1">
                  {t('tournament.uscfAssistantTdId')}
                </span>
                <input
                  className="input input-bordered input-sm"
                  value={uscfAssistantTdId}
                  maxLength={8}
                  onChange={(event) => setUscfAssistantTdId(event.target.value)}
                />
              </label>
              <div className="grid grid-cols-2 gap-3">
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.uscfRatingSystem')}
                  </span>
                  <select
                    className="select select-bordered select-sm"
                    value={uscfRatingSystem}
                    onChange={(event) =>
                      setUscfRatingSystem(event.target.value as 'R' | 'D' | 'Q')
                    }>
                    <option value="R">R</option>
                    <option value="D">D</option>
                    <option value="Q">Q</option>
                  </select>
                </label>
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.uscfSectionType')}
                  </span>
                  <select
                    className="select select-bordered select-sm"
                    value={uscfSectionType}
                    onChange={(event) =>
                      setUscfSectionType(
                        event.target.value as 'N' | 'P' | 'J' | 'S'
                      )
                    }>
                    <option value="N">N</option>
                    <option value="P">P</option>
                    <option value="J">J</option>
                    <option value="S">S</option>
                  </select>
                </label>
              </div>
            </div>
            <button
              onClick={() => void exportUscf()}
              disabled={
                busy !== null ||
                participants.length === 0 ||
                uscfEventId.trim().length !== 12 ||
                !uscfAffiliateId.trim() ||
                !uscfState.trim() ||
                !uscfZipCode.trim() ||
                !uscfCountry.trim() ||
                !uscfChiefTdId.trim()
              }
              className="btn btn-outline btn-sm mt-3">
              {busy === 'uscf' ? (
                <span className="loading loading-spinner loading-xs" />
              ) : null}
              {t('tournament.exportUscf')}
            </button>
          </details>
        </div>
      </div>

      <PrintTemplateEditor
        store={printTemplateStore}
        reportKinds={printTemplateKinds}
        activeKind={adminKind}
        onPreview={previewPrintTemplate}
      />

      <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
        <h3 className="mb-2 font-semibold">{t('tournament.adminReports')}</h3>
        <p className="text-base-content/60 mb-4 text-sm">
          {t('tournament.adminReportsHelp')}
        </p>
        <div className="mb-3 grid gap-3 md:grid-cols-2">
          <label className="form-control">
            <span className="label-text mb-1">
              {t('tournament.reportKind')}
            </span>
            <select
              className="select select-bordered select-sm"
              value={adminKind}
              onChange={(event) =>
                setAdminKind(
                  event.target
                    .value as import('@/lib/swiss').SwissAdminReportKind
                )
              }>
              {adminKinds.map(({ kind, label }) => (
                <option key={kind} value={kind}>
                  {t(label)}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            onClick={() => void downloadAdminReport()}
            disabled={busy !== null || participants.length === 0}
            className="btn btn-outline btn-sm">
            {busy === 'admin-report' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.downloadAdminReport')}
          </button>
          <button
            onClick={() => void printAdminReport()}
            disabled={busy !== null || participants.length === 0}
            className="btn btn-neutral btn-sm">
            {busy === 'print-admin-report' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.printAdminReport')}
          </button>
          <button
            onClick={() => void printBatchReports()}
            disabled={busy !== null || participants.length === 0}
            className="btn btn-primary btn-sm">
            {busy === 'print-batch' ? (
              <span className="loading loading-spinner loading-xs" />
            ) : null}
            {t('tournament.printBatch')}
          </button>
        </div>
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
      <div className="grid gap-4 lg:grid-cols-2">
        <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
          <h3 className="mb-2 font-semibold">{t('tournament.pgnWorkflow')}</h3>
          <p className="text-base-content/60 mb-4 text-sm">
            {t('tournament.pgnWorkflowHelp')}
          </p>
          <input
            ref={pgnInputRef}
            type="file"
            accept=".pgn,text/plain,application/x-chess-pgn"
            className="hidden"
            aria-label={t('tournament.importPgn')}
            onChange={(event) => void importPgn(event)}
          />
          <div className="mb-3 flex flex-wrap items-center gap-3">
            <button
              onClick={() => pgnInputRef.current?.click()}
              disabled={busy !== null || participants.length === 0}
              className="btn btn-outline btn-sm">
              {busy === 'pgn-import' ? (
                <span className="loading loading-spinner loading-xs" />
              ) : null}
              {t('tournament.importPgn')}
            </button>
            <label className="label cursor-pointer gap-2 py-0">
              <input
                type="checkbox"
                className="checkbox checkbox-sm"
                checked={pgnLenient}
                onChange={(event) => setPgnLenient(event.target.checked)}
              />
              <span className="label-text text-xs">
                {t('tournament.pgnLenientMode')}
              </span>
            </label>
            <label className="label cursor-pointer gap-2 py-0">
              <input
                type="checkbox"
                className="checkbox checkbox-sm"
                checked={pgnOverwrite}
                onChange={(event) => setPgnOverwrite(event.target.checked)}
              />
              <span className="label-text text-xs">
                {t('tournament.pgnOverwriteMode')}
              </span>
            </label>
          </div>
          {pgnFeedback ? (
            <div className="border-base-content/10 bg-base-100 rounded-xl border p-3 text-xs">
              <p className="font-semibold">
                {t('tournament.pgnValidationSummary', {
                  total: String(pgnFeedback.plan.total_games),
                  ready: String(pgnFeedback.plan.ready),
                  imported: String(pgnFeedback.imported),
                  invalid: String(pgnFeedback.plan.rejected_invalid),
                  mismatched: String(pgnFeedback.plan.rejected_mismatch),
                  duplicates: String(pgnFeedback.plan.duplicates),
                  noMovetext: String(pgnFeedback.plan.no_movetext),
                })}
                {pgnFeedback.skippedOverwrites > 0
                  ? t('tournament.pgnOverwriteSkipped', {
                      count: String(pgnFeedback.skippedOverwrites),
                    })
                  : ''}
                {pgnFeedback.updateFailures > 0
                  ? t('tournament.pgnLocalUpdateFailures', {
                      count: String(pgnFeedback.updateFailures),
                    })
                  : ''}
              </p>
              <div className="mt-2 max-h-56 overflow-auto">
                {pgnFeedback.plan.items.map((item) => (
                  <div
                    key={item.game_index}
                    className="border-base-content/10 border-t py-2 first:border-t-0">
                    <p>
                      <span className="font-medium">
                        {t('tournament.pgnGame')} {item.game_index + 1}:{' '}
                        {item.white} – {item.black}
                      </span>{' '}
                      <span className="badge badge-xs">
                        {item.status.replaceAll('_', ' ')}
                      </span>
                      {item.target_round ? (
                        <span>
                          {' '}
                          {t('common.round')} {item.target_round}
                        </span>
                      ) : null}
                      {item.overwrite_existing ? (
                        <span> ({t('tournament.pgnOverwriteExisting')})</span>
                      ) : null}
                    </p>
                    {item.reason ? (
                      <p className="text-base-content/70">{item.reason}</p>
                    ) : null}
                    {item.diagnostics.slice(0, 3).map((diagnostic, index) => (
                      <p
                        key={index}
                        className={
                          diagnostic.severity === 'error'
                            ? 'text-error'
                            : 'text-warning'
                        }>
                        {diagnostic.severity} {diagnostic.line}:
                        {diagnostic.column}
                        {diagnostic.context
                          ? ` [${diagnostic.context}]`
                          : ''}: {diagnostic.message}
                      </p>
                    ))}
                    {item.diagnostics.length > 3 ? (
                      <p className="text-base-content/60">
                        {t('tournament.pgnFurtherDiagnostics', {
                          count: String(item.diagnostics.length - 3),
                        })}
                      </p>
                    ) : null}
                  </div>
                ))}
              </div>
            </div>
          ) : null}
        </div>

        <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
          <h3 className="mb-2 font-semibold">{t('tournament.offlineState')}</h3>
          <p className="text-base-content/60 mb-4 text-sm">
            {t('tournament.offlineStateHelp')}
          </p>
          <div className="flex flex-wrap gap-2">
            <button
              onClick={() => void exportOfflinePackage()}
              disabled={busy !== null || participants.length === 0}
              className="btn btn-neutral btn-sm">
              {busy === 'offline-export' ? (
                <span className="loading loading-spinner loading-xs" />
              ) : null}
              {t('tournament.exportOffline')}
            </button>
            <input
              ref={offlineInputRef}
              type="file"
              accept=".json,application/json"
              className="hidden"
              aria-label={t('tournament.importOffline')}
              onChange={(event) => void importOfflinePackage(event)}
            />
            <button
              onClick={() => offlineInputRef.current?.click()}
              disabled={busy !== null || participants.length === 0}
              className="btn btn-outline btn-sm">
              {busy === 'offline-import' ? (
                <span className="loading loading-spinner loading-xs" />
              ) : null}
              {t('tournament.importOffline')}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
