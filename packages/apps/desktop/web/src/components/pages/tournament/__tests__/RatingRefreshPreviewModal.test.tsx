import { fireEvent, render, screen } from '@testing-library/react';
import { RatingRefreshPreviewModal } from '../RatingRefreshPreviewModal';
import type { RatingParticipantRefreshRow } from '@/lib/rating-library';

interface TestParticipant {
  name: string;
  seed: number;
}

const row = (
  input: Partial<RatingParticipantRefreshRow<TestParticipant>> & {
    name: string;
    status: RatingParticipantRefreshRow<TestParticipant>['status'];
  }
): RatingParticipantRefreshRow<TestParticipant> => ({
  participant: { name: input.name, seed: 1 },
  status: input.status,
  matchKind: input.matchKind,
  matchedEntryName: input.matchedEntryName,
  candidateCount: input.candidateCount ?? 1,
  changes: input.changes ?? [],
  conflicts: input.conflicts ?? [],
  updatedParticipant: input.updatedParticipant,
});

const renderModal = (
  rows: RatingParticipantRefreshRow<TestParticipant>[],
  callbacks: {
    onOverwriteIdentifiersChange?: jest.Mock;
    onApply?: jest.Mock;
    onClose?: jest.Mock;
  } = {},
  state: {
    overwriteIdentifiers?: boolean;
    applying?: boolean;
    replanning?: boolean;
  } = {}
) =>
  render(
    <RatingRefreshPreviewModal
      rows={rows}
      overwriteIdentifiers={state.overwriteIdentifiers ?? false}
      applying={state.applying ?? false}
      replanning={state.replanning ?? false}
      onOverwriteIdentifiersChange={
        callbacks.onOverwriteIdentifiersChange ?? jest.fn()
      }
      onApply={callbacks.onApply ?? jest.fn()}
      onClose={callbacks.onClose ?? jest.fn()}
    />
  );

describe('RatingRefreshPreviewModal', () => {
  it('shows actionable rows, conflicts, all statuses, and review callbacks', () => {
    const onOverwriteIdentifiersChange = jest.fn();
    const onApply = jest.fn();
    const onClose = jest.fn();
    renderModal(
      [
        row({
          name: 'Alice Example',
          status: 'updated',
          matchKind: 'fideId',
          matchedEntryName: 'Example, Alice',
          changes: [{ field: 'rating', before: '2000', after: '2100' }],
          conflicts: [
            { field: 'nationalId', before: 'LOCAL-1', after: 'FED-1' },
          ],
          updatedParticipant: { name: 'Alice Example', seed: 1 },
        }),
        row({
          name: 'Same Name',
          status: 'ambiguous',
          matchKind: 'exactIdentity',
          candidateCount: 2,
        }),
        row({ name: 'Unchanged Player', status: 'unchanged' }),
        row({ name: 'Missing Player', status: 'unmatched' }),
      ],
      { onOverwriteIdentifiersChange, onApply, onClose }
    );

    expect(screen.getByText('Alice Example')).toBeInTheDocument();
    expect(screen.getByText('Same Name')).toBeInTheDocument();
    expect(screen.queryByText('Unchanged Player')).not.toBeInTheDocument();
    expect(screen.queryByText('Missing Player')).not.toBeInTheDocument();
    expect(screen.getByText(/1 existing identifier value/)).toBeInTheDocument();
    expect(screen.getByText(/rating: 2000 → 2100/)).toBeInTheDocument();
    expect(screen.getByText(/nationalId: LOCAL-1 → FED-1/)).toBeInTheDocument();
    expect(screen.getByText('2 candidates')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'All' }));
    expect(screen.getByText('Unchanged Player')).toBeInTheDocument();
    expect(screen.getByText('Missing Player')).toBeInTheDocument();
    expect(screen.getByText('unchanged')).toBeInTheDocument();
    expect(screen.getByText('unmatched')).toBeInTheDocument();

    fireEvent.click(
      screen.getByRole('checkbox', {
        name: /replace conflicting identifiers after review/i,
      })
    );
    expect(onOverwriteIdentifiersChange).toHaveBeenCalledWith(true);

    fireEvent.click(screen.getByRole('button', { name: /apply 1 update/i }));
    expect(onApply).toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalled();
  });

  it('shows the empty actionable state and disables application without updates', () => {
    renderModal([row({ name: 'Unchanged Player', status: 'unchanged' })]);
    expect(
      screen.getByText('No players require changes or review.')
    ).toBeInTheDocument();
    expect(
      screen.getByRole('button', { name: /apply 0 updates/i })
    ).toBeDisabled();
  });

  it('shows replanning and applying states', () => {
    const updated = row({
      name: 'Alice Example',
      status: 'updated',
      updatedParticipant: { name: 'Alice Example', seed: 1 },
    });
    const { rerender } = render(
      <RatingRefreshPreviewModal
        rows={[updated]}
        overwriteIdentifiers={false}
        applying={false}
        replanning={true}
        onOverwriteIdentifiersChange={jest.fn()}
        onApply={jest.fn()}
        onClose={jest.fn()}
      />
    );
    expect(screen.getByText('Preparing preview…')).toBeInTheDocument();
    expect(screen.getByRole('checkbox')).toBeDisabled();

    rerender(
      <RatingRefreshPreviewModal
        rows={[updated]}
        overwriteIdentifiers={true}
        applying={true}
        replanning={false}
        onOverwriteIdentifiersChange={jest.fn()}
        onApply={jest.fn()}
        onClose={jest.fn()}
      />
    );
    expect(screen.getByText('Applying…')).toBeInTheDocument();
    expect(
      screen.queryByText(/existing identifier value/)
    ).not.toBeInTheDocument();
  });
});
