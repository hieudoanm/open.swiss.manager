import {
  getPrintTemplateAssignments,
  getPrintTemplates,
  normalizePrintTemplate,
  standardPrintTemplate,
  usePrintTemplateStore,
  type StoredPrintTemplate,
} from '@/lib/print-templates';
import { act, renderHook } from '@testing-library/react';

describe('print template persistence', () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it('migrates empty storage to the immutable standard template', () => {
    const templates = getPrintTemplates();
    expect(templates).toHaveLength(1);
    expect(templates[0].id).toBe('standard');
    expect(templates[0].page_breaks.batch_reports).toBe(true);
    expect(getPrintTemplateAssignments().default).toBe('standard');
  });

  it('falls back to the standard template for corrupted storage', () => {
    window.localStorage.setItem('swiss-manager-print-templates', '{broken');
    expect(getPrintTemplates().map((template) => template.id)).toEqual([
      'standard',
    ]);
  });

  it('keeps the standard template immutable when saving or importing', () => {
    const { result } = renderHook(() => usePrintTemplateStore());
    act(() => {
      result.current.saveTemplate({
        ...standardPrintTemplate(),
        name: 'Modified standard',
        page: {
          ...standardPrintTemplate().page,
          orientation: 'portrait',
        },
      });
    });
    expect(
      getPrintTemplates().find((template) => template.id === 'standard')
    ).toMatchObject({
      name: 'Standard print layout',
      page: expect.objectContaining({ orientation: null }),
    });
    expect(
      result.current.templates.find((template) => template.id === 'standard')
    ).toMatchObject({
      name: 'Standard print layout',
      page: expect.objectContaining({ orientation: null }),
    });

    act(() => {
      result.current.importTemplates(
        JSON.stringify({
          templates: [
            {
              ...standardPrintTemplate(),
              name: 'Imported modified standard',
              typography: { font_family: 'Arial' },
            },
          ],
        })
      );
    });
    expect(
      getPrintTemplates().find((template) => template.id === 'standard')
    ).toMatchObject({
      name: 'Standard print layout',
      typography: expect.objectContaining({ font_family: '' }),
    });
  });

  it('creates, edits, duplicates, deletes, and persists templates', () => {
    const { result } = renderHook(() => usePrintTemplateStore());
    let created!: ReturnType<typeof result.current.createTemplate>;
    act(() => {
      created = result.current.createTemplate();
    });
    expect(created.id).not.toBe('standard');

    let edited!: ReturnType<typeof result.current.saveTemplate>;
    act(() => {
      edited = result.current.saveTemplate({
        ...created,
        name: 'Club evening portrait',
        report_kinds: ['cross-table'],
        page: { ...created.page, orientation: 'portrait' },
      });
    });
    expect(edited.updatedAt).toBeGreaterThan(0);
    expect(
      getPrintTemplates().find((template) => template.id === created.id)?.name
    ).toBe('Club evening portrait');

    let copy!: StoredPrintTemplate | null;
    act(() => {
      copy = result.current.duplicateTemplate(created.id);
    });
    expect(copy).not.toBeNull();
    expect(copy?.id).not.toBe(created.id);
    expect(copy?.name).toBe('Club evening portrait copy');

    let deleteStandard = false;
    let deleteCopy = false;
    act(() => {
      deleteStandard = result.current.deleteTemplate('standard');
      deleteCopy = result.current.deleteTemplate(copy!.id);
    });
    expect(deleteStandard).toBe(false);
    expect(deleteCopy).toBe(true);
    expect(
      getPrintTemplates().some((template) => template.id === copy!.id)
    ).toBe(false);
  });

  it('resolves explicit assignments before report-kind and default templates', () => {
    const { result } = renderHook(() => usePrintTemplateStore());
    let automatic!: ReturnType<typeof result.current.saveTemplate>;
    let fallback!: ReturnType<typeof result.current.saveTemplate>;
    let explicit!: ReturnType<typeof result.current.saveTemplate>;
    act(() => {
      automatic = result.current.saveTemplate({
        ...standardPrintTemplate(),
        id: 'automatic-cross-table',
        name: 'Automatic cross table',
        report_kinds: ['cross-table'],
        createdAt: 1,
        updatedAt: 1,
      });
      fallback = result.current.saveTemplate({
        ...standardPrintTemplate(),
        id: 'fallback-template',
        name: 'Fallback',
        report_kinds: [],
        createdAt: 1,
        updatedAt: 1,
      });
      explicit = result.current.saveTemplate({
        ...standardPrintTemplate(),
        id: 'explicit-template',
        name: 'Explicit',
        report_kinds: [],
        createdAt: 1,
        updatedAt: 1,
      });
      result.current.setAssignment('default', fallback.id);
    });
    expect(result.current.resolveTemplate('money-prizes').id).toBe(fallback.id);
    expect(result.current.resolveTemplate('cross-table').id).toBe(automatic.id);

    act(() => {
      result.current.setAssignment('cross-table', explicit.id);
    });
    expect(result.current.resolveTemplate('cross-table').id).toBe(explicit.id);

    act(() => {
      result.current.setAssignment('cross-table', null);
      result.current.deleteTemplate(explicit.id);
    });
    expect(result.current.assignments['cross-table']).toBeUndefined();
  });

  it('exports and imports templates with assignments as a round trip', () => {
    const { result } = renderHook(() => usePrintTemplateStore());
    let created!: ReturnType<typeof result.current.saveTemplate>;
    act(() => {
      created = result.current.saveTemplate({
        ...standardPrintTemplate(),
        id: 'portrait-template',
        name: 'Portrait template',
        report_kinds: ['pairing-sheet'],
        createdAt: 10,
        updatedAt: 10,
      });
      result.current.setAssignment('pairing-sheet', created.id);
    });
    const exported = result.current.exportTemplates();

    window.localStorage.clear();
    const importedHook = renderHook(() => usePrintTemplateStore());
    let imported!: ReturnType<
      typeof importedHook.result.current.importTemplates
    >;
    act(() => {
      imported = importedHook.result.current.importTemplates(exported);
    });
    expect(imported.imported).toBeGreaterThanOrEqual(2);
    expect(
      getPrintTemplates().find((template) => template.id === created.id)?.name
    ).toBe('Portrait template');
    expect(getPrintTemplateAssignments()['pairing-sheet']).toBe(created.id);
  });

  it('imports one standalone template object as well as library exports', () => {
    const { result } = renderHook(() => usePrintTemplateStore());
    let imported!: ReturnType<typeof result.current.importTemplates>;
    act(() => {
      imported = result.current.importTemplates(
        JSON.stringify({
          id: 'standalone-template',
          name: 'Standalone',
          page: { orientation: 'portrait' },
        })
      );
    });
    expect(imported.imported).toBe(1);
    expect(
      getPrintTemplates().find(
        (template) => template.id === 'standalone-template'
      )
    ).toMatchObject({ name: 'Standalone' });
  });

  it('rejects duplicate template ids inside one import document', () => {
    const { result } = renderHook(() => usePrintTemplateStore());
    const template = {
      ...standardPrintTemplate(),
      id: 'duplicate-import',
      name: 'Duplicate import',
    };
    expect(() =>
      result.current.importTemplates(
        JSON.stringify({ templates: [template, template] })
      )
    ).toThrow('duplicate template id');
  });

  it('rejects unsupported template-export schema versions', () => {
    const { result } = renderHook(() => usePrintTemplateStore());
    expect(() =>
      result.current.importTemplates(
        JSON.stringify({ schema_version: 99, templates: [] })
      )
    ).toThrow('Unsupported print-template export schema');
  });

  it('normalizes sparse imported template data against the standard shape', () => {
    const normalized = normalizePrintTemplate({
      id: 'sparse',
      name: 'Sparse',
      page: { orientation: 'landscape' },
      columns: { hidden: 'not-an-array' },
    });
    expect(normalized.schema_version).toBe(1);
    expect(normalized.page.orientation).toBe('landscape');
    expect(normalized.page.repeat_table_headers).toBe(true);
    expect(normalized.columns.hidden).toEqual([]);
    expect(normalized.metadata.visible).toBe(true);
  });
});
