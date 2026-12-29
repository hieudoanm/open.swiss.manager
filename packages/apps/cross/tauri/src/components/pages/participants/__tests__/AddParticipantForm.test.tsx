import { fireEvent, render, screen } from '@testing-library/react';
import { AddParticipantForm } from '@/components/pages/participants/AddParticipantForm';

describe('AddParticipantForm', () => {
  it('submits with Enter but ignores other keys', () => {
    const onAdd = jest.fn();
    const onChange = jest.fn();
    render(
      <AddParticipantForm value="Alice" onChange={onChange} onAdd={onAdd} />
    );
    const input = screen.getByPlaceholderText('Participant name');

    fireEvent.keyDown(input, { key: 'Escape' });
    expect(onAdd).not.toHaveBeenCalled();

    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onAdd).toHaveBeenCalledTimes(1);

    fireEvent.change(input, { target: { value: 'Bob' } });
    expect(onChange).toHaveBeenCalledWith('Bob');
  });

  it('uses the explicit disabled state and button submission', () => {
    const onAdd = jest.fn();
    render(
      <AddParticipantForm
        value=""
        onChange={jest.fn()}
        onAdd={onAdd}
        disabled
      />
    );
    const button = screen.getByRole('button', { name: 'Add' });
    expect(button).toBeDisabled();
    fireEvent.click(button);
    expect(onAdd).not.toHaveBeenCalled();
  });
});
