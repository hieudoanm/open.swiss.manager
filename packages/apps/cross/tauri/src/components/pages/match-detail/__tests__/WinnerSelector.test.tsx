import { fireEvent, render, screen } from '@testing-library/react';
import { WinnerSelector } from '@/components/pages/match-detail/WinnerSelector';

describe('WinnerSelector', () => {
  it('marks either participant as selected and forwards selection', () => {
    const onSelect = jest.fn();
    const { rerender } = render(
      <WinnerSelector
        participant1Id="p1"
        participant2Id="p2"
        participant1Name="Alice"
        participant2Name="Bob"
        winnerId="p1"
        onSelect={onSelect}
      />
    );
    expect(screen.getByRole('button', { name: 'Alice' })).toHaveClass(
      'btn-primary'
    );
    expect(screen.getByRole('button', { name: 'Bob' })).toHaveClass(
      'btn-ghost'
    );

    rerender(
      <WinnerSelector
        participant1Id="p1"
        participant2Id="p2"
        participant1Name="Alice"
        participant2Name="Bob"
        winnerId="p2"
        onSelect={onSelect}
      />
    );
    expect(screen.getByRole('button', { name: 'Bob' })).toHaveClass(
      'btn-primary'
    );
    fireEvent.click(screen.getByRole('button', { name: 'Bob' }));
    expect(onSelect).toHaveBeenCalledWith('p2');
  });
});
