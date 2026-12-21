import { readFile } from 'fs/promises';
import path from 'path';
import {
  playersJson,
  swissExternalPairingInput,
  swissExternalPairingParse,
  swissTournamentMeta,
} from '@/lib/swiss';
import type { Match, Participant, Tournament } from '@/types';

const fixturePath = (name: string) =>
  path.join(
    process.cwd(),
    '..',
    '..',
    '..',
    '..',
    'crates',
    'swiss-core',
    'tests',
    'fixtures',
    name
  );

const desktopParticipant = (
  index: number,
  name: string,
  rating: number,
  federation: string,
  sex: string,
  birthDate: string,
  extra: Partial<Participant> = {}
): Participant => ({
  id: `p${index}`,
  tournamentId: 'desktop-t1',
  name,
  seed: index,
  rating,
  title: index === 1 ? 'GM' : index === 2 ? 'IM' : undefined,
  fideId: 100000 + index,
  federation,
  sex,
  birthDate,
  ...extra,
});

const desktopMatch = (
  id: string,
  round: number,
  white: string,
  black: string | null,
  whiteScore: number | null,
  blackScore: number | null,
  winner: string | null,
  status: Match['status'] = 'completed',
  byeType?: Match['byeType']
): Match => ({
  id,
  tournamentId: 'desktop-t1',
  round,
  participant1Id: white,
  participant2Id: black,
  participant1Score: whiteScore,
  participant2Score: blackScore,
  winnerId: winner,
  status,
  byeType,
});

const desktopFixtureModel = (): {
  tournament: Tournament;
  participants: Participant[];
  matches: Match[];
} => ({
  tournament: {
    id: 'desktop-t1',
    name: 'Exact Open',
    description: '',
    format: 'swiss',
    status: 'in-progress',
    maxParticipants: 16,
    createdAt: 1,
    updatedAt: 1,
    city: 'Vienna',
    federation: 'AUT',
    startDate: Date.UTC(2026, 0, 2),
    endDate: Date.UTC(2026, 0, 6),
    chiefArbiter: 'IA Example',
    deputyArbiter: 'FA Example',
    timeControl: '90+30',
    rounds: 5,
    acceleration: 'baku',
    byePoints: 0.5,
  },
  participants: [
    desktopParticipant(1, 'Alpha, Alice', 2600, 'AUT', 'w', '1990/01/01'),
    desktopParticipant(2, 'Beta, Bob', 2500, 'GER', 'm', '1991/02/02'),
    desktopParticipant(3, 'Gamma, Gail', 2400, 'NED', 'w', '1992/03/03'),
    desktopParticipant(4, 'Delta, Dana', 2300, 'FRA', 'w', '1993/04/04'),
    desktopParticipant(5, 'Echo, Eve', 2200, 'ITA', 'w', '1994/05/05'),
    desktopParticipant(6, 'Zeta, Zach', 2100, 'ESP', 'm', '1995/06/06'),
    desktopParticipant(7, 'Hotel, Hank', 2000, 'POL', 'm', '1996/07/07'),
    desktopParticipant(8, 'Indigo, Ivy', 1900, 'SWE', 'w', '1997/08/08', {
      active: false,
      withdrawnRound: 4,
      rankCorrection: 1,
    }),
  ],
  matches: [
    desktopMatch('m1', 1, 'p1', 'p5', 1, 0, 'p1'),
    desktopMatch('m2', 1, 'p2', 'p6', 0.5, 0.5, null),
    desktopMatch('m3', 1, 'p3', 'p7', null, null, 'p3', 'walkover'),
    desktopMatch('m4', 1, 'p4', 'p8', null, null, 'p8', 'walkover'),
    desktopMatch('m5', 2, 'p2', 'p1', 1, 0, 'p2'),
    desktopMatch('m6', 2, 'p4', 'p5', 1, 0, 'p4'),
    desktopMatch(
      'm7',
      2,
      'p3',
      null,
      0.5,
      0,
      null,
      'completed',
      'pairing_allocated'
    ),
    desktopMatch('m8', 2, 'p6', null, 1, 0, 'p6', 'completed', 'requested'),
    desktopMatch('m9', 2, 'p8', null, 0, 0, null, 'completed', 'requested'),
    desktopMatch('m10', 3, 'p1', 'p3', 0.5, 0.5, null),
    desktopMatch('m11', 3, 'p4', 'p2', 1, 0, 'p4'),
    desktopMatch('m12', 3, 'p5', null, 0.5, 0, null, 'completed', 'requested'),
    desktopMatch('m13', 3, 'p6', 'p8', 1, 0, 'p6'),
  ],
});

