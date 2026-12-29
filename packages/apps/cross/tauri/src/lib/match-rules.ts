import type {
  BestOf,
  Match,
  MatchScoringRule,
  MatchSet,
  Tiebreaker,
  TournamentFormat,
} from '@/types';

export const DEFAULT_BEST_OF: BestOf = 1;

export const DEFAULT_TIEBREAKERS: Tiebreaker[] = [
  'buchholz',
  'sonneborn-berger',
  'average',
  'progress',
  'rating',
];

export const DEFAULT_ROUND_ROBIN_TIEBREAKERS: Tiebreaker[] = [
  'direct_encounter',
  'sonneborn-berger',
  'games_won',
  'rating',
];

const BUCHHOLZ_FAMILY: readonly Tiebreaker[] = [
  'buchholz',
  'buchholz_cut1',
  'buchholz_cut2',
  'median_buchholz',
  'average',
  'average_opponent_buchholz',
  'fore_buchholz',
];

export const isRoundRobinFormat = (format: TournamentFormat): boolean =>
  format === 'round-robin' ||
  format === 'team-round-robin' ||
  format === 'double-round-robin';

export const isBuchholzFamilyTiebreaker = (tiebreaker: Tiebreaker): boolean =>
  BUCHHOLZ_FAMILY.includes(tiebreaker);

/// FIDE 2026 Article 8: Buchholz-family tie-breaks must not be used in
/// round-robins. Explicitly chosen invalid entries are removed; an empty list
/// receives the format-appropriate default.
export const tiebreakersForFormat = (
  format: TournamentFormat,
  tiebreakers: Tiebreaker[]
): Tiebreaker[] => {
  const filtered = isRoundRobinFormat(format)
    ? tiebreakers.filter(
        (tiebreaker) => !isBuchholzFamilyTiebreaker(tiebreaker)
      )
    : tiebreakers;
  if (filtered.length > 0) return filtered;
  return defaultTiebreakersForFormat(format);
};

export const defaultTiebreakersForFormat = (
  format: TournamentFormat
): Tiebreaker[] =>
  isRoundRobinFormat(format)
    ? DEFAULT_ROUND_ROBIN_TIEBREAKERS
    : DEFAULT_TIEBREAKERS;

export const scoringRuleLabel: Record<MatchScoringRule, string> = {
  standard: 'Standard',
  sets: 'Games (match points)',
};

export const tiebreakerLabel: Record<Tiebreaker, string> = {
  points: 'Points',
  buchholz: 'Buchholz',
  buchholz_cut1: 'Buchholz cut 1',
  buchholz_cut2: 'Buchholz cut 2',
  median_buchholz: 'Median Buchholz',
  sonneborn_berger: 'Sonneborn-Berger',
  'sonneborn-berger': 'Sonneborn-Berger',
  average_opponent_buchholz: 'Average opponent Buchholz',
  average: 'Average opponent Buchholz',
  progress: 'Progress',
  progressive_score: 'Progressive score',
  direct_encounter: 'Direct encounter',
  'head-to-head': 'Head-to-head',
  wins: 'Wins (including awarded wins)',
  games_won: 'Games Won',
  wins_with_black: 'Wins with Black',
  games_with_black: 'Games with Black',
  rating: 'Rating',
  national_rating: 'National rating',
  average_opponent_rating: 'Average opponent rating',
  performance_rating: 'Performance rating',
  games_played: 'Games played',
  additional_points: 'Additional points',
  rank_correction: 'Rank correction',
  fore_buchholz: 'Fore Buchholz',
  koya: 'Koya system',
  perfect_performance: 'Perfect tournament performance',
  average_opponent_performance: 'Average opponent performance',
  average_perfect_opponent_performance: 'Average perfect opponent performance',
  match_points: 'Match points',
};

export const neededSetWins = (bestOf: BestOf): number => Math.ceil(bestOf / 2);

export const countSetWins = (
  sets: MatchSet[]
): { p1Wins: number; p2Wins: number } => {
  let p1Wins = 0;
  let p2Wins = 0;

  for (const set of sets) {
    if (set.p1Score > set.p2Score) p1Wins += 1;
    else if (set.p2Score > set.p1Score) p2Wins += 1;
  }

  return { p1Wins, p2Wins };
};

export const getAggregateScores = (
  match: Pick<Match, 'sets' | 'participant1Score' | 'participant2Score'>
): { p1Score: number | null; p2Score: number | null } => {
  if (match.sets && match.sets.length > 0) {
    // Team-match board sheets store board game points (1/0.5/0), so the
    // match score is their sum. Ordinary best-of sets count games won.
    if (match.sets.some((set) => set.board != null)) {
      return {
        p1Score: match.sets.reduce((sum, set) => sum + set.p1Score, 0),
        p2Score: match.sets.reduce((sum, set) => sum + set.p2Score, 0),
      };
    }
    const { p1Wins, p2Wins } = countSetWins(match.sets);
    return { p1Score: p1Wins, p2Score: p2Wins };
  }

  return {
    p1Score: match.participant1Score,
    p2Score: match.participant2Score,
  };
};

export interface ResolvedResult {
  winnerId: string | null;
  decidedBy: 'sets' | 'score' | null;
}

export const resolveMatchResult = (
  match: Pick<
    Match,
    | 'participant1Id'
    | 'participant2Id'
    | 'sets'
    | 'participant1Score'
    | 'participant2Score'
  >,
  opts: { scoringRule?: MatchScoringRule } = {}
): ResolvedResult => {
  const { p1Score, p2Score } = getAggregateScores(match);

  if (p1Score === null || p2Score === null) {
    return { winnerId: null, decidedBy: null };
  }

  const hasSets = !!match.sets && match.sets.length > 0;

  if (p1Score !== p2Score) {
    return {
      winnerId: p1Score > p2Score ? match.participant1Id : match.participant2Id,
      decidedBy: hasSets ? 'sets' : 'score',
    };
  }

  return { winnerId: null, decidedBy: null };
};

export const getMatchPoints = (
  match: Match,
  participantId: string,
  opts: {
    scoringRule?: MatchScoringRule;
    pointsPerWin?: number;
  } = {}
): number => {
  const pointsPerWin = opts.pointsPerWin ?? 3;

  if (match.status === 'walkover' && match.winnerId) {
    return match.winnerId === participantId ? pointsPerWin : 0;
  }

  if (match.status !== 'completed') return 0;

  const { p1Score, p2Score } = getAggregateScores(match);
  if (p1Score === null || p2Score === null) return 0;

  const isP1 = match.participant1Id === participantId;
  const myScore = isP1 ? p1Score : p2Score;
  const theirScore = isP1 ? p2Score : p1Score;

  if (myScore === theirScore) return 1;

  const won = myScore > theirScore;

  if (opts.scoringRule === 'sets' && match.sets && match.sets.length > 0) {
    const margin = Math.abs(p1Score - p2Score);
    if (won) return margin >= 2 ? 3 : 2;
    return margin >= 2 ? 0 : 1;
  }

  return won ? pointsPerWin : 0;
};

export interface ScoreDisplay {
  main: string;
  detail?: string;
}

export const formatMatchScore = (match: Match): ScoreDisplay => {
  if (match.status === 'walkover') return { main: 'W/O' };

  const { p1Score, p2Score } = getAggregateScores(match);
  if (p1Score === null || p2Score === null) return { main: '-' };

  const main = `${p1Score} : ${p2Score}`;

  if (match.sets && match.sets.length > 0) {
    return {
      main,
      detail: match.sets.map((s) => `${s.p1Score}-${s.p2Score}`).join(', '),
    };
  }

  return { main };
};
