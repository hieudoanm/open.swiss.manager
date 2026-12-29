import {
  swissApplyPrintTemplate,
  swissDefaultPrintTemplate,
  swissPrintLayout,
  swissValidatePrintTemplate,
} from '@/lib/swiss';
import { standardPrintTemplate } from '@/lib/print-templates';
import type { Match, Participant, Tournament } from '@/types';

const tournament: Tournament = {
  id: 't1',
  name: 'Template Open',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 16,
  createdAt: 1,
  updatedAt: 1,
  startDate: Date.UTC(2026, 0, 10),
  city: 'Vienna',
};

const participants: Participant[] = [
  { id: 'p1', tournamentId: 't1', name: 'Alice', seed: 1, rating: 2100 },
  { id: 'p2', tournamentId: 't1', name: 'Bob', seed: 2, rating: 2000 },
];

const matches: Match[] = [
  {
    id: 'm1',
    tournamentId: 't1',
    round: 1,
    participant1Id: 'p1',
    participant2Id: 'p2',
    participant1Score: 1,
    participant2Score: 0,
    winnerId: 'p1',
    status: 'completed',
  },
];

const context = {
  tournament: 'Template Open',
  report: 'pairing-sheet',
  round: 1,
  date: '2026-01-10',
  site: 'Vienna',
  generated: '2026-01-11',
  suppress_header_footer: false,
};

describe('WASM print-template engine', () => {
  it('exposes a valid standard template matching current print behavior', async () => {
    const template = await swissDefaultPrintTemplate();
    expect(template.id).toBe('standard');
    expect(template.page.repeat_table_headers).toBe(true);
    expect(template.page.avoid_row_breaks).toBe(true);
    expect(template.metadata.visible).toBe(true);
    expect(template.page_breaks.batch_reports).toBe(true);
    const {
      createdAt: _createdAt,
      updatedAt: _updatedAt,
      ...localStandard
    } = standardPrintTemplate();
    expect(template).toEqual(localStandard);
    const validation = await swissValidatePrintTemplate(template);
    expect(validation).toEqual({ valid: true, errors: [] });
  });

  it('applies page, header, metadata, and column settings to a real print layout', async () => {
    const html = await swissPrintLayout(
      tournament,
      'swiss',
      participants,
      matches,
      'pairing-sheet',
      1,
      () => undefined
    );
    const template = {
      ...standardPrintTemplate(),
      id: 'portrait-test',
      name: 'Portrait test',
      page: {
        ...standardPrintTemplate().page,
        size: 'a5' as const,
        orientation: 'portrait' as const,
        margin_top_mm: 12,
      },
      typography: {
        font_family: 'Arial, Helvetica, sans-serif',
        font_size_pt: 10,
        table_font_scale: 0.9,
      },
      header: {
        ...standardPrintTemplate().header,
        enabled: true,
        center: '{{tournament}} <script>alert(1)</script>',
        include_round: true,
      },
      footer: {
        ...standardPrintTemplate().footer,
        enabled: true,
        right: '{{generated}}',
      },
      columns: {
        order: ['Black', 'White'],
        hidden: ['Rating'],
      },
    };
    const output = await swissApplyPrintTemplate(html, template, context);
    expect(output).toContain('size:a5 portrait');
    expect(output).toContain('margin-top:12mm');
    expect(output).toContain('font-family:Arial, Helvetica, sans-serif');
    expect(output).toContain('font-size:0.9em');
    expect(output).toContain(
      'Template Open &lt;script&gt;alert(1)&lt;/script&gt;'
    );
    expect(output).not.toContain('<script>alert(1)</script>');
    expect(output).toContain('print-template-header');
    expect(output).toContain('print-template-footer');
    expect(output).toContain('2026-01-11');
    expect(output).not.toContain('<th>Rating</th>');
    expect(output.indexOf('<td>Bob</td>')).toBeLessThan(
      output.indexOf('<td>Alice</td>')
    );
  });

  it('reorders and hides metadata rows in controlled report HTML', async () => {
    const html =
      '<!doctype html><html><head><title>x</title></head><body><table class="meta"><tbody><tr><th>City</th><td>Vienna</td></tr><tr><th>Dates</th><td>2026-01-10</td></tr></tbody></table><table><thead><tr><th>Rank</th><th>Player</th></tr></thead><tbody><tr><td>1</td><td>Alice</td></tr></tbody></table></body></html>';
    const template = {
      ...standardPrintTemplate(),
      id: 'metadata-test',
      metadata: {
        visible: true,
        order: ['Dates'],
        hidden: ['City'],
      },
    };
    const output = await swissApplyPrintTemplate(html, template, context);
    expect(output).toContain('Dates');
    expect(output).not.toContain('Vienna');
    expect(output.indexOf('Dates')).toBeLessThan(output.indexOf('Rank'));
  });

  it('validates malformed templates before applying them', async () => {
    const invalid = {
      ...standardPrintTemplate(),
      id: 'invalid',
      name: '',
      typography: {
        font_family: 'x;body{display:none}',
        font_size_pt: 40,
        table_font_scale: 0.1,
      },
    };
    const validation = await swissValidatePrintTemplate(invalid);
    expect(validation.valid).toBe(false);
    expect(validation.errors.join(' ')).toContain('template name');
    expect(validation.errors.join(' ')).toContain('font_size_pt');
    await expect(
      swissApplyPrintTemplate(
        '<!doctype html><html><body>x</body></html>',
        invalid,
        context
      )
    ).rejects.toEqual(expect.stringContaining('template name'));
  });

  it('suppresses running elements for the first pass of batch composition', async () => {
    const template = {
      ...standardPrintTemplate(),
      id: 'batch-part',
      header: {
        ...standardPrintTemplate().header,
        enabled: true,
        center: '{{report}}',
      },
    };
    const output = await swissApplyPrintTemplate(
      '<!doctype html><html><body><h1>Report</h1></body></html>',
      template,
      { ...context, suppress_header_footer: true }
    );
    expect(output).not.toContain('<div class="print-template-header');
  });
});
