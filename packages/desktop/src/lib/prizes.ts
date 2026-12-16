import type {
  MoneyPrize,
  PrizeKind,
  PrizeRedistribution,
  PrizeTiePolicy,
} from '@/types';

const optionalNumber = (value: string): number | undefined => {
  const parsed = Number(value.trim());
  return value.trim() && Number.isFinite(parsed) ? parsed : undefined;
};

const asRecord = (value: unknown): Record<string, unknown> =>
  value !== null && typeof value === 'object' && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {};

const optionalUnknownNumber = (value: unknown): number | undefined =>
  typeof value === 'number' && Number.isFinite(value) ? value : undefined;

const optionalUnknownString = (value: unknown): string | undefined =>
  typeof value === 'string' && value.trim() ? value.trim() : undefined;

const unknownStringList = (value: unknown): string[] | undefined => {
  const values = Array.isArray(value)
    ? value.filter((entry): entry is string => typeof entry === 'string')
    : typeof value === 'string'
      ? value.split(',')
      : [];
  const cleaned = values.map((entry) => entry.trim()).filter(Boolean);
  return cleaned.length ? cleaned : undefined;
};

const unknownNumberList = (value: unknown): number[] | undefined => {
  if (!Array.isArray(value)) return undefined;
  const cleaned = value.filter(
    (entry): entry is number =>
      typeof entry === 'number' && Number.isFinite(entry)
  );
  return cleaned.length ? cleaned : undefined;
};

const pickKey = (
  record: Record<string, unknown>,
  camel: string,
  snake: string
): unknown => record[camel] ?? record[snake];

const isPrizeKind = (value: unknown): value is PrizeKind =>
  value === 'money' || value === 'non_money';

const isPrizeTiePolicy = (value: unknown): value is PrizeTiePolicy =>
  value === 'share_equally' ||
  value === 'share_adjacent_places' ||
  value === 'tiebreak_order' ||
  value === 'manual' ||
  value === 'share' ||
  value === 'tiebreak';

const isPrizeRedistribution = (value: unknown): value is PrizeRedistribution =>
  value === 'next_eligible' ||
  value === 'share_among_tied' ||
  value === 'unassigned';

const parsePrizeEligibility = (
  input: unknown
): MoneyPrize['eligibility'] | undefined => {
  const raw = asRecord(input);
  const eligibility: NonNullable<MoneyPrize['eligibility']> = {
    overallPlaces: unknownNumberList(
      pickKey(raw, 'overallPlaces', 'overall_places')
    ),
    minOverallPlace: optionalUnknownNumber(
      pickKey(raw, 'minOverallPlace', 'min_overall_place')
    ),
    maxOverallPlace: optionalUnknownNumber(
      pickKey(raw, 'maxOverallPlace', 'max_overall_place')
    ),
    categoryPlace: optionalUnknownNumber(
      pickKey(raw, 'categoryPlace', 'category_place')
    ),
    category: optionalUnknownString(raw.category),
    minRating: optionalUnknownNumber(pickKey(raw, 'minRating', 'min_rating')),
    maxRating: optionalUnknownNumber(pickKey(raw, 'maxRating', 'max_rating')),
    includeUnrated:
      typeof pickKey(raw, 'includeUnrated', 'include_unrated') === 'boolean'
        ? (pickKey(raw, 'includeUnrated', 'include_unrated') as boolean)
        : undefined,
    playerTypes: unknownStringList(pickKey(raw, 'playerTypes', 'player_types')),
    sexes: unknownStringList(raw.sexes),
    groups: unknownStringList(raw.groups),
    federations: unknownStringList(raw.federations),
    clubs: unknownStringList(raw.clubs),
  };
  return Object.values(eligibility).some((value) => value !== undefined)
    ? eligibility
    : undefined;
};

const parseManualAllocations = (
  input: unknown
): MoneyPrize['manualAllocations'] | undefined => {
  if (!Array.isArray(input)) return undefined;
  const allocations = input
    .map((entry) => {
      const raw = asRecord(entry);
      const player = optionalUnknownString(raw.player);
      return player
        ? { player, amount: optionalUnknownNumber(raw.amount) }
        : null;
    })
    .filter((entry): entry is NonNullable<typeof entry> => entry !== null);
  return allocations.length ? allocations : undefined;
};

const present = (value: unknown): boolean =>
  value !== undefined && value !== null;

const invalidNumberValue = (value: unknown): boolean =>
  present(value) && (typeof value !== 'number' || !Number.isFinite(value));

const invalidStringValue = (value: unknown): boolean =>
  present(value) && typeof value !== 'string';

