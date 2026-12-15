'use client';

import type { FC } from 'react';
import { useState, useEffect, useCallback } from 'react';
import { useRouter } from 'next/navigation';
import { useData } from '@/providers/DataProvider';
import { FormatSelector } from './FormatSelector';
import { TiebreakerList } from './TiebreakerList';
import { getTemplates, saveTemplate, deleteTemplate } from '@/lib/templates';
import { DEFAULT_TIEBREAKERS } from '@/lib/match-rules';
import { useI18n, type I18nKey } from '@/lib/i18n';
import type {
  BestOf,
  MatchScoringRule,
  SwissAcceleration,
  Tiebreaker,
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
  const [federation, setFederation] = useState('');
  const [chiefArbiter, setChiefArbiter] = useState('');
  const [deputyArbiter, setDeputyArbiter] = useState('');
  const [timeControl, setTimeControl] = useState('');
  const [bestOf, setBestOf] = useState<BestOf>(1);
  const [scoringRule, setScoringRule] = useState<MatchScoringRule>('standard');
  const [thirdPlacePlayoff, setThirdPlacePlayoff] = useState(false);
  const [tiebreakers, setTiebreakers] =
    useState<Tiebreaker[]>(DEFAULT_TIEBREAKERS);
  const [submitting, setSubmitting] = useState(false);
  const [templates, setTemplates] = useState<TournamentTemplate[]>([]);

  const reloadTemplates = useCallback(() => {
    setTemplates(getTemplates());
  }, []);

  useEffect(() => {
    reloadTemplates();
  }, [reloadTemplates]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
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
      tiebreakers,
    });
    router.push('/');
  };

  const handleFormatChange = (nextFormat: TournamentFormat): void => {
    setFormat(nextFormat);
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
    if (!name.trim()) return;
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
    setTiebreakers(template.tiebreakers ?? DEFAULT_TIEBREAKERS);
    setRounds(template.rounds ?? 7);
    setAcceleration(template.acceleration ?? 'none');
    setGroups(template.groups ?? 4);
    setLegs(template.legs ?? 1);
    setBoardCount(template.boardCount ?? 4);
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
                    value={tiebreakers}
                    onChange={setTiebreakers}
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
                disabled={!name.trim()}>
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
              disabled={submitting || !name.trim()}>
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
