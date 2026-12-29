import { useEffect, useState } from 'react';
import type { SwissPrintTemplate } from '@/lib/swiss-types';

const TEMPLATES_KEY = 'swiss-manager-print-templates';
const ASSIGNMENTS_KEY = 'swiss-manager-print-template-assignments';
export const PRINT_TEMPLATE_EXPORT_VERSION = 1;

export interface StoredPrintTemplate extends SwissPrintTemplate {
  createdAt: number;
  updatedAt: number;
}

export interface PrintTemplateImportResult {
  imported: number;
  templateNames: string[];
}

export interface PrintTemplateStore {
  templates: StoredPrintTemplate[];
  assignments: Record<string, string>;
  loaded: boolean;
  createTemplate: () => StoredPrintTemplate;
  saveTemplate: (template: StoredPrintTemplate) => StoredPrintTemplate;
  duplicateTemplate: (id: string) => StoredPrintTemplate | null;
  deleteTemplate: (id: string) => boolean;
  setAssignment: (reportKind: string, templateId: string | null) => void;
  resolveTemplate: (reportKind: string) => StoredPrintTemplate;
  exportTemplates: () => string;
  importTemplates: (input: string) => PrintTemplateImportResult;
}

export const generatePrintTemplateId = (): string =>
  `print-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;

export const standardPrintTemplate = (): StoredPrintTemplate => ({
  schema_version: 1,
  id: 'standard',
  name: 'Standard print layout',
  description:
    'Preserves the generated report layout while making print behavior explicit.',
  report_kinds: [],
  page: {
    size: null,
    orientation: null,
    margin_top_mm: null,
    margin_right_mm: null,
    margin_bottom_mm: null,
    margin_left_mm: null,
    repeat_table_headers: true,
    avoid_row_breaks: true,
  },
  typography: {
    font_family: '',
    font_size_pt: null,
    table_font_scale: 1,
  },
  header: {
    enabled: false,
    left: '',
    center: '',
    right: '',
    include_tournament: false,
    include_report: false,
    include_round: false,
    include_date: false,
    include_generated: false,
  },
  footer: {
    enabled: false,
    left: '',
    center: '',
    right: '',
    include_tournament: false,
    include_report: false,
    include_round: false,
    include_date: false,
    include_generated: false,
  },
  metadata: {
    visible: true,
    order: [],
    hidden: [],
  },
  columns: {
    order: [],
    hidden: [],
  },
  page_breaks: {
    batch_reports: true,
    before_h2: false,
    before_h3: false,
  },
  createdAt: 0,
  updatedAt: 0,
});

export const printTemplateEntriesFromImport = (parsed: unknown): unknown[] => {
  const container = (parsed ?? {}) as { templates?: unknown };
  if (Array.isArray(parsed)) return parsed;
  if (Array.isArray(container.templates)) return container.templates;
  if (
    parsed &&
    typeof parsed === 'object' &&
    !Array.isArray(parsed) &&
    ('id' in parsed || 'name' in parsed || 'page' in parsed)
  ) {
    return [parsed];
  }
  return [];
};

const normalizeStringList = (value: unknown): string[] =>
  Array.isArray(value)
    ? value.filter((entry): entry is string => typeof entry === 'string')
    : [];

export const normalizePrintTemplate = (
  value: unknown,
  id: string = generatePrintTemplateId()
): SwissPrintTemplate => {
  const standard = standardPrintTemplate();
  const candidate = (value ?? {}) as Partial<SwissPrintTemplate>;
  return {
    ...standard,
    ...candidate,
    schema_version:
      typeof candidate.schema_version === 'number'
        ? candidate.schema_version
        : 1,
    id:
      typeof candidate.id === 'string' && candidate.id.trim()
        ? candidate.id
        : id,
    name:
      typeof candidate.name === 'string' && candidate.name.trim()
        ? candidate.name
        : 'Imported print template',
    description:
      typeof candidate.description === 'string' ? candidate.description : '',
    report_kinds: normalizeStringList(candidate.report_kinds),
    page: { ...standard.page, ...(candidate.page ?? {}) },
    typography: { ...standard.typography, ...(candidate.typography ?? {}) },
    header: { ...standard.header, ...(candidate.header ?? {}) },
    footer: { ...standard.footer, ...(candidate.footer ?? {}) },
    metadata: {
      ...standard.metadata,
      ...(candidate.metadata ?? {}),
      order: normalizeStringList(candidate.metadata?.order),
      hidden: normalizeStringList(candidate.metadata?.hidden),
    },
    columns: {
      ...standard.columns,
      ...(candidate.columns ?? {}),
      order: normalizeStringList(candidate.columns?.order),
      hidden: normalizeStringList(candidate.columns?.hidden),
    },
    page_breaks: { ...standard.page_breaks, ...(candidate.page_breaks ?? {}) },
  };
};

const normalizeStoredTemplate = (
  value: unknown,
  index: number
): StoredPrintTemplate => {
  const normalized = normalizePrintTemplate(
    value,
    index === 0 ? 'standard' : generatePrintTemplateId()
  );
  const candidate = (value ?? {}) as Partial<StoredPrintTemplate>;
  const stored = {
    ...normalized,
    createdAt:
      typeof candidate.createdAt === 'number' ? candidate.createdAt : 0,
    updatedAt:
      typeof candidate.updatedAt === 'number' ? candidate.updatedAt : 0,
  };
  return stored.id === 'standard'
    ? {
        ...standardPrintTemplate(),
        createdAt: stored.createdAt,
        updatedAt: stored.updatedAt,
      }
    : stored;
};

const writeTemplates = (templates: StoredPrintTemplate[]): void => {
  if (typeof window === 'undefined') return;
  window.localStorage.setItem(TEMPLATES_KEY, JSON.stringify(templates));
};

export const getPrintTemplates = (): StoredPrintTemplate[] => {
  if (typeof window === 'undefined') return [standardPrintTemplate()];
  try {
    const raw = window.localStorage.getItem(TEMPLATES_KEY);
    if (!raw) {
      const migrated = [standardPrintTemplate()];
      writeTemplates(migrated);
      return migrated;
    }
    const parsed = JSON.parse(raw);
    const templates = (Array.isArray(parsed) ? parsed : []).map(
      normalizeStoredTemplate
    );
    if (!templates.some((template) => template.id === 'standard')) {
      templates.unshift(standardPrintTemplate());
      writeTemplates(templates);
    }
    return templates;
  } catch {
    return [standardPrintTemplate()];
  }
};

const writeAssignments = (assignments: Record<string, string>): void => {
  if (typeof window === 'undefined') return;
  window.localStorage.setItem(ASSIGNMENTS_KEY, JSON.stringify(assignments));
};

export const getPrintTemplateAssignments = (): Record<string, string> => {
  if (typeof window === 'undefined') return { default: 'standard' };
  try {
    const raw = window.localStorage.getItem(ASSIGNMENTS_KEY);
    const parsed = raw ? JSON.parse(raw) : null;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      return { default: 'standard' };
    }
    return Object.fromEntries(
      Object.entries(parsed as Record<string, unknown>).filter(
        (entry): entry is [string, string] => typeof entry[1] === 'string'
      )
    );
  } catch {
    return { default: 'standard' };
  }
};

const resolveFrom = (
  templates: StoredPrintTemplate[],
  assignments: Record<string, string>,
  reportKind: string
): StoredPrintTemplate => {
  const byId = new Map(templates.map((template) => [template.id, template]));
  const explicit = assignments[reportKind];
  if (explicit && byId.has(explicit)) return byId.get(explicit)!;
  const intended = templates.find(
    (template) =>
      template.report_kinds.includes(reportKind) ||
      template.report_kinds.includes('*')
  );
  if (intended) return intended;
  const fallback = assignments.default;
  if (fallback && byId.has(fallback)) return byId.get(fallback)!;
  return byId.get('standard') ?? templates[0] ?? standardPrintTemplate();
};

export const usePrintTemplateStore = (): PrintTemplateStore => {
  const [templates, setTemplates] = useState<StoredPrintTemplate[]>(() => [
    standardPrintTemplate(),
  ]);
  const [assignments, setAssignments] = useState<Record<string, string>>(
    () => ({
      default: 'standard',
    })
  );
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    setTemplates(getPrintTemplates());
    setAssignments(getPrintTemplateAssignments());
    setLoaded(true);
  }, []);

  const persistTemplates = (
    next: StoredPrintTemplate[]
  ): StoredPrintTemplate[] => {
    writeTemplates(next);
    setTemplates(next);
    return next;
  };

  const saveTemplate = (template: StoredPrintTemplate): StoredPrintTemplate => {
    const now = Date.now();
    const normalized = normalizeStoredTemplate(template, 1);
    const stored: StoredPrintTemplate = {
      ...normalized,
      createdAt: template.createdAt || now,
      updatedAt: now,
    };
    const current = getPrintTemplates();
    const index = current.findIndex((entry) => entry.id === stored.id);
    if (index >= 0) {
      current[index] = stored;
    } else {
      current.push(stored);
    }
    persistTemplates(current);
    return stored;
  };

  const createTemplate = (): StoredPrintTemplate => {
    const now = Date.now();
    const created: StoredPrintTemplate = {
      ...standardPrintTemplate(),
      id: generatePrintTemplateId(),
      name: 'Custom print layout',
      description: '',
      createdAt: now,
      updatedAt: now,
    };
    persistTemplates([...getPrintTemplates(), created]);
    return created;
  };

  const duplicateTemplate = (id: string): StoredPrintTemplate | null => {
    const source = getPrintTemplates().find((template) => template.id === id);
    if (!source) return null;
    const now = Date.now();
    const copy: StoredPrintTemplate = {
      ...source,
      id: generatePrintTemplateId(),
      name: `${source.name} copy`,
      createdAt: now,
      updatedAt: now,
    };
    persistTemplates([...getPrintTemplates(), copy]);
    return copy;
  };

  const deleteTemplate = (id: string): boolean => {
    if (id === 'standard') return false;
    const next = getPrintTemplates().filter((template) => template.id !== id);
    if (next.length === getPrintTemplates().length) return false;
    persistTemplates(next);
    const nextAssignments = Object.fromEntries(
      Object.entries(getPrintTemplateAssignments()).filter(
        ([, templateId]) => templateId !== id
      )
    );
    if (!nextAssignments.default) nextAssignments.default = 'standard';
    writeAssignments(nextAssignments);
    setAssignments(nextAssignments);
    return true;
  };

  const setAssignment = (
    reportKind: string,
    templateId: string | null
  ): void => {
    const next = { ...getPrintTemplateAssignments() };
    if (templateId) {
      next[reportKind] = templateId;
    } else {
      delete next[reportKind];
    }
    if (!next.default) next.default = 'standard';
    writeAssignments(next);
    setAssignments(next);
  };

  const exportTemplates = (): string =>
    JSON.stringify(
      {
        schema_version: PRINT_TEMPLATE_EXPORT_VERSION,
        exported_at: new Date().toISOString(),
        templates: getPrintTemplates(),
        assignments: getPrintTemplateAssignments(),
      },
      null,
      2
    );

  const importTemplates = (input: string): PrintTemplateImportResult => {
    const parsed = JSON.parse(input) as unknown;
    const container = (parsed ?? {}) as {
      schema_version?: unknown;
      templates?: unknown;
      assignments?: unknown;
    };
    if (
      !Array.isArray(parsed) &&
      container.schema_version !== undefined &&
      container.schema_version !== PRINT_TEMPLATE_EXPORT_VERSION
    ) {
      throw new Error(
        `Unsupported print-template export schema ${String(container.schema_version)}`
      );
    }
    const rawTemplates = printTemplateEntriesFromImport(parsed);
    if (rawTemplates.length === 0) {
      throw new Error(
        'Print-template import does not contain a template or templates array'
      );
    }
    const current = getPrintTemplates();
    const byId = new Map(current.map((template) => [template.id, template]));
    const importedTemplates: StoredPrintTemplate[] = [];
    const importedIds = new Set<string>();
    rawTemplates.forEach((raw, index) => {
      const normalized = normalizeStoredTemplate(raw, index + 1);
      if (importedIds.has(normalized.id)) {
        throw new Error(
          `Print-template import contains duplicate template id '${normalized.id}'`
        );
      }
      importedIds.add(normalized.id);
      const now = Date.now();
      const stored: StoredPrintTemplate = {
        ...normalized,
        createdAt: normalized.createdAt || now,
        updatedAt: now,
      };
      byId.set(stored.id, stored);
      importedTemplates.push(stored);
    });
    persistTemplates([...byId.values()]);
    if (
      container.assignments &&
      typeof container.assignments === 'object' &&
      !Array.isArray(container.assignments)
    ) {
      const validIds = new Set([...byId.keys()]);
      const nextAssignments = Object.fromEntries(
        Object.entries(container.assignments as Record<string, unknown>).filter(
          (entry): entry is [string, string] =>
            typeof entry[1] === 'string' && validIds.has(entry[1])
        )
      );
      if (!nextAssignments.default) nextAssignments.default = 'standard';
      writeAssignments(nextAssignments);
      setAssignments(nextAssignments);
    }
    return {
      imported: importedTemplates.length,
      templateNames: importedTemplates.map((template) => template.name),
    };
  };

  return {
    templates,
    assignments,
    loaded,
    createTemplate,
    saveTemplate,
    duplicateTemplate,
    deleteTemplate,
    setAssignment,
    resolveTemplate: (reportKind) =>
      resolveFrom(templates, assignments, reportKind),
    exportTemplates,
    importTemplates,
  };
};
