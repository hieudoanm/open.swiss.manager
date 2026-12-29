import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { PrintTemplateEditor } from '@/components/pages/tournament/PrintTemplateEditor';
import {
  standardPrintTemplate,
  type PrintTemplateStore,
  type StoredPrintTemplate,
} from '@/lib/print-templates';
import { swissValidatePrintTemplate } from '@/lib/swiss';

jest.mock('@/lib/swiss', () => ({
  swissValidatePrintTemplate: jest.fn(),
}));

const mockedValidate = swissValidatePrintTemplate as jest.MockedFunction<
  typeof swissValidatePrintTemplate
>;

const customTemplate = (): StoredPrintTemplate => ({
  ...standardPrintTemplate(),
  id: 'custom',
  name: 'Custom layout',
  report_kinds: [],
  createdAt: 1,
  updatedAt: 1,
});

const makeStore = (): {
  store: PrintTemplateStore;
  template: StoredPrintTemplate;
} => {
  const template = customTemplate();
  const templates = [standardPrintTemplate(), template];
  return {
    template,
    store: {
      templates,
      assignments: { default: 'standard' },
      loaded: true,
      createTemplate: jest.fn(() => template),
      saveTemplate: jest.fn((input: StoredPrintTemplate) => input),
      duplicateTemplate: jest.fn(() => ({
        ...template,
        id: 'copy',
        name: 'Custom layout copy',
      })),
      deleteTemplate: jest.fn(() => true),
      setAssignment: jest.fn(),
      resolveTemplate: jest.fn(() => template),
      exportTemplates: jest.fn(() => '{"templates":[]}'),
      importTemplates: jest.fn(() => ({
        imported: 1,
        templateNames: ['Imported'],
      })),
    },
  };
};

const renderEditor = (store: PrintTemplateStore) => {
  const onPreview = jest.fn(async (_template: StoredPrintTemplate) => {});
  const utils = render(
    <PrintTemplateEditor
      store={store}
      reportKinds={[{ kind: 'cross-table', label: 'Cross table' }]}
      activeKind="cross-table"
      onPreview={onPreview}
    />
  );
  return { onPreview, ...utils };
};

describe('PrintTemplateEditor', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    mockedValidate.mockResolvedValue({ valid: true, errors: [] });
  });

  it('edits structured template settings without exposing HTML or CSS editing', () => {
    const { store } = makeStore();
    renderEditor(store);

    expect(screen.getByText('Print templates')).toBeInTheDocument();
    expect(screen.queryByLabelText(/raw html/i)).not.toBeInTheDocument();
    expect(screen.queryByLabelText(/custom css/i)).not.toBeInTheDocument();

    fireEvent.change(screen.getByLabelText('Template name'), {
      target: { value: 'Portrait arbiters layout' },
    });
    fireEvent.change(screen.getByLabelText('Orientation'), {
      target: { value: 'portrait' },
    });
    fireEvent.change(screen.getByLabelText('Top margin (mm)'), {
      target: { value: '14' },
    });
  });

  it('validates and saves a modified template', async () => {
    const { store } = makeStore();
    renderEditor(store);

    fireEvent.change(screen.getByLabelText('Template name'), {
      target: { value: 'Portrait arbiters layout' },
    });
    fireEvent.change(screen.getByLabelText('Orientation'), {
      target: { value: 'portrait' },
    });
    fireEvent.change(screen.getByLabelText('Top margin (mm)'), {
      target: { value: '14' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => expect(store.saveTemplate).toHaveBeenCalled());
    const saved = (store.saveTemplate as jest.Mock).mock.calls[0][0];
    expect(saved.name).toBe('Portrait arbiters layout');
    expect(saved.page.orientation).toBe('portrait');
    expect(saved.page.margin_top_mm).toBe(14);
  });

  it('shows validation errors and does not save invalid templates', async () => {
    mockedValidate.mockResolvedValue({
      valid: false,
      errors: ['template name must not be empty'],
    });
    const { store } = makeStore();
    renderEditor(store);

    fireEvent.change(screen.getByLabelText('Template name'), {
      target: { value: '' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    expect(
      await screen.findByText('template name must not be empty')
    ).toBeInTheDocument();
    expect(store.saveTemplate).not.toHaveBeenCalled();
  });

  it('validates a standalone imported template before adding it to the library', async () => {
    const { store } = makeStore();
    const { container } = renderEditor(store);
    const input = container.querySelector('input[type="file"]');
    expect(input).not.toBeNull();
    const file = new File(
      [JSON.stringify({ id: 'imported', name: 'Imported layout' })],
      'template.json',
      { type: 'application/json' }
    );

    fireEvent.change(input!, { target: { files: [file] } });

    await waitFor(() => expect(store.importTemplates).toHaveBeenCalled());
    expect(mockedValidate).toHaveBeenCalledWith(
      expect.objectContaining({ id: 'imported', name: 'Imported layout' })
    );
  });

  it('rejects an invalid imported template without changing the library', async () => {
    mockedValidate.mockResolvedValue({
      valid: false,
      errors: ['template name must not be empty'],
    });
    const { store } = makeStore();
    const { container } = renderEditor(store);
    const input = container.querySelector('input[type="file"]');
    const file = new File(
      [JSON.stringify({ id: 'invalid-import', name: '' })],
      'template.json',
      { type: 'application/json' }
    );

    fireEvent.change(input!, { target: { files: [file] } });

    expect(
      await screen.findByText('Template 1: template name must not be empty')
    ).toBeInTheDocument();
    expect(store.importTemplates).not.toHaveBeenCalled();
  });

  it('supports duplicate, delete, automatic report use, assignment, and preview actions', async () => {
    const { store, template } = makeStore();
    const { onPreview } = renderEditor(store);

    fireEvent.click(screen.getByRole('button', { name: 'Duplicate' }));
    expect(store.duplicateTemplate).toHaveBeenCalledWith(template.id);

    fireEvent.click(screen.getAllByLabelText('Cross table')[0]);
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(store.saveTemplate).toHaveBeenCalled());
    expect(
      (store.saveTemplate as jest.Mock).mock.calls.at(-1)?.[0].report_kinds
    ).toEqual(['cross-table']);

    fireEvent.change(screen.getByLabelText('Default template'), {
      target: { value: 'custom' },
    });
    expect(store.setAssignment).toHaveBeenCalledWith('default', 'custom');

    fireEvent.click(
      screen.getByRole('button', { name: 'Preview active report' })
    );
    await waitFor(() => expect(onPreview).toHaveBeenCalled());
    expect(onPreview.mock.calls[0][0].id).toBe('copy');

    fireEvent.click(screen.getByRole('button', { name: 'Delete template' }));
    expect(store.deleteTemplate).toHaveBeenCalledWith('copy');
  });
});
