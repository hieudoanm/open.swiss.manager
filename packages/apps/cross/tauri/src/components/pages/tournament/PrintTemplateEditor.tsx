import type { ChangeEvent, FC } from 'react';
import { useEffect, useRef, useState } from 'react';
import { useI18n } from '@/lib/i18n';
import { readFileAsText } from '@/lib/import';
import { downloadFile } from '@/lib/export';
import {
  printTemplateEntriesFromImport,
  type PrintTemplateStore,
  type StoredPrintTemplate,
} from '@/lib/print-templates';
import { swissValidatePrintTemplate } from '@/lib/swiss';
import type {
  SwissPrintHeaderFooter,
  SwissPrintOrientation,
  SwissPrintPageSize,
} from '@/lib/swiss-types';

interface PrintTemplateEditorProps {
  store: PrintTemplateStore;
  reportKinds: { kind: string; label: string }[];
  activeKind: string;
  disabled?: boolean;
  onPreview: (template: StoredPrintTemplate) => Promise<void>;
}

const cloneTemplate = (template: StoredPrintTemplate): StoredPrintTemplate =>
  JSON.parse(JSON.stringify(template)) as StoredPrintTemplate;

const listToText = (values: string[]): string => values.join(', ');

const textToList = (value: string): string[] =>
  value
    .split(',')
    .map((entry) => entry.trim())
    .filter(Boolean);

const optionalNumberInput = (value: string): number | null => {
  if (!value.trim()) return null;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : null;
};

interface HeaderFooterEditorProps {
  title: string;
  value: SwissPrintHeaderFooter;
  disabled?: boolean;
  onChange: (value: SwissPrintHeaderFooter) => void;
}

const HeaderFooterEditor: FC<HeaderFooterEditorProps> = ({
  title,
  value,
  disabled = false,
  onChange,
}) => {
  const { t } = useI18n();
  const update = (patch: Partial<SwissPrintHeaderFooter>): void => {
    onChange({ ...value, ...patch });
  };
  return (
    <fieldset className="border-base-content/10 rounded-xl border p-3">
      <legend className="px-1 text-sm font-medium">{title}</legend>
      <label className="mb-3 flex items-center gap-2 text-sm">
        <input
          type="checkbox"
          className="checkbox checkbox-sm"
          checked={value.enabled}
          disabled={disabled}
          onChange={(event) => update({ enabled: event.target.checked })}
        />
        {t('tournament.printTemplateEnabled')}
      </label>
      <div className="grid gap-2 md:grid-cols-3">
        {(['left', 'center', 'right'] as const).map((part) => (
          <label key={part} className="form-control">
            <span className="label-text mb-1 text-xs">
              {part === 'left'
                ? t('tournament.printTemplateLeft')
                : part === 'center'
                  ? t('tournament.printTemplateCenter')
                  : t('tournament.printTemplateRight')}
            </span>
            <input
              className="input input-bordered input-sm"
              value={value[part]}
              disabled={disabled}
              onChange={(event) => update({ [part]: event.target.value })}
              placeholder="{{tournament}}"
            />
          </label>
        ))}
      </div>
      <p className="text-base-content/60 mt-3 text-xs">
        {t('tournament.printTemplatePlaceholdersHelp')}
      </p>
      <div className="mt-3 flex flex-wrap gap-x-4 gap-y-2 text-sm">
        {(
          [
            ['include_tournament', 'tournament.printTemplateIncludeTournament'],
            ['include_report', 'tournament.printTemplateIncludeReport'],
            ['include_round', 'tournament.printTemplateIncludeRound'],
            ['include_date', 'tournament.printTemplateIncludeDate'],
            ['include_generated', 'tournament.printTemplateIncludeGenerated'],
          ] as const
        ).map(([field, label]) => (
          <label key={field} className="flex items-center gap-2">
            <input
              type="checkbox"
              className="checkbox checkbox-xs"
              checked={value[field]}
              disabled={disabled}
              onChange={(event) => update({ [field]: event.target.checked })}
            />
            {t(label)}
          </label>
        ))}
      </div>
    </fieldset>
  );
};

