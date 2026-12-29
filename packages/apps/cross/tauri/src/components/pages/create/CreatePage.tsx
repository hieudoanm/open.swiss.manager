'use client';

import type { FC } from 'react';
import { useState, useEffect, useCallback } from 'react';
import { useRouter } from 'next/navigation';
import { useData } from '@/providers/DataProvider';
import { FormatSelector } from './FormatSelector';
import { TiebreakerList } from './TiebreakerList';
import { getTemplates, saveTemplate, deleteTemplate } from '@/lib/templates';
import {
  DEFAULT_TIEBREAKERS,
  defaultTiebreakersForFormat,
  tiebreakersForFormat,
} from '@/lib/match-rules';
import { useI18n, type I18nKey } from '@/lib/i18n';
import {
  parseMoneyPrizes,
  parsePrizeObject,
  prizeDefinitionInvalid,
  prizeObjectTypesInvalid,
} from '@/lib/prizes';
import type {
  BestOf,
  DirectEncounterForfeitPolicy,
  MatchScoringRule,
  PrizeRedistribution,
  RatingCategory,
  RoundRobinWithdrawalPolicy,
  SwissAcceleration,
  Tiebreaker,
  UnplayedRoundPolicy,
  TournamentFormat,
  TournamentTemplate,
} from '@/types';

const maxParticipantOptions = [4, 8, 16, 32, 64, 128, 256, 500, 1000, 2000];
const bestOfOptions: BestOf[] = [1, 3, 5];
const scoringRuleKeys: Record<MatchScoringRule, I18nKey> = {
  standard: 'score.standard',
  sets: 'score.sets',
};

const scoringRuleOptions: MatchScoringRule[] = ['standard', 'sets'];

const listFromText = (input: string): string[] =>
  input
    .split(/[\n,]+/)
    .map((value) => value.trim())
    .filter(Boolean);

const optionalNumber = (value: string): number | undefined => {
  const parsed = Number(value.trim());
  return value.trim() && Number.isFinite(parsed) ? parsed : undefined;
};

const parseRatingCategories = (input: string): RatingCategory[] =>
  input
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const [name = '', min = '', max = '', types = '', lines = ''] = line
        .split('|')
        .map((part) => part.trim());
      return {
        name,
        min_rating: optionalNumber(min),
        max_rating: optionalNumber(max),
        types: listFromText(types),
        lines: optionalNumber(lines),
      };
    })
    .filter((category) => category.name);

interface UnplayedPolicySelectProps {
  label: I18nKey;
  value: UnplayedRoundPolicy;
  onChange: (value: UnplayedRoundPolicy) => void;
}

const UnplayedPolicySelect: FC<UnplayedPolicySelectProps> = ({
  label,
  value,
  onChange,
}) => {
  const { t } = useI18n();
  return (
    <div>
      <label className="text-sm font-medium">{t(label)}</label>
      <select
        value={value}
        onChange={(e) => onChange(e.target.value as UnplayedRoundPolicy)}
        className="select select-bordered w-full">
        <option value="fide2026">{t('create.unplayedFide')}</option>
        <option value="actual_opponent_score">
          {t('create.unplayedActual')}
        </option>
        <option value="exclude_unplayed">{t('create.unplayedExclude')}</option>
        <option value="exclude_byes">{t('create.unplayedExcludeByes')}</option>
        <option value="exclude_forfeits">
          {t('create.unplayedExcludeForfeits')}
        </option>
      </select>
    </div>
  );
};