const invalidStringListValue = (value: unknown): boolean =>
  present(value) &&
  typeof value !== 'string' &&
  (!Array.isArray(value) || value.some((entry) => typeof entry !== 'string'));

const invalidBooleanValue = (value: unknown): boolean =>
  present(value) && typeof value !== 'boolean';

/**
 * Validate JSON field types before structured values are normalized. Without
 * this boundary a typo such as a string amount or unknown enum would be
 * silently dropped and replaced by engine defaults.
 */
export const prizeObjectTypesInvalid = (line: string): boolean => {
  let parsed: unknown;
  try {
    parsed = JSON.parse(line);
  } catch {
    return true;
  }
  const raw = asRecord(parsed);
  if (
    invalidNumberValue(raw.amount) ||
    !present(raw.amount) ||
    invalidNumberValue(raw.place) ||
    invalidNumberValue(raw.priority) ||
    invalidStringValue(raw.category) ||
    invalidStringValue(raw.ties) ||
    invalidStringValue(raw.award) ||
    invalidStringValue(raw.currency) ||
    invalidStringValue(raw.series) ||
    invalidBooleanValue(pickKey(raw, 'onePerPlayer', 'one_per_player')) ||
    (present(raw.kind) && !isPrizeKind(raw.kind)) ||
    (present(pickKey(raw, 'tiePolicy', 'tie_policy')) &&
      !isPrizeTiePolicy(pickKey(raw, 'tiePolicy', 'tie_policy'))) ||
    (present(pickKey(raw, 'redistribution', 'redistribution')) &&
      !isPrizeRedistribution(
        pickKey(raw, 'redistribution', 'redistribution')
      )) ||
    invalidStringListValue(pickKey(raw, 'manualWinners', 'manual_winners'))
  ) {
    return true;
  }

  const eligibility = raw.eligibility;
  if (present(eligibility)) {
    const eligibilityRaw = asRecord(eligibility);
    if (
      eligibilityRaw !== eligibility ||
      invalidNumberListValue(
        pickKey(eligibilityRaw, 'overallPlaces', 'overall_places')
      ) ||
      invalidNumberValue(
        pickKey(eligibilityRaw, 'minOverallPlace', 'min_overall_place')
      ) ||
      invalidNumberValue(
        pickKey(eligibilityRaw, 'maxOverallPlace', 'max_overall_place')
      ) ||
      invalidNumberValue(
        pickKey(eligibilityRaw, 'categoryPlace', 'category_place')
      ) ||
      invalidStringValue(eligibilityRaw.category) ||
      invalidNumberValue(pickKey(eligibilityRaw, 'minRating', 'min_rating')) ||
      invalidNumberValue(pickKey(eligibilityRaw, 'maxRating', 'max_rating')) ||
      invalidBooleanValue(
        pickKey(eligibilityRaw, 'includeUnrated', 'include_unrated')
      ) ||
      invalidStringListValue(
        pickKey(eligibilityRaw, 'playerTypes', 'player_types')
      ) ||
      invalidStringListValue(eligibilityRaw.sexes) ||
      invalidStringListValue(eligibilityRaw.groups) ||
      invalidStringListValue(eligibilityRaw.federations) ||
      invalidStringListValue(eligibilityRaw.clubs)
    ) {
      return true;
    }
  }

  const manual = pickKey(raw, 'manualAllocations', 'manual_allocations');
  if (
    present(manual) &&
    (!Array.isArray(manual) ||
      manual.some((entry) => {
        const allocation = asRecord(entry);
        return (
          allocation !== entry ||
          typeof allocation.player !== 'string' ||
          invalidNumberValue(allocation.amount)
        );
      }))
  ) {
    return true;
  }
  return false;
};

const invalidNumberListValue = (value: unknown): boolean =>
  present(value) &&
  (!Array.isArray(value) ||
    value.some(
      (entry) => typeof entry !== 'number' || !Number.isFinite(entry)
    ));

