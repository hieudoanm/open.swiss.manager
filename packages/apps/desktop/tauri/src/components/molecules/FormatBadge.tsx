import { type TournamentFormat } from '@/types';
import { useI18n, type I18nKey } from '@/lib/i18n';

interface FormatBadgeProps {
  format: TournamentFormat;
}

const FORMAT_STYLES: Record<TournamentFormat, string> = {
  'single-elimination': 'badge-primary',
  'double-elimination': 'badge-secondary',
  'round-robin': 'badge-accent',
  'team-round-robin': 'badge-accent',
  swiss: 'badge-info',
  'team-swiss': 'badge-info',
  'group-stage': 'badge-warning',
  'double-round-robin': 'badge-success',
};

const FORMAT_LABELS: Record<TournamentFormat, I18nKey> = {
  'single-elimination': 'format.single-elimination',
  'double-elimination': 'format.double-elimination',
  'round-robin': 'format.round-robin',
  'team-round-robin': 'format.team-round-robin',
  swiss: 'format.swiss',
  'team-swiss': 'format.team-swiss',
  'group-stage': 'format.group-stage',
  'double-round-robin': 'format.double-round-robin',
};

export const FormatBadge = ({ format }: FormatBadgeProps) => {
  const { t } = useI18n();
  return (
    <span className={`badge whitespace-nowrap ${FORMAT_STYLES[format]}`}>
      {t(FORMAT_LABELS[format])}
    </span>
  );
};