export const CreatePage: FC = () => {
  const { t } = useI18n();
  const router = useRouter();
  const { createTournament } = useData();
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [format, setFormat] = useState<TournamentFormat>('swiss');
  const [maxParticipants, setMaxParticipants] = useState(16);
  const [startDate, setStartDate] = useState('');
  const [endDate, setEndDate] = useState('');
  const [rounds, setRounds] = useState(7);
  const [acceleration, setAcceleration] = useState<SwissAcceleration>('none');
  const [groups, setGroups] = useState(4);
  const [legs, setLegs] = useState(1);
  const [boardCount, setBoardCount] = useState(4);
  const [city, setCity] = useState('');
  const [tableCountText, setTableCountText] = useState('');
  const [federation, setFederation] = useState('');
  const [chiefArbiter, setChiefArbiter] = useState('');
  const [deputyArbiter, setDeputyArbiter] = useState('');
  const [timeControl, setTimeControl] = useState('');
  const [bestOf, setBestOf] = useState<BestOf>(1);
  const [scoringRule, setScoringRule] = useState<MatchScoringRule>('standard');
  const [thirdPlacePlayoff, setThirdPlacePlayoff] = useState(false);
  const [tiebreakers, setTiebreakers] =
    useState<Tiebreaker[]>(DEFAULT_TIEBREAKERS);
  const [buchholzUnplayed, setBuchholzUnplayed] =
    useState<UnplayedRoundPolicy>('fide2026');
  const [sonnebornUnplayed, setSonnebornUnplayed] =
    useState<UnplayedRoundPolicy>('fide2026');
  const [aobUnplayed, setAobUnplayed] =
    useState<UnplayedRoundPolicy>('fide2026');
  const [directEncounterForfeits, setDirectEncounterForfeits] =
    useState<DirectEncounterForfeitPolicy>('fide');
  const [roundRobinWithdrawals, setRoundRobinWithdrawals] =
    useState<RoundRobinWithdrawalPolicy>('status_markers');
  const [tiebreakWinPoints, setTiebreakWinPoints] = useState('');
  const [tiebreakDrawPoints, setTiebreakDrawPoints] = useState('');
  const [remarks, setRemarks] = useState('');
  const [sitesText, setSitesText] = useState('');
  const [roundDatesText, setRoundDatesText] = useState('');
  const [ageGroupsText, setAgeGroupsText] = useState('');
  const [cutoffDate, setCutoffDate] = useState('');
  const [byePoints, setByePoints] = useState('1');
  const [teamByePoints, setTeamByePoints] = useState('2');
  const [sorting, setSorting] = useState<'international' | 'national'>(
    'international'
  );
  const [checkBoardOrder, setCheckBoardOrder] = useState(false);
  const [teamPoints, setTeamPoints] = useState<'matchpoints' | 'gamepoints'>(
    'matchpoints'
  );
  const [statusline, setStatusline] = useState('');
  const [minGamesBoardList, setMinGamesBoardList] = useState('0');
  const [ratingCategoriesText, setRatingCategoriesText] = useState('');
  const [moneyPrizesText, setMoneyPrizesText] = useState('');
  const [onePrizePerPlayer, setOnePrizePerPlayer] = useState(false);
  const [prizeRedistribution, setPrizeRedistribution] =
    useState<PrizeRedistribution>('next_eligible');
  const [submitting, setSubmitting] = useState(false);
  const [templates, setTemplates] = useState<TournamentTemplate[]>([]);

  const reloadTemplates = useCallback(() => {
    setTemplates(getTemplates());
  }, []);

  useEffect(() => {
    reloadTemplates();
  }, [reloadTemplates]);

  const siteList = listFromText(sitesText);
  const roundDateList = listFromText(roundDatesText);
  const ageGroupList = listFromText(ageGroupsText);
  const ratingCategoryList = parseRatingCategories(ratingCategoriesText);
  const moneyPrizeList = parseMoneyPrizes(moneyPrizesText);
  const malformedPrizeJson = moneyPrizesText
    .split('\n')
    .map((line) => line.trim())
    .some(
      (line) =>
        line.startsWith('{') &&
        (parsePrizeObject(line) === null || prizeObjectTypesInvalid(line))
    );
  const prizeConfigurationInvalid =
    malformedPrizeJson || moneyPrizeList.some(prizeDefinitionInvalid);
  const parsedByePoints = optionalNumber(byePoints);
  const parsedTeamByePoints = optionalNumber(teamByePoints);
  const parsedMinGamesBoardList = optionalNumber(minGamesBoardList);
  const parsedTiebreakWinPoints = optionalNumber(tiebreakWinPoints);
  const parsedTiebreakDrawPoints = optionalNumber(tiebreakDrawPoints);
  const isTeamFormat = format === 'team-swiss' || format === 'team-round-robin';
  const gamePointScale = Math.max(1, boardCount);
  const defaultScaleWin = isTeamFormat
    ? teamPoints === 'gamepoints'
      ? gamePointScale
      : 2
    : 1;
  const defaultScaleDraw = isTeamFormat
    ? teamPoints === 'gamepoints'
      ? gamePointScale / 2
      : 1
    : 0.5;
  const effectiveScaleWin = parsedTiebreakWinPoints ?? defaultScaleWin;
  const effectiveScaleDraw = parsedTiebreakDrawPoints ?? defaultScaleDraw;
  const tiebreakScaleInvalid =
    (parsedTiebreakWinPoints !== undefined && parsedTiebreakWinPoints <= 0) ||
    (parsedTiebreakDrawPoints !== undefined && parsedTiebreakDrawPoints < 0) ||
    effectiveScaleDraw > effectiveScaleWin;
  const adminValues = {
    ...(remarks.trim() ? { remarks: remarks.trim() } : {}),
    ...(siteList.length ? { sites: siteList } : {}),
    ...(roundDateList.length ? { roundDates: roundDateList } : {}),
    ...(ageGroupList.length ? { ageGroups: ageGroupList } : {}),
    ...(cutoffDate ? { cutoffDate } : {}),
    ...(parsedByePoints !== undefined && parsedByePoints !== 1
      ? { byePoints: parsedByePoints }
      : {}),
    ...(parsedTeamByePoints !== undefined && parsedTeamByePoints !== 2
      ? { teamByePoints: parsedTeamByePoints }
      : {}),
    ...(sorting !== 'international' ? { sorting } : {}),
    ...(checkBoardOrder ? { checkBoardOrder } : {}),
    ...(teamPoints !== 'matchpoints' ? { teamPoints } : {}),
    tiebreakRules: {
      unplayed: {
        buchholz: buchholzUnplayed,
        sonneborn_berger: sonnebornUnplayed,
        average_opponent_buchholz: aobUnplayed,
      },
      direct_encounter_forfeits: directEncounterForfeits,
      round_robin_withdrawals: roundRobinWithdrawals,
      ...(parsedTiebreakWinPoints !== undefined
        ? { win_points: parsedTiebreakWinPoints }
        : {}),
      ...(parsedTiebreakDrawPoints !== undefined
        ? { draw_points: parsedTiebreakDrawPoints }
        : {}),
    },
    ...(statusline.trim() ? { statusline: statusline.trim() } : {}),
    ...(parsedMinGamesBoardList !== undefined && parsedMinGamesBoardList !== 0
      ? { minGamesBoardList: parsedMinGamesBoardList }
      : {}),
    ...(ratingCategoryList.length
      ? { ratingCategories: ratingCategoryList }
      : {}),
    ...(moneyPrizeList.length ? { moneyPrizes: moneyPrizeList } : {}),
    ...(onePrizePerPlayer || prizeRedistribution !== 'next_eligible'
      ? {
          prizeRules: {
            onePrizePerPlayer,
            redistribution: prizeRedistribution,
          },
        }
      : {}),
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || tiebreakScaleInvalid || prizeConfigurationInvalid) {
      return;
    }
    setSubmitting(true);
    await createTournament({
      name: name.trim(),
      description: description.trim(),
      format,
      status: 'draft',
      maxParticipants,
      startDate: startDate ? new Date(startDate).getTime() : undefined,
      endDate: endDate ? new Date(endDate).getTime() : undefined,
      city: city.trim() || undefined,
      tableCount:
        Number(tableCountText) > 0
          ? Math.floor(Number(tableCountText))
          : undefined,
      federation: federation.trim().toUpperCase() || undefined,
      chiefArbiter: chiefArbiter.trim() || undefined,
      deputyArbiter: deputyArbiter.trim() || undefined,
      timeControl: timeControl.trim() || undefined,
      rounds,
      acceleration,
      groups,
      legs,
      boardCount,
      bestOf,
      scoringRule,
      thirdPlacePlayoff,
      tiebreakers: tiebreakersForFormat(format, tiebreakers),
      ...adminValues,
    });
    router.push('/');
  };

  const handleFormatChange = (nextFormat: TournamentFormat): void => {
    setFormat(nextFormat);
    setTiebreakers((current) => {
      const previousDefault = defaultTiebreakersForFormat(format);
      const usesPreviousDefault =
        current.length === previousDefault.length &&
        current.every(
          (tiebreaker, index) => tiebreaker === previousDefault[index]
        );
      if (usesPreviousDefault) return defaultTiebreakersForFormat(nextFormat);
      return tiebreakersForFormat(nextFormat, current);
    });
    if (nextFormat === 'double-round-robin') {
      setLegs((current) => Math.max(2, current));
    } else if (
      nextFormat === 'round-robin' ||
      nextFormat === 'team-round-robin'
    ) {
      setLegs(1);
    }
  };

  const handleSaveTemplate = () => {
    if (!name.trim() || prizeConfigurationInvalid) return;
    saveTemplate({
      name: name.trim(),
      description: description.trim(),
      format,
      maxParticipants,
      bestOf,
      scoringRule,
      thirdPlacePlayoff,
      tiebreakers,
      rounds,
      acceleration,
      groups,
      legs,
      boardCount,
      ...adminValues,
    });
    reloadTemplates();
  };

  const handleUseTemplate = (template: TournamentTemplate) => {
    setName(template.name);
    setDescription(template.description);
    setFormat(template.format);
    setMaxParticipants(template.maxParticipants);
    setBestOf(template.bestOf ?? 1);
    setScoringRule(template.scoringRule ?? 'standard');
    setThirdPlacePlayoff(template.thirdPlacePlayoff ?? false);
    setTiebreakers(
      tiebreakersForFormat(
        template.format,
        template.tiebreakers ?? defaultTiebreakersForFormat(template.format)
      )
    );
    setRounds(template.rounds ?? 7);
    setAcceleration(template.acceleration ?? 'none');
    setGroups(template.groups ?? 4);
    setLegs(template.legs ?? 1);
    setBoardCount(template.boardCount ?? 4);
    setRemarks(template.remarks ?? '');
    setSitesText((template.sites ?? []).join('\n'));
    setRoundDatesText((template.roundDates ?? []).join('\n'));
    setAgeGroupsText((template.ageGroups ?? []).join('\n'));
    setCutoffDate(template.cutoffDate ?? '');
    setByePoints(String(template.byePoints ?? 1));
    setTeamByePoints(String(template.teamByePoints ?? 2));
    setSorting(template.sorting ?? 'international');
    setCheckBoardOrder(template.checkBoardOrder ?? false);
    setTeamPoints(template.teamPoints ?? 'matchpoints');
    setBuchholzUnplayed(
      template.tiebreakRules?.unplayed?.buchholz ?? 'fide2026'
    );
    setSonnebornUnplayed(
      template.tiebreakRules?.unplayed?.sonneborn_berger ?? 'fide2026'
    );
    setAobUnplayed(
      template.tiebreakRules?.unplayed?.average_opponent_buchholz ?? 'fide2026'
    );
    setDirectEncounterForfeits(
      template.tiebreakRules?.direct_encounter_forfeits ?? 'fide'
    );
    setRoundRobinWithdrawals(
      template.tiebreakRules?.round_robin_withdrawals ?? 'status_markers'
    );
    setTiebreakWinPoints(
      template.tiebreakRules?.win_points != null
        ? String(template.tiebreakRules.win_points)
        : ''
    );
    setTiebreakDrawPoints(
      template.tiebreakRules?.draw_points != null
        ? String(template.tiebreakRules.draw_points)
        : ''
    );
    setStatusline(template.statusline ?? '');
    setMinGamesBoardList(String(template.minGamesBoardList ?? 0));
    setRatingCategoriesText(
      (template.ratingCategories ?? [])
        .map((category) =>
          [
            category.name,
            category.min_rating ?? '',
            category.max_rating ?? '',
            (category.types ?? []).join(','),
            category.lines ?? '',
          ].join('|')
        )
        .join('\n')
    );
    setMoneyPrizesText(
      (template.moneyPrizes ?? [])
        .map((prize) => JSON.stringify(prize))
        .join('\n')
    );
    setOnePrizePerPlayer(template.prizeRules?.onePrizePerPlayer ?? false);
    setPrizeRedistribution(
      template.prizeRules?.redistribution ?? 'next_eligible'
    );
  };

  const handleDeleteTemplate = (id: string) => {
    deleteTemplate(id);
    reloadTemplates();
  };

  return (
    <div className="flex min-h-dvh flex-col">
      <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-6 sm:px-6">
        <form onSubmit={handleSubmit} className="flex flex-col gap-6">
          <fieldset className="border-base-content/20 rounded-xl border p-4">
            <legend className="px-2 text-sm font-medium">
              {t('create.basicInfo')}
            </legend>
            <div className="flex flex-col gap-4">
              <div>
                <label className="text-sm font-medium">
                  {t('common.name')}
                </label>
                <input
                  type="text"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder={t('create.name')}
                  className="input input-bordered w-full"
                  required
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('tournament.description')}
                </label>
                <textarea
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder={t('create.optionalDesc')}
                  className="textarea textarea-bordered w-full"
                  rows={3}
                />
              </div>
            </div>
          </fieldset>

          <fieldset className="border-base-content/20 rounded-xl border p-4">
            <legend className="px-2 text-sm font-medium">
              {t('create.format')}
            </legend>
            <FormatSelector value={format} onChange={handleFormatChange} />
          </fieldset>

          <fieldset className="border-base-content/20 rounded-xl border p-4">
            <legend className="px-2 text-sm font-medium">
              {t('create.participants')}
            </legend>
            <div className="flex flex-col gap-4">
              <div>
                <label className="text-sm font-medium">
                  {t('create.maxParticipants')}
                </label>
                <div className="mt-2 flex flex-wrap gap-2">
                  {maxParticipantOptions.map((n) => (
                    <button
                      key={n}
                      type="button"
                      onClick={() => setMaxParticipants(n)}
                      className={`btn btn-sm rounded-full ${
                        maxParticipants === n ? 'btn-primary' : 'btn-ghost'
                      }`}>
                      {n}
                    </button>
                  ))}
                </div>
              </div>
              <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                <div>
                  <label className="text-sm font-medium">
                    {t('create.startDate')}
                  </label>
                  <input
                    type="date"
                    value={startDate}
                    onChange={(e) => setStartDate(e.target.value)}
                    className="input input-bordered w-full"
                  />
                </div>
                <div>
                  <label className="text-sm font-medium">
                    {t('create.endDate')}
                  </label>
                  <input
                    type="date"
                    value={endDate}
                    onChange={(e) => setEndDate(e.target.value)}
                    className="input input-bordered w-full"
                  />
                </div>
              </div>
              <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
                {(format === 'swiss' || format === 'team-swiss') && (
                  <div>
                    <label className="text-sm font-medium">
                      {t('create.rounds')}
                    </label>
                    <input
                      type="number"
                      min={1}
                      max={23}
                      value={rounds}
                      onChange={(e) =>
                        setRounds(
                          Math.min(23, Math.max(1, Number(e.target.value) || 1))
                        )
                      }
                      className="input input-bordered w-full"
                    />
                  </div>
                )}
                {(format === 'swiss' || format === 'team-swiss') && (
                  <div>
                    <label className="text-sm font-medium">
                      {t('create.acceleration')}
                    </label>
                    <select
                      value={acceleration}
                      onChange={(e) =>
                        setAcceleration(e.target.value as SwissAcceleration)
                      }
                      className="select select-bordered w-full">
                      <option value="none">
                        {t('create.acceleration.none')}
                      </option>
                      <option value="baku">
                        {t('create.acceleration.baku')}
                      </option>
                    </select>
                  </div>
                )}
                {format === 'group-stage' && (
                  <div>
                    <label className="text-sm font-medium">
                      {t('create.groups')}
                    </label>
                    <input
                      type="number"
                      min={2}
                      max={16}
                      value={groups}
                      onChange={(e) =>
                        setGroups(
                          Math.min(16, Math.max(2, Number(e.target.value) || 2))
                        )
                      }
                      className="input input-bordered w-full"
                    />
                  </div>
                )}
                {(format === 'round-robin' ||
                  format === 'team-round-robin' ||
                  format === 'double-round-robin') && (
                  <div>
                    <label className="text-sm font-medium">
                      {t('create.legs')}
                    </label>
                    <input
                      type="number"
                      min={1}
                      max={4}
                      value={legs}
                      onChange={(e) =>
                        setLegs(
                          Math.min(4, Math.max(1, Number(e.target.value) || 1))
                        )
                      }
                      className="input input-bordered w-full"
                    />
                  </div>
                )}
                {(format === 'team-swiss' || format === 'team-round-robin') && (
                  <div>
                    <label className="text-sm font-medium">
                      {t('create.boardCount')}
                    </label>
                    <input
                      type="number"
                      min={2}
                      max={16}
                      value={boardCount}
                      onChange={(e) =>
                        setBoardCount(
                          Math.min(16, Math.max(2, Number(e.target.value) || 2))
                        )
                      }
                      className="input input-bordered w-full"
                    />
                  </div>
                )}
              </div>
            </div>
          </fieldset>

          <fieldset className="border-base-content/20 rounded-xl border p-4">
            <legend className="px-2 text-sm font-medium">
              {t('create.chessDetails')}
            </legend>
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              <div>
                <label className="text-sm font-medium">
                  {t('create.city')}
                </label>
                <input
                  type="text"
                  value={city}
                  onChange={(e) => setCity(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.tableCount')}
                </label>
                <input
                  type="number"
                  min={0}
                  value={tableCountText}
                  onChange={(e) => setTableCountText(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.federation')}
                </label>
                <input
                  type="text"
                  value={federation}
                  onChange={(e) => setFederation(e.target.value)}
                  maxLength={3}
                  className="input input-bordered w-full uppercase"
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.chiefArbiter')}
                </label>
                <input
                  type="text"
                  value={chiefArbiter}
                  onChange={(e) => setChiefArbiter(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.deputyArbiter')}
                </label>
                <input
                  type="text"
                  value={deputyArbiter}
                  onChange={(e) => setDeputyArbiter(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <div className="md:col-span-2">
                <label className="text-sm font-medium">
                  {t('create.timeControl')}
                </label>
                <input
                  type="text"
                  value={timeControl}
                  onChange={(e) => setTimeControl(e.target.value)}
                  placeholder="90/40+30+30"
                  className="input input-bordered w-full"
                />
              </div>
            </div>
          </fieldset>

          <fieldset className="border-base-content/20 rounded-xl border p-4">
            <legend className="px-2 text-sm font-medium">
              {t('create.administration')}
            </legend>
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
              <div>
                <label className="text-sm font-medium">
                  {t('create.sorting')}
                </label>
                <select
                  value={sorting}
                  onChange={(e) =>
                    setSorting(e.target.value as 'international' | 'national')
                  }
                  className="select select-bordered w-full">
                  <option value="international">
                    {t('create.sortingInternational')}
                  </option>
                  <option value="national">
                    {t('create.sortingNational')}
                  </option>
                </select>
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.teamPoints')}
                </label>
                <select
                  value={teamPoints}
                  onChange={(e) =>
                    setTeamPoints(
                      e.target.value as 'matchpoints' | 'gamepoints'
                    )
                  }
                  className="select select-bordered w-full">
                  <option value="matchpoints">
                    {t('create.teamMatchPoints')}
                  </option>
                  <option value="gamepoints">
                    {t('create.teamGamePoints')}
                  </option>
                </select>
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.cutoffDate')}
                </label>
                <input
                  type="date"
                  value={cutoffDate}
                  onChange={(e) => setCutoffDate(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.byePoints')}
                </label>
                <input
                  type="number"
                  min={0}
                  max={1}
                  step={0.5}
                  value={byePoints}
                  onChange={(e) => setByePoints(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.teamByePoints')}
                </label>
                <input
                  type="number"
                  min={0}
                  step={0.5}
                  value={teamByePoints}
                  onChange={(e) => setTeamByePoints(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.minGamesBoardList')}
                </label>
                <input
                  type="number"
                  min={0}
                  value={minGamesBoardList}
                  onChange={(e) => setMinGamesBoardList(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <label className="flex cursor-pointer items-center gap-2 md:col-span-2">
                <input
                  type="checkbox"
                  checked={checkBoardOrder}
                  onChange={(e) => setCheckBoardOrder(e.target.checked)}
                  className="checkbox checkbox-sm"
                />
                <span className="text-sm">{t('create.checkBoardOrder')}</span>
              </label>
              <div>
                <label className="text-sm font-medium">
                  {t('create.statusline')}
                </label>
                <input
                  type="text"
                  value={statusline}
                  onChange={(e) => setStatusline(e.target.value)}
                  className="input input-bordered w-full"
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.sites')}
                </label>
                <textarea
                  value={sitesText}
                  onChange={(e) => setSitesText(e.target.value)}
                  placeholder={t('create.listHint')}
                  className="textarea textarea-bordered w-full"
                  rows={2}
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.roundDates')}
                </label>
                <textarea
                  value={roundDatesText}
                  onChange={(e) => setRoundDatesText(e.target.value)}
                  placeholder={t('create.listHint')}
                  className="textarea textarea-bordered w-full"
                  rows={2}
                />
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('create.ageGroups')}
                </label>
                <textarea
                  value={ageGroupsText}
                  onChange={(e) => setAgeGroupsText(e.target.value)}
                  placeholder="U12, U20, S50"
                  className="textarea textarea-bordered w-full"
                  rows={2}
                />
              </div>
              <div className="md:col-span-2 lg:col-span-3">
                <label className="text-sm font-medium">
                  {t('create.remarks')}
                </label>
                <textarea
                  value={remarks}
                  onChange={(e) => setRemarks(e.target.value)}
                  className="textarea textarea-bordered w-full"
                  rows={2}
                />
              </div>
              <div className="md:col-span-2 lg:col-span-3">
                <label className="text-sm font-medium">
                  {t('create.ratingCategories')}
                </label>
                <textarea
                  value={ratingCategoriesText}
                  onChange={(e) => setRatingCategoriesText(e.target.value)}
                  placeholder={t('create.ratingCategoriesHint')}
                  className="textarea textarea-bordered w-full font-mono text-xs"
                  rows={3}
                />
              </div>
              <div className="md:col-span-2 lg:col-span-3">
                <label className="text-sm font-medium">
                  {t('create.moneyPrizes')}
                </label>
                <div className="mb-2 grid grid-cols-1 gap-2 md:grid-cols-2">
                  <label className="flex items-center gap-2 text-sm">
                    <input
                      type="checkbox"
                      checked={onePrizePerPlayer}
                      onChange={(e) => setOnePrizePerPlayer(e.target.checked)}
                      className="checkbox checkbox-sm"
                    />
                    {t('create.onePrizePerPlayer')}
                  </label>
                  <label className="flex items-center gap-2 text-sm">
                    <span>{t('create.prizeRedistribution')}</span>
                    <select
                      value={prizeRedistribution}
                      onChange={(e) =>
                        setPrizeRedistribution(
                          e.target.value as PrizeRedistribution
                        )
                      }
                      className="select select-bordered select-sm flex-1">
                      <option value="next_eligible">
                        {t('create.redistributeNextEligible')}
                      </option>
                      <option value="share_among_tied">
                        {t('create.redistributeShareAmongTied')}
                      </option>
                      <option value="unassigned">
                        {t('create.redistributeUnassigned')}
                      </option>
                    </select>
                  </label>
                </div>
                <textarea
                  value={moneyPrizesText}
                  onChange={(e) => setMoneyPrizesText(e.target.value)}
                  placeholder={t('create.moneyPrizesHint')}
                  className="textarea textarea-bordered w-full font-mono text-xs"
                  rows={4}
                />
              </div>
            </div>
          </fieldset>

          <fieldset className="border-base-content/20 rounded-xl border p-4">
            <legend className="px-2 text-sm font-medium">
              {t('create.matchRules')}
            </legend>
            <div className="flex flex-col gap-4">
              <div>
                <label className="text-sm font-medium">
                  {t('create.bestOf')}
                </label>
                <div className="mt-2 flex flex-wrap gap-2">
                  {bestOfOptions.map((n) => (
                    <button
                      key={n}
                      type="button"
                      onClick={() => setBestOf(n)}
                      className={`btn btn-sm rounded-full ${
                        bestOf === n ? 'btn-primary' : 'btn-ghost'
                      }`}>
                      {n === 1
                        ? t('create.singleMatch')
                        : `${t('create.bestOf')} ${n}`}
                    </button>
                  ))}
                </div>
              </div>
              <div>
                <label className="text-sm font-medium">
                  {t('tournament.scoring')}
                </label>
                <div className="mt-2 grid grid-cols-1 gap-2 md:grid-cols-2">
                  {scoringRuleOptions.map((rule) => (
                    <label
                      key={rule}
                      className={`border-base-content/20 flex cursor-pointer flex-col rounded-lg border p-2 transition-colors ${
                        scoringRule === rule
                          ? 'bg-primary/10 border-primary'
                          : 'hover:bg-base-200'
                      }`}>
                      <input
                        type="radio"
                        name="scoringRule"
                        value={rule}
                        checked={scoringRule === rule}
                        onChange={() => setScoringRule(rule)}
                        className="hidden"
                      />
                      <span className="text-sm">
                        {t(scoringRuleKeys[rule])}
                      </span>
                    </label>
                  ))}
                </div>
              </div>
              {format === 'single-elimination' && (
                <label className="flex cursor-pointer items-center gap-2">
                  <input
                    type="checkbox"
                    checked={thirdPlacePlayoff}
                    onChange={(e) => setThirdPlacePlayoff(e.target.checked)}
                    className="checkbox checkbox-sm"
                  />
                  <span className="text-sm">{t('create.thirdPlaceDesc')}</span>
                </label>
              )}
              <div>
                <label className="text-sm font-medium">
                  {t('create.tiebreakersPriority')}
                </label>
                <div className="mt-2">
                  <TiebreakerList
                    value={tiebreakersForFormat(format, tiebreakers)}
                    onChange={(next) =>
                      setTiebreakers(tiebreakersForFormat(format, next))
                    }
                    format={format}
                  />
                </div>
              </div>
              <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
                <UnplayedPolicySelect
                  label="create.buchholzUnplayed"
                  value={buchholzUnplayed}
                  onChange={setBuchholzUnplayed}
                />
                <UnplayedPolicySelect
                  label="create.sonnebornUnplayed"
                  value={sonnebornUnplayed}
                  onChange={setSonnebornUnplayed}
                />
                <UnplayedPolicySelect
                  label="create.aobUnplayed"
                  value={aobUnplayed}
                  onChange={setAobUnplayed}
                />
                <div>
                  <label className="text-sm font-medium">
                    {t('create.directEncounterForfeits')}
                  </label>
                  <select
                    value={directEncounterForfeits}
                    onChange={(e) =>
                      setDirectEncounterForfeits(
                        e.target.value as DirectEncounterForfeitPolicy
                      )
                    }
                    className="select select-bordered w-full">
                    <option value="fide">
                      {t('create.forfeitPolicyFide')}
                    </option>
                    <option value="include">
                      {t('create.forfeitPolicyInclude')}
                    </option>
                    <option value="exclude">
                      {t('create.forfeitPolicyExclude')}
                    </option>
                  </select>
                </div>
                <div>
                  <label className="text-sm font-medium">
                    {t('create.roundRobinWithdrawals')}
                  </label>
                  <select
                    value={roundRobinWithdrawals}
                    onChange={(e) =>
                      setRoundRobinWithdrawals(
                        e.target.value as RoundRobinWithdrawalPolicy
                      )
                    }
                    className="select select-bordered w-full">
                    <option value="status_markers">
                      {t('create.withdrawalStatusMarkers')}
                    </option>
                    <option value="count_normally">
                      {t('create.withdrawalCountNormally')}
                    </option>
                  </select>
                </div>
                <div>
                  <label className="text-sm font-medium">
                    {t('create.tiebreakWinPoints')}
                  </label>
                  <input
                    type="number"
                    min={0}
                    step={0.5}
                    value={tiebreakWinPoints}
                    onChange={(e) => setTiebreakWinPoints(e.target.value)}
                    placeholder={t('create.automatic')}
                    className="input input-bordered w-full"
                  />
                </div>
                <div>
                  <label className="text-sm font-medium">
                    {t('create.tiebreakDrawPoints')}
                  </label>
                  <input
                    type="number"
                    min={0}
                    step={0.5}
                    value={tiebreakDrawPoints}
                    onChange={(e) => setTiebreakDrawPoints(e.target.value)}
                    placeholder={t('create.automatic')}
                    className="input input-bordered w-full"
                  />
                </div>
              </div>
            </div>
          </fieldset>

          <fieldset className="border-base-content/20 rounded-xl border p-4">
            <legend className="px-2 text-sm font-medium">
              {t('create.templates')}
            </legend>
            <div className="flex flex-col gap-3">
              <button
                type="button"
                onClick={handleSaveTemplate}
                className="btn btn-neutral btn-sm w-fit"
                disabled={!name.trim() || prizeConfigurationInvalid}>
                {t('create.saveTemplate')}
              </button>

              {templates.length > 0 && (
                <div className="flex flex-col gap-2">
                  {templates.map((template) => (
                    <div
                      key={template.id}
                      className="border-base-content/10 flex items-center justify-between gap-2 rounded-xl border px-3 py-2">
                      <div className="min-w-0">
                        <div className="truncate text-sm font-medium">
                          {template.name}
                        </div>
                        <div className="text-base-content/50 truncate text-xs">
                          {template.format} · max {template.maxParticipants}
                        </div>
                      </div>
                      <div className="flex flex-shrink-0 gap-1">
                        <button
                          type="button"
                          onClick={() => handleUseTemplate(template)}
                          className="btn btn-neutral btn-xs">
                          {t('create.use')}
                        </button>
                        <button
                          type="button"
                          onClick={() => handleDeleteTemplate(template.id)}
                          className="btn btn-error btn-soft btn-xs">
                          {t('common.delete')}
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </fieldset>

          {tiebreakScaleInvalid && (
            <p role="alert" className="text-error text-sm">
              {t('create.invalidTiebreakScale')}
            </p>
          )}
          {prizeConfigurationInvalid && (
            <p role="alert" className="text-error text-sm">
              {t('create.invalidPrizeConfiguration')}
            </p>
          )}

          <div className="flex gap-3">
            <button
              type="button"
              onClick={() => router.back()}
              className="btn btn-neutral flex-1"
              disabled={submitting}>
              {t('common.cancel')}
            </button>
            <button
              type="submit"
              className="btn btn-primary flex-1"
              disabled={
                submitting ||
                !name.trim() ||
                tiebreakScaleInvalid ||
                prizeConfigurationInvalid
              }>
              {submitting ? (
                <span className="loading loading-spinner loading-sm" />
              ) : (
                t('create.submit')
              )}
            </button>
          </div>
        </form>
      </main>
    </div>
  );
};
