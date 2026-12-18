import {
  swissIcuReport,
  swissKnsbReport,
  swissUscfReportZip,
  toWasmPlayers,
} from '@/lib/swiss';
import type { Match, Participant, Tournament } from '@/types';

const baseTournament = (overrides: Partial<Tournament> = {}): Tournament => ({
  id: 't1',
  name: 'Federation Test Open',
  description: '',
  format: 'swiss',
  status: 'completed',
  maxParticipants: 16,
  createdAt: 1,
  updatedAt: 1,
  startDate: Date.UTC(2026, 0, 3),
  endDate: Date.UTC(2026, 0, 3),
  city: 'Austin',
  federation: 'USA',
  chiefArbiter: 'Arbiter <arbiter@example.org>',
  timeControl: 'Game/90',
  rounds: 1,
  ...overrides,
});

const player = (overrides: Partial<Participant>): Participant => ({
  id: overrides.id ?? 'p1',
  tournamentId: 't1',
  name: overrides.name ?? 'Smith, John',
  seed: 1,
  active: true,
  ...overrides,
});

const completedMatch = (
  participant1Id: string,
  participant2Id: string,
  participant1Score = 1,
  participant2Score = 0
): Match => ({
  id: `${participant1Id}-${participant2Id}-r1`,
  tournamentId: 't1',
  round: 1,
  participant1Id,
  participant2Id,
  participant1Score,
  participant2Score,
  winnerId:
    participant1Score === participant2Score
      ? null
      : participant1Score > participant2Score
        ? participant1Id
        : participant2Id,
  status: 'completed',
});

describe('national federation exports', () => {
  it('serializes federation-specific region metadata into the core player model', () => {
    const [wasm] = toWasmPlayers(
      [player({ region: 'TX', nationalId: '12345678', nationalRating: 1800 })],
      []
    );
    expect(wasm.player).toMatchObject({
      region: 'TX',
      national_id: '12345678',
      national_rating: 1800,
    });
  });

  it('generates a validated KNSB fixed-width export', async () => {
    const participants = [
      player({
        id: 'p1',
        name: 'Van Delft, Merijn',
        seed: 1,
        federation: 'NED',
        rating: 2451,
        nationalRating: 2440,
        nationalId: '1234567',
        birthDate: '1986/03/15',
      }),
      player({
        id: 'p2',
        name: 'Bok, Benjamin',
        seed: 2,
        federation: 'NED',
        rating: 2600,
        nationalRating: 2605,
        nationalId: '2345678',
        birthDate: '1984/01/25',
      }),
    ];
    const output = await swissKnsbReport(
      baseTournament({ federation: 'NED' }),
      'swiss',
      participants,
      [completedMatch('p1', 'p2')],
      { contact: 'Arbiter <arbiter@example.org>' }
    );
    expect(output).toContain('012 Federation Test Open');
    expect(output).toContain('132');
    expect(output).toContain('Van Delft, Merijn');
    expect(output).toContain('1234567');
    expect(output).toContain('0002 w 1');
  });

  it('rejects incomplete KNSB data locally', async () => {
    const participants = [
      player({ id: 'p1', federation: 'NED', nationalId: '1234567' }),
      player({ id: 'p2', federation: 'NED', seed: 2 }),
    ];
    const error = await swissKnsbReport(
      baseTournament({ federation: 'NED' }),
      'swiss',
      participants,
      [completedMatch('p1', 'p2')],
      { contact: 'Arbiter <arbiter@example.org>' }
    ).then(
      () => null,
      (reason: unknown) => reason
    );
    expect(String(error)).toContain('relation number or FIDE id');
  });

  it('generates ICU CSV blocks only for Irish players', async () => {
    const participants = [
      player({
        id: 'p1',
        name: 'Fox, Anthony',
        seed: 1,
        federation: 'IRL',
        rating: 2100,
        nationalId: '456',
      }),
      player({
        id: 'p2',
        name: 'Taylor, Peter P.',
        seed: 2,
        federation: 'ENG',
        rating: 2209,
      }),
    ];
    const output = await swissIcuReport(
      baseTournament({
        name: 'Isle of Man Masters, 2007',
        startDate: Date.UTC(2007, 8, 22),
        endDate: Date.UTC(2007, 8, 30),
      }),
      'swiss',
      participants,
      [completedMatch('p2', 'p1')],
      { website: 'https://example.org/event' }
    );
    expect(output).toContain('Event,"Isle of Man Masters, 2007"');
    expect(output).toContain('Player,456,Fox,Anthony');
    expect(output).toContain('1,0,B,Taylor,Peter P.,2209,,ENG');
    expect(output).not.toContain('Player,,Taylor');
  });

  it('generates a binary USCF ZIP archive with the three DBF members', async () => {
    const participants = [
      player({
        id: 'p1',
        name: 'Smith, John',
        seed: 1,
        rating: 1800,
        nationalRating: 1800,
        nationalId: '12345678',
        region: 'TX',
      }),
      player({
        id: 'p2',
        name: 'Jones, Jane',
        seed: 2,
        rating: 1900,
        nationalRating: 1900,
        nationalId: '23456789',
        region: 'TX',
      }),
    ];
    const zip = await swissUscfReportZip(
      baseTournament(),
      'swiss',
      participants,
      [completedMatch('p1', 'p2')],
      {
        eventId: '202601030001',
        affiliateId: '12345678',
        state: 'TX',
        zipCode: '78701',
        country: 'USA',
        chiefTdId: '12345678',
        ratingSystem: 'R',
        sectionType: 'N',
      }
    );
    expect(Array.from(zip.slice(0, 4))).toEqual([0x50, 0x4b, 0x03, 0x04]);
    const text = new TextDecoder('latin1').decode(zip);
    expect(text).toContain('THEXPORT.DBF');
    expect(text).toContain('TSEXPORT.DBF');
    expect(text).toContain('TDEXPORT.DBF');
    expect(text).toContain('W2W');
    expect(text).toContain('L1B');
  });

  it('rejects incomplete USCF member and state identifiers locally', async () => {
    const participants = [
      player({ id: 'p1', nationalId: '12345678', region: 'Texas' }),
      player({ id: 'p2', seed: 2 }),
    ];
    const error = await swissUscfReportZip(
      baseTournament(),
      'swiss',
      participants,
      [completedMatch('p1', 'p2')],
      {
        eventId: '202601030001',
        affiliateId: '12345678',
        state: 'TX',
        zipCode: '78701',
        country: 'USA',
        chiefTdId: '12345678',
        ratingSystem: 'R',
      }
    ).then(
      () => null,
      (reason: unknown) => reason
    );
    expect(String(error)).toMatch(/member id|state\/region/);
  });
});
