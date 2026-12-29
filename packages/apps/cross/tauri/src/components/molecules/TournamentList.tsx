import type { FC } from 'react';
import Link from 'next/link';
import { FiAward } from 'react-icons/fi';
import { FormatBadge } from '@/components/molecules/FormatBadge';
import { StatusBadge } from '@/components/molecules/StatusBadge';
import { ContextMenu } from '@/components/atoms/ContextMenu';
import { useTournamentActions } from './useTournamentActions';
import { EmptyState } from '@/components/atoms/EmptyState';
import { formatDate } from '@/lib/utils';
import type { Tournament } from '@/types';
import { useI18n } from '@/lib/i18n';

interface TournamentListProps {
  loading: boolean;
  tournaments: Tournament[];
  participantCounts: Record<string, number>;
}

const TournamentRow: FC<{
  tournament: Tournament;
  participantCount: number;
}> = ({ tournament, participantCount }) => {
  const { contextItems } = useTournamentActions(tournament);
  return (
    <tr className="hover:bg-base-300/60 cursor-pointer transition-colors">
      <td className="font-medium">
        <ContextMenu items={contextItems}>
          <Link
            href={`/tournament?id=${tournament.id}`}
            className="link-hover block">
            {tournament.name}
          </Link>
        </ContextMenu>
      </td>
      <td>
        <FormatBadge format={tournament.format} />
      </td>
      <td>
        <StatusBadge status={tournament.status} />
      </td>
      <td className="sm-num text-right">
        {participantCount}/{tournament.maxParticipants}
      </td>
      <td className="sm-num text-base-content/60 text-right">
        {formatDate(tournament.createdAt)}
      </td>
    </tr>
  );
};

export const TournamentList: FC<TournamentListProps> = ({
  loading,
  tournaments,
  participantCounts,
}) => {
  const { t } = useI18n();
  if (loading) {
    return (
      <div className="flex flex-1 items-center justify-center">
        <span className="loading loading-spinner loading-lg" />
      </div>
    );
  }

  if (tournaments.length === 0) {
    return (
      <EmptyState
        icon={<FiAward className="text-base-content/30" />}
        title={t('dashboard.empty')}
        description={t('dashboard.emptyHint')}
        action={
          <Link href="/create" className="btn btn-primary btn-sm">
            {t('dashboard.create')}
          </Link>
        }
      />
    );
  }

  return (
    <div className="border-base-content/15 rounded-box overflow-x-auto border">
      <table className="table w-full">
        <thead>
          <tr>
            <th>{t('common.name')}</th>
            <th className="w-40">{t('create.format')}</th>
            <th className="w-28">{t('common.status')}</th>
            <th className="w-20 text-right">{t('nav.players')}</th>
            <th className="w-32 text-right">{t('dashboard.updated')}</th>
          </tr>
        </thead>
        <tbody>
          {tournaments.map((t) => (
            <TournamentRow
              key={t.id}
              tournament={t}
              participantCount={participantCounts[t.id] ?? 0}
            />
          ))}
        </tbody>
      </table>
    </div>
  );
};
