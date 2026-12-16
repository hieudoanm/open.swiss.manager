import type { FC } from 'react';
import { useEffect, useState } from 'react';
import { useData } from '@/providers/DataProvider';
import { useI18n } from '@/lib/i18n';
import {
  moneyPrizesToText,
  parseMoneyPrizes,
  parsePrizeObject,
  prizeDefinitionInvalid,
  prizeObjectTypesInvalid,
} from '@/lib/prizes';
import type { PrizeRedistribution, Tournament } from '@/types';

interface PrizeConfigurationEditorProps {
  tournament: Tournament;
}

/** Post-creation prize administration. Manual allocations in particular are
 * often decided only after the final tie situation is known, so this editor
 * intentionally remains available beyond the creation wizard. */
export const PrizeConfigurationEditor: FC<PrizeConfigurationEditorProps> = ({
  tournament,
}) => {
  const { updateTournament } = useData();
  const { t } = useI18n();
  const [prizesText, setPrizesText] = useState('');
  const [onePrizePerPlayer, setOnePrizePerPlayer] = useState(false);
  const [prizeRedistribution, setPrizeRedistribution] =
    useState<PrizeRedistribution>('next_eligible');
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setPrizesText(moneyPrizesToText(tournament.moneyPrizes));
    setOnePrizePerPlayer(tournament.prizeRules?.onePrizePerPlayer ?? false);
    setPrizeRedistribution(
      tournament.prizeRules?.redistribution ?? 'next_eligible'
    );
  }, [tournament]);

  const prizes = parseMoneyPrizes(prizesText);
  const malformedPrizeJson = prizesText
    .split('\n')
    .map((line) => line.trim())
    .some(
      (line) =>
        line.startsWith('{') &&
        (parsePrizeObject(line) === null || prizeObjectTypesInvalid(line))
    );
  const invalid = malformedPrizeJson || prizes.some(prizeDefinitionInvalid);

  const save = async (): Promise<void> => {
    if (invalid) return;
    setSaving(true);
    try {
      await updateTournament({
        ...tournament,
        moneyPrizes: prizes.length ? prizes : undefined,
        prizeRules:
          onePrizePerPlayer || prizeRedistribution !== 'next_eligible'
            ? {
                onePrizePerPlayer,
                redistribution: prizeRedistribution,
              }
            : undefined,
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <section className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
      <h3 className="mb-3 text-sm font-bold">
        {t('tournament.prizeConfiguration')}
      </h3>
      <div className="mb-2 grid grid-cols-1 gap-2 md:grid-cols-2">
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={onePrizePerPlayer}
            onChange={(event) => setOnePrizePerPlayer(event.target.checked)}
            className="checkbox checkbox-sm"
          />
          {t('create.onePrizePerPlayer')}
        </label>
        <label className="flex items-center gap-2 text-sm">
          <span>{t('create.prizeRedistribution')}</span>
          <select
            value={prizeRedistribution}
            onChange={(event) =>
              setPrizeRedistribution(event.target.value as PrizeRedistribution)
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
        aria-label={t('create.moneyPrizes')}
        value={prizesText}
        onChange={(event) => setPrizesText(event.target.value)}
        placeholder={t('create.moneyPrizesHint')}
        className="textarea textarea-bordered w-full font-mono text-xs"
        rows={5}
      />
      {invalid && (
        <p role="alert" className="text-error mt-2 text-sm">
          {t('create.invalidPrizeConfiguration')}
        </p>
      )}
      <button
        type="button"
        onClick={save}
        className="btn btn-primary btn-sm mt-3"
        disabled={saving || invalid}>
        {saving ? (
          <span className="loading loading-spinner loading-xs" />
        ) : (
          t('common.save')
        )}
      </button>
    </section>
  );
};