describe('external pairing TRF(x) interchange parity', () => {
  test('desktop WASM input matches the byte-exact core golden file', async () => {
    const fixture = JSON.parse(
      await readFile(fixturePath('pairing-trfx-case.json'), 'utf8')
    ) as {
      meta: unknown;
      target_round: number;
      unavailable_ids: number[];
      players: unknown[];
    };
    const actual = await swissExternalPairingInput(
      JSON.stringify(fixture.meta),
      JSON.stringify(fixture.players),
      fixture.target_round,
      fixture.unavailable_ids,
      'bbp'
    );
    const expected = await readFile(
      fixturePath('pairing-trfx-case.expected.trfx'),
      'utf8'
    );
    expect(actual).toBe(expected);
  });

  test('desktop parser preserves the externally validated output shape', async () => {
    const fixture = JSON.parse(
      await readFile(fixturePath('pairing-trfx-case.json'), 'utf8')
    ) as { target_round: number; players: unknown[] };
    const parsed = await swissExternalPairingParse(
      '4\n3 6\n1 4\n5 2\n7 0\n',
      JSON.stringify(fixture.players),
      fixture.target_round
    );
    expect(parsed).toHaveLength(4);
    expect(parsed[0].white_id).toBe(3);
    expect(parsed[0].black_id).toBe(6);
    expect(parsed[3].white_id).toBe(7);
    expect(parsed[3].black_id).toBeNull();
  });

  test('manual additional points are rejected instead of silently mispairing score groups', async () => {
    const fixture = JSON.parse(
      await readFile(fixturePath('pairing-trfx-case.json'), 'utf8')
    ) as {
      meta: unknown;
      target_round: number;
      unavailable_ids: number[];
      players: Array<{ player: Record<string, unknown> }>;
    };
    fixture.players[7].player.additional_points = 0.5;
    await expect(
      swissExternalPairingInput(
        JSON.stringify(fixture.meta),
        JSON.stringify(fixture.players),
        fixture.target_round,
        fixture.unavailable_ids,
        'bbp'
      )
    ).rejects.toEqual(
      expect.stringMatching(/additional\/free points.*wrong score groups/)
    );
  });

  test('javafo dialect uses documented XXS scoring lines and exact TRF bye codes', async () => {
    const fixture = JSON.parse(
      await readFile(fixturePath('pairing-trfx-case.json'), 'utf8')
    ) as {
      meta: unknown;
      target_round: number;
      unavailable_ids: number[];
      players: unknown[];
    };
    const actual = await swissExternalPairingInput(
      JSON.stringify(fixture.meta),
      JSON.stringify(fixture.players),
      fixture.target_round,
      fixture.unavailable_ids,
      'javafo'
    );
    expect(actual).not.toContain('BBW');
    expect(actual).not.toContain('BBD');
    expect(actual).not.toContain('BBU');
    expect(actual).toContain('XXS  W=1.0\r\n');
    expect(actual).toContain('XXS  D=0.5\r\n');
    expect(actual).toContain('XXS  PAB=0.5\r\n');
    expect(actual).toContain('  0000 - U');
    expect(actual).toContain('  0000 - F');
    expect(actual).toContain('  0000 - H');
    expect(actual).toContain('  0000 - Z');
  });

  test('desktop tournament serialization matches the same byte-exact CLI/core interchange', async () => {
    const { tournament, participants, matches } = desktopFixtureModel();
    const playerJson = playersJson(participants, matches);
    const actual = await swissExternalPairingInput(
      JSON.stringify(swissTournamentMeta(tournament, 'swiss')),
      playerJson,
      4,
      [8],
      'bbp'
    );
    const expected = await readFile(
      fixturePath('pairing-trfx-case.expected.trfx'),
      'utf8'
    );
    expect(actual).toBe(expected);
  });
});