export const parsePrizeObject = (line: string): MoneyPrize | null => {
  let parsed: unknown;
  try {
    parsed = JSON.parse(line);
  } catch {
    return null;
  }
  const raw = asRecord(parsed);
  const name = optionalUnknownString(raw.name);
  if (!name) return null;
  const tiePolicy = pickKey(raw, 'tiePolicy', 'tie_policy');
  const redistribution = pickKey(raw, 'redistribution', 'redistribution');
  return {
    name,
    amount: optionalUnknownNumber(raw.amount) ?? 0,
    category: optionalUnknownString(raw.category),
    place: optionalUnknownNumber(raw.place),
    ties: optionalUnknownString(raw.ties),
    kind: isPrizeKind(raw.kind) ? raw.kind : undefined,
    award: optionalUnknownString(raw.award),
    currency: optionalUnknownString(raw.currency),
    priority: optionalUnknownNumber(raw.priority),
    series: optionalUnknownString(raw.series),
    tiePolicy: isPrizeTiePolicy(tiePolicy) ? tiePolicy : undefined,
    eligibility: parsePrizeEligibility(raw.eligibility),
    onePerPlayer:
      typeof pickKey(raw, 'onePerPlayer', 'one_per_player') === 'boolean'
        ? (pickKey(raw, 'onePerPlayer', 'one_per_player') as boolean)
        : undefined,
    redistribution: isPrizeRedistribution(redistribution)
      ? redistribution
      : undefined,
    manualAllocations: parseManualAllocations(
      pickKey(raw, 'manualAllocations', 'manual_allocations')
    ),
    manualWinners: unknownStringList(
      pickKey(raw, 'manualWinners', 'manual_winners')
    ),
  };
};

/** Serialize saved structured prizes in the JSON-line form accepted by the
 * creation and tournament-administration editors. Undefined optional fields
 * are omitted by JSON.stringify. */
export const moneyPrizesToText = (prizes?: MoneyPrize[]): string =>
  (prizes ?? []).map((prize) => JSON.stringify(prize)).join('\n');

/**
 * Parse prize definitions. Each line may either use the legacy compact form
 * `Name|amount|category|place|ties` or be a JSON object using the structured
 * MoneyPrize fields (including eligibility, series, priority, redistribution,
 * non-money awards, and manual allocations).
 */
export const parseMoneyPrizes = (input: string): MoneyPrize[] =>
  input
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      if (line.startsWith('{')) {
        const parsed = parsePrizeObject(line);
        if (parsed) return parsed;
      }
      const [name = '', amount = '', category = '', place = '', ties = ''] =
        line.split('|').map((part) => part.trim());
      return {
        name,
        amount: optionalNumber(amount) ?? 0,
        category: category || undefined,
        place: optionalNumber(place),
        ties: ties || undefined,
      };
    })
    .filter((prize) => prize.name);

const validLegacyTiePolicy = (value: string): boolean => {
  switch (value.trim().toLowerCase().replace(/[- ]/g, '_')) {
    case 'share':
    case 'shared':
    case 'split':
    case 'share_equally':
    case 'equal':
    case 'equally':
    case 'tiebreak':
    case 'tiebreak_order':
    case 'tie_break':
    case 'tie_break_order':
    case 'manual':
    case 'share_adjacent':
    case 'split_adjacent':
    case 'share_adjacent_places':
    case 'split_adjacent_places':
      return true;
    default:
      return false;
  }
};

const validPositiveInteger = (value: number | undefined): boolean =>
  value === undefined || (Number.isInteger(value) && value > 0);

const validInteger = (value: number | undefined): boolean =>
  value === undefined || Number.isInteger(value);

export const prizeDefinitionInvalid = (prize: MoneyPrize): boolean => {
  const eligibility = prize.eligibility;
  return (
    !Number.isFinite(prize.amount) ||
    prize.amount < 0 ||
    !validPositiveInteger(prize.place) ||
    !validInteger(prize.priority) ||
    (prize.tiePolicy === undefined &&
      prize.ties !== undefined &&
      !validLegacyTiePolicy(prize.ties)) ||
    !validInteger(eligibility?.minRating) ||
    !validInteger(eligibility?.maxRating) ||
    (prize.kind === 'non_money' && !prize.award?.trim()) ||
    (prize.manualAllocations ?? []).some(
      (allocation) =>
        !allocation.player.trim() ||
        (allocation.amount !== undefined &&
          (!Number.isFinite(allocation.amount) || allocation.amount < 0))
    ) ||
    (eligibility?.overallPlaces?.some(
      (place) => !Number.isInteger(place) || place <= 0
    ) ??
      false) ||
    !validPositiveInteger(eligibility?.minOverallPlace) ||
    !validPositiveInteger(eligibility?.maxOverallPlace) ||
    !validPositiveInteger(eligibility?.categoryPlace) ||
    (eligibility?.minOverallPlace !== undefined &&
      eligibility?.maxOverallPlace !== undefined &&
      eligibility.minOverallPlace > eligibility.maxOverallPlace) ||
    (eligibility?.minRating !== undefined &&
      eligibility?.maxRating !== undefined &&
      eligibility.minRating > eligibility.maxRating)
  );
};