export const PrintTemplateEditor: FC<PrintTemplateEditorProps> = ({
  store,
  reportKinds,
  activeKind,
  disabled = false,
  onPreview,
}) => {
  const { t } = useI18n();
  const importInputRef = useRef<HTMLInputElement>(null);
  const [selectedId, setSelectedId] = useState(
    () => store.resolveTemplate(activeKind).id
  );
  const [draft, setDraft] = useState<StoredPrintTemplate>(() =>
    cloneTemplate(store.resolveTemplate(activeKind))
  );
  const [dirty, setDirty] = useState(false);
  const [validationErrors, setValidationErrors] = useState<string[]>([]);
  const [status, setStatus] = useState<string | null>(null);
  const [validating, setValidating] = useState(false);
  const initializedSelectionRef = useRef(false);

  useEffect(() => {
    if (!store.loaded || initializedSelectionRef.current) return;
    initializedSelectionRef.current = true;
    const resolved = store.resolveTemplate(activeKind);
    setSelectedId(resolved.id);
    setDraft(cloneTemplate(resolved));
  }, [store, activeKind]);

  useEffect(() => {
    const selected = store.templates.find(
      (template) => template.id === selectedId
    );
    if (selected && !dirty) {
      setDraft(cloneTemplate(selected));
    }
  }, [store.templates, selectedId, dirty]);

  const readOnly = disabled || draft.id === 'standard';

  const mutate = (recipe: (next: StoredPrintTemplate) => void): void => {
    const next = cloneTemplate(draft);
    recipe(next);
    setDraft(next);
    setDirty(true);
    setStatus(null);
  };

  const validateTemplate = async (
    template: StoredPrintTemplate
  ): Promise<string[]> => {
    try {
      const validation = await swissValidatePrintTemplate(template);
      return validation.errors;
    } catch (error) {
      return [error instanceof Error ? error.message : String(error)];
    }
  };

  const validateDraft = async (): Promise<boolean> => {
    setValidating(true);
    const errors = await validateTemplate(draft);
    setValidationErrors(errors);
    setValidating(false);
    return errors.length === 0;
  };

  const saveDraft = async (): Promise<void> => {
    if (!(await validateDraft())) return;
    const saved = store.saveTemplate(draft);
    setSelectedId(saved.id);
    setDraft(cloneTemplate(saved));
    setDirty(false);
    setStatus(t('tournament.printTemplateSaved'));
  };

  const chooseTemplate = (template: StoredPrintTemplate): void => {
    setSelectedId(template.id);
    setDraft(cloneTemplate(template));
    setDirty(false);
    setValidationErrors([]);
    setStatus(null);
  };

  const selectTemplate = (id: string): void => {
    const selected = store.templates.find((template) => template.id === id);
    if (!selected) return;
    chooseTemplate(selected);
  };

  const createTemplate = (): void => {
    chooseTemplate(store.createTemplate());
  };

  const duplicateTemplate = (): void => {
    const copy = store.duplicateTemplate(draft.id);
    if (copy) chooseTemplate(copy);
  };

  const deleteTemplate = (): void => {
    if (!store.deleteTemplate(draft.id)) return;
    const fallback = store.templates.find(
      (template) => template.id !== draft.id
    );
    selectTemplate(fallback?.id ?? 'standard');
  };

  const importTemplates = async (
    event: ChangeEvent<HTMLInputElement>
  ): Promise<void> => {
    const file = event.target.files?.[0];
    if (!file) return;
    try {
      const input = await readFileAsText(file);
      const parsed = JSON.parse(input) as unknown;
      const rawTemplates = printTemplateEntriesFromImport(parsed);
      if (rawTemplates.length === 0) {
        throw new Error('template or templates array missing');
      }
      const errors: string[] = [];
      for (const [index, raw] of rawTemplates.entries()) {
        try {
          const validation = await swissValidatePrintTemplate(
            raw as Parameters<typeof swissValidatePrintTemplate>[0]
          );
          errors.push(
            ...validation.errors.map(
              (error) => `Template ${index + 1}: ${error}`
            )
          );
        } catch (error) {
          errors.push(
            `Template ${index + 1}: ${error instanceof Error ? error.message : String(error)}`
          );
        }
      }
      if (errors.length > 0) {
        setValidationErrors(errors);
        setStatus(t('tournament.printTemplateImportInvalid'));
        return;
      }
      const result = store.importTemplates(input);
      setValidationErrors([]);
      setStatus(
        t('tournament.printTemplateImported', {
          count: String(result.imported),
        })
      );
    } catch (error) {
      setStatus(error instanceof Error ? error.message : String(error));
    } finally {
      if (importInputRef.current) importInputRef.current.value = '';
    }
  };

  const updateList = (
    section: 'metadata' | 'columns',
    field: 'order' | 'hidden',
    value: string
  ): void => {
    mutate((next) => {
      next[section][field] = textToList(value);
    });
  };

  const automaticKind = (kind: string): boolean =>
    draft.report_kinds.includes(kind);

  return (
    <div className="border-base-content/10 bg-base-200 rounded-2xl border p-4">
      <div className="mb-3 flex flex-wrap items-start justify-between gap-3">
        <div>
          <h3 className="font-semibold">{t('tournament.printTemplates')}</h3>
          <p className="text-base-content/60 max-w-3xl text-sm">
            {t('tournament.printTemplatesHelp')}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            className="btn btn-outline btn-xs"
            onClick={createTemplate}
            disabled={disabled}>
            {t('tournament.printTemplateNew')}
          </button>
          <button
            type="button"
            className="btn btn-outline btn-xs"
            onClick={duplicateTemplate}
            disabled={disabled}>
            {t('tournament.printTemplateDuplicate')}
          </button>
          <button
            type="button"
            className="btn btn-error btn-outline btn-xs"
            onClick={deleteTemplate}
            disabled={disabled || draft.id === 'standard'}>
            {t('tournament.printTemplateDelete')}
          </button>
        </div>
      </div>

      <div className="grid gap-4 xl:grid-cols-[16rem_1fr]">
        <div>
          <label className="form-control">
            <span className="label-text mb-1">
              {t('tournament.printTemplateSelect')}
            </span>
            <select
              className="select select-bordered select-sm"
              value={selectedId}
              disabled={disabled}
              onChange={(event) => selectTemplate(event.target.value)}>
              {store.templates.map((template) => (
                <option key={template.id} value={template.id}>
                  {template.name}
                </option>
              ))}
            </select>
          </label>
          <div className="mt-3 flex flex-wrap gap-2">
            <button
              type="button"
              className="btn btn-primary btn-xs"
              onClick={() => void saveDraft()}
              disabled={readOnly || validating || !dirty}>
              {validating ? (
                <span className="loading loading-spinner loading-xs" />
              ) : null}
              {t('common.save')}
            </button>
            <button
              type="button"
              className="btn btn-neutral btn-xs"
              onClick={() => void onPreview(draft)}
              disabled={disabled}>
              {t('tournament.printTemplatePreview')}
            </button>
            <button
              type="button"
              className="btn btn-outline btn-xs"
              onClick={() =>
                downloadFile(
                  store.exportTemplates(),
                  'print-templates.json',
                  'application/json;charset=utf-8'
                )
              }
              disabled={disabled}>
              {t('tournament.printTemplateExport')}
            </button>
            <button
              type="button"
              className="btn btn-outline btn-xs"
              onClick={() => importInputRef.current?.click()}
              disabled={disabled}>
              {t('tournament.printTemplateImport')}
            </button>
            <input
              ref={importInputRef}
              type="file"
              accept=".json,application/json"
              className="hidden"
              onChange={(event) => void importTemplates(event)}
            />
          </div>
          {draft.id === 'standard' ? (
            <p className="text-base-content/60 mt-2 text-xs">
              {t('tournament.printTemplateStandardReadOnly')}
            </p>
          ) : null}
          {status ? (
            <p className="text-base-content/70 mt-2 text-xs">{status}</p>
          ) : null}
          {validationErrors.length > 0 ? (
            <div className="text-error mt-2 space-y-1 text-xs" role="alert">
              {validationErrors.slice(0, 4).map((error, index) => (
                <p key={`${index}-${error}`}>{error}</p>
              ))}
            </div>
          ) : null}
        </div>

        <div className="space-y-4">
          <div className="grid gap-3 md:grid-cols-2">
            <label className="form-control">
              <span className="label-text mb-1">
                {t('tournament.printTemplateName')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={draft.name}
                disabled={readOnly}
                onChange={(event) =>
                  mutate((next) => {
                    next.name = event.target.value;
                  })
                }
              />
            </label>
            <label className="form-control">
              <span className="label-text mb-1">
                {t('tournament.printTemplateDescription')}
              </span>
              <input
                className="input input-bordered input-sm"
                value={draft.description}
                disabled={readOnly}
                onChange={(event) =>
                  mutate((next) => {
                    next.description = event.target.value;
                  })
                }
              />
            </label>
          </div>

          <details className="collapse-arrow border-base-content/10 bg-base-100 collapse border">
            <summary className="collapse-title min-h-0 py-2 text-sm font-medium">
              {t('tournament.printTemplatePageSetup')}
            </summary>
            <div className="collapse-content">
              <div className="grid gap-3 md:grid-cols-3">
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplatePageSize')}
                  </span>
                  <select
                    className="select select-bordered select-sm"
                    value={draft.page.size ?? ''}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.page.size = (event.target.value || null) as
                          typeof next.page.size | null;
                      })
                    }>
                    <option value="">
                      {t('tournament.printTemplateReportDefault')}
                    </option>
                    <option value="a4">A4</option>
                    <option value="a5">A5</option>
                    <option value="letter">Letter</option>
                  </select>
                </label>
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplateOrientation')}
                  </span>
                  <select
                    className="select select-bordered select-sm"
                    value={draft.page.orientation ?? ''}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.page.orientation = (event.target.value || null) as
                          typeof next.page.orientation | null;
                      })
                    }>
                    <option value="">
                      {t('tournament.printTemplateReportDefault')}
                    </option>
                    <option value="portrait">
                      {t('tournament.printTemplatePortrait')}
                    </option>
                    <option value="landscape">
                      {t('tournament.printTemplateLandscape')}
                    </option>
                  </select>
                </label>
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplateFontSize')}
                  </span>
                  <input
                    type="number"
                    min={6}
                    max={24}
                    step={0.5}
                    className="input input-bordered input-sm"
                    value={draft.typography.font_size_pt ?? ''}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.typography.font_size_pt = optionalNumberInput(
                          event.target.value
                        );
                      })
                    }
                  />
                </label>
              </div>
              <div className="mt-3 grid gap-3 md:grid-cols-4">
                {(
                  [
                    ['margin_top_mm', 'tournament.printTemplateMarginTop'],
                    ['margin_right_mm', 'tournament.printTemplateMarginRight'],
                    [
                      'margin_bottom_mm',
                      'tournament.printTemplateMarginBottom',
                    ],
                    ['margin_left_mm', 'tournament.printTemplateMarginLeft'],
                  ] as const
                ).map(([field, label]) => (
                  <label key={field} className="form-control">
                    <span className="label-text mb-1">{t(label)}</span>
                    <input
                      type="number"
                      min={0}
                      max={40}
                      step={1}
                      className="input input-bordered input-sm"
                      value={draft.page[field] ?? ''}
                      disabled={readOnly}
                      onChange={(event) =>
                        mutate((next) => {
                          next.page[field] = optionalNumberInput(
                            event.target.value
                          );
                        })
                      }
                    />
                  </label>
                ))}
              </div>
              <div className="mt-3 grid gap-3 md:grid-cols-2">
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplateFontFamily')}
                  </span>
                  <input
                    className="input input-bordered input-sm"
                    value={draft.typography.font_family}
                    disabled={readOnly}
                    placeholder="Arial, Helvetica, sans-serif"
                    onChange={(event) =>
                      mutate((next) => {
                        next.typography.font_family = event.target.value;
                      })
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplateTableScale')}
                  </span>
                  <input
                    type="number"
                    min={0.6}
                    max={1.8}
                    step={0.05}
                    className="input input-bordered input-sm"
                    value={draft.typography.table_font_scale}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.typography.table_font_scale =
                          optionalNumberInput(event.target.value) ?? 1;
                      })
                    }
                  />
                </label>
              </div>
              <div className="mt-3 flex flex-wrap gap-4 text-sm">
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    className="checkbox checkbox-sm"
                    checked={draft.page.repeat_table_headers}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.page.repeat_table_headers = event.target.checked;
                      })
                    }
                  />
                  {t('tournament.printTemplateRepeatHeaders')}
                </label>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    className="checkbox checkbox-sm"
                    checked={draft.page.avoid_row_breaks}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.page.avoid_row_breaks = event.target.checked;
                      })
                    }
                  />
                  {t('tournament.printTemplateAvoidRowBreaks')}
                </label>
              </div>
            </div>
          </details>

          <div className="grid gap-3 xl:grid-cols-2">
            <HeaderFooterEditor
              title={t('tournament.printTemplateHeader')}
              value={draft.header}
              disabled={readOnly}
              onChange={(value) =>
                mutate((next) => {
                  next.header = value;
                })
              }
            />
            <HeaderFooterEditor
              title={t('tournament.printTemplateFooter')}
              value={draft.footer}
              disabled={readOnly}
              onChange={(value) =>
                mutate((next) => {
                  next.footer = value;
                })
              }
            />
          </div>

          <details className="collapse-arrow border-base-content/10 bg-base-100 collapse border">
            <summary className="collapse-title min-h-0 py-2 text-sm font-medium">
              {t('tournament.printTemplateContent')}
            </summary>
            <div className="collapse-content space-y-3">
              <p className="text-base-content/60 text-xs">
                {t('tournament.printTemplateContentHelp')}
              </p>
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  className="checkbox checkbox-sm"
                  checked={draft.metadata.visible}
                  disabled={readOnly}
                  onChange={(event) =>
                    mutate((next) => {
                      next.metadata.visible = event.target.checked;
                    })
                  }
                />
                {t('tournament.printTemplateShowMetadata')}
              </label>
              <div className="grid gap-3 md:grid-cols-2">
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplateMetadataOrder')}
                  </span>
                  <input
                    className="input input-bordered input-sm"
                    value={listToText(draft.metadata.order)}
                    disabled={readOnly}
                    onChange={(event) =>
                      updateList('metadata', 'order', event.target.value)
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplateMetadataHidden')}
                  </span>
                  <input
                    className="input input-bordered input-sm"
                    value={listToText(draft.metadata.hidden)}
                    disabled={readOnly}
                    onChange={(event) =>
                      updateList('metadata', 'hidden', event.target.value)
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplateColumnOrder')}
                  </span>
                  <input
                    className="input input-bordered input-sm"
                    value={listToText(draft.columns.order)}
                    disabled={readOnly}
                    placeholder="Board, White, Black"
                    onChange={(event) =>
                      updateList('columns', 'order', event.target.value)
                    }
                  />
                </label>
                <label className="form-control">
                  <span className="label-text mb-1">
                    {t('tournament.printTemplateHiddenColumns')}
                  </span>
                  <input
                    className="input input-bordered input-sm"
                    value={listToText(draft.columns.hidden)}
                    disabled={readOnly}
                    placeholder="Rating"
                    onChange={(event) =>
                      updateList('columns', 'hidden', event.target.value)
                    }
                  />
                </label>
              </div>
              <div className="flex flex-wrap gap-4 text-sm">
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    className="checkbox checkbox-sm"
                    checked={draft.page_breaks.batch_reports}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.page_breaks.batch_reports = event.target.checked;
                      })
                    }
                  />
                  {t('tournament.printTemplateBatchBreaks')}
                </label>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    className="checkbox checkbox-sm"
                    checked={draft.page_breaks.before_h2}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.page_breaks.before_h2 = event.target.checked;
                      })
                    }
                  />
                  {t('tournament.printTemplateBreakH2')}
                </label>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    className="checkbox checkbox-sm"
                    checked={draft.page_breaks.before_h3}
                    disabled={readOnly}
                    onChange={(event) =>
                      mutate((next) => {
                        next.page_breaks.before_h3 = event.target.checked;
                      })
                    }
                  />
                  {t('tournament.printTemplateBreakH3')}
                </label>
              </div>
            </div>
          </details>

          <details className="collapse-arrow border-base-content/10 bg-base-100 collapse border">
            <summary className="collapse-title min-h-0 py-2 text-sm font-medium">
              {t('tournament.printTemplateAssignments')}
            </summary>
            <div className="collapse-content">
              <p className="text-base-content/60 mb-3 text-xs">
                {t('tournament.printTemplateAssignmentsHelp')}
              </p>
              <div className="mb-4 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                {reportKinds.map(({ kind, label }) => (
                  <label key={kind} className="flex items-center gap-2 text-sm">
                    <input
                      type="checkbox"
                      className="checkbox checkbox-xs"
                      aria-label={t(
                        'tournament.printTemplateUseAutomatically',
                        {
                          report: label,
                        }
                      )}
                      checked={automaticKind(kind)}
                      disabled={readOnly}
                      onChange={(event) =>
                        mutate((next) => {
                          next.report_kinds = event.target.checked
                            ? [...new Set([...next.report_kinds, kind])]
                            : next.report_kinds.filter(
                                (entry) => entry !== kind
                              );
                        })
                      }
                    />
                    {label}
                  </label>
                ))}
              </div>
              <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
                {['default', ...reportKinds.map(({ kind }) => kind)].map(
                  (kind) => (
                    <label key={kind} className="form-control">
                      <span className="label-text mb-1 text-xs">
                        {kind === 'default'
                          ? t('tournament.printTemplateDefaultAssignment')
                          : (reportKinds.find((entry) => entry.kind === kind)
                              ?.label ?? kind)}
                      </span>
                      <select
                        className="select select-bordered select-xs"
                        aria-label={
                          kind === 'default'
                            ? t('tournament.printTemplateDefaultAssignment')
                            : t('tournament.printTemplateAssignmentFor', {
                                report:
                                  reportKinds.find(
                                    (entry) => entry.kind === kind
                                  )?.label ?? kind,
                              })
                        }
                        value={store.assignments[kind] ?? ''}
                        disabled={disabled}
                        onChange={(event) =>
                          store.setAssignment(kind, event.target.value || null)
                        }>
                        <option value="">
                          {t('tournament.printTemplateAutomatic')}
                        </option>
                        {store.templates.map((template) => (
                          <option key={template.id} value={template.id}>
                            {template.name}
                          </option>
                        ))}
                      </select>
                    </label>
                  )
                )}
              </div>
            </div>
          </details>
        </div>
      </div>
    </div>
  );
};
