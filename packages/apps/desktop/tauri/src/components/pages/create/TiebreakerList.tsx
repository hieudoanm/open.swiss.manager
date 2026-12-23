import type { FC } from 'react';
import type { Tiebreaker, TournamentFormat } from '@/types';
import { useI18n, type I18nKey } from '@/lib/i18n';
import {
  isBuchholzFamilyTiebreaker,
  isRoundRobinFormat,
} from '@/lib/match-rules';

const ALL_TIEBREAKERS: Tiebreaker[] = [
  'buchholz',
  'buchholz_cut1',
  'buchholz_cut2',
  'median_buchholz',
  'sonneborn-berger',
  'average',
  'progress',
  'progressive_score',
  'direct_encounter',
  'wins',
  'games_won',
  'wins_with_black',
  'games_with_black',
  'rating',
  'national_rating',
  'average_opponent_rating',
  'performance_rating',
  'games_played',
  'additional_points',
  'rank_correction',
  'fore_buchholz',
  'koya',
  'perfect_performance',
  'average_opponent_performance',
  'average_perfect_opponent_performance',
  'match_points',
];

const tbKeys: Record<Tiebreaker, I18nKey> = {
  points: 'tb.points',
  buchholz: 'tb.buchholz',
  buchholz_cut1: 'tb.buchholzCut1',
  buchholz_cut2: 'tb.buchholzCut2',
  median_buchholz: 'tb.medianBuchholz',
  sonneborn_berger: 'tb.sonnebornBerger',
  'sonneborn-berger': 'tb.sonnebornBerger',
  average_opponent_buchholz: 'tb.average',
  average: 'tb.average',
  progress: 'tb.progress',
  progressive_score: 'tb.progressiveScore',
  direct_encounter: 'tb.directEncounter',
  'head-to-head': 'tb.headToHead',
  wins: 'tb.wins',
  games_won: 'tb.gamesWon',
  wins_with_black: 'tb.winsWithBlack',
  games_with_black: 'tb.gamesWithBlack',
  rating: 'tb.rating',
  national_rating: 'tb.nationalRating',
  average_opponent_rating: 'tb.averageOpponentRating',
  performance_rating: 'tb.performanceRating',
  games_played: 'tb.gamesPlayed',
  additional_points: 'tb.additionalPoints',
  rank_correction: 'tb.rankCorrection',
  fore_buchholz: 'tb.foreBuchholz',
  koya: 'tb.koya',
  perfect_performance: 'tb.perfectPerformance',
  average_opponent_performance: 'tb.averageOpponentPerformance',
  average_perfect_opponent_performance: 'tb.averagePerfectOpponentPerformance',
  match_points: 'tb.matchPoints',
};

interface TiebreakerListProps {
  value: Tiebreaker[];
  onChange: (next: Tiebreaker[]) => void;
  format?: TournamentFormat;
}

export const TiebreakerList: FC<TiebreakerListProps> = ({
  value,
  onChange,
  format = 'swiss',
}) => {
  const { t } = useI18n();
  const move = (index: number, dir: -1 | 1): void => {
    const target = index + dir;
    if (target < 0 || target >= value.length) return;
    const next = [...value];
    [next[index], next[target]] = [next[target], next[index]];
    onChange(next);
  };

  const add = (tiebreaker: Tiebreaker): void => {
    onChange([...value, tiebreaker]);
  };

  const remove = (tiebreaker: Tiebreaker): void => {
    onChange(value.filter((v) => v !== tiebreaker));
  };

  const forbidden = (tb: Tiebreaker): boolean =>
    isRoundRobinFormat(format) && isBuchholzFamilyTiebreaker(tb);
  const available = ALL_TIEBREAKERS.filter(
    (tb) => !value.includes(tb) && !forbidden(tb)
  );

  return (
    <div className="flex flex-col gap-1">
      {value.map((tb, i) => (
        <div
          key={tb}
          className="border-base-content/10 flex items-center gap-2 rounded-lg border px-3 py-2">
          <span className="text-base-content/50 text-xs">{i + 1}.</span>
          <span className="flex-1 text-sm">{t(tbKeys[tb])}</span>
          <button
            type="button"
            onClick={() => move(i, -1)}
            disabled={i === 0}
            aria-label={`Move ${t(tbKeys[tb])} up`}
            className="btn btn-ghost btn-xs">
            ↑
          </button>
          <button
            type="button"
            onClick={() => move(i, 1)}
            disabled={i === value.length - 1}
            aria-label={`Move ${t(tbKeys[tb])} down`}
            className="btn btn-ghost btn-xs">
            ↓
          </button>
          <button
            type="button"
            onClick={() => remove(tb)}
            aria-label={`Remove ${t(tbKeys[tb])}`}
            className="btn btn-ghost btn-xs text-error">
            ×
          </button>
        </div>
      ))}
      {available.length > 0 && (
        <div className="flex flex-wrap gap-1 pt-1">
          {available.map((tb) => (
            <button
              key={tb}
              type="button"
              onClick={() => add(tb)}
              className="btn btn-ghost btn-xs">
              + {t(tbKeys[tb])}
            </button>
          ))}
        </div>
      )}
    </div>
  );
};
