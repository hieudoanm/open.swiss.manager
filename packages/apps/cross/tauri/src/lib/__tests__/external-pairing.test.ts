export {};

jest.mock('@tauri-apps/api/core', () => ({
  invoke: jest.fn(),
}));

import { invoke } from '@tauri-apps/api/core';
import { clearAll, db } from '@/lib/db';
import { previewSwissPairings, syncSchedule } from '@/lib/schedule';
import { savePairingSettings } from '@/lib/pairing-settings';
import type { Group, Match, Participant, Tournament } from '@/types';

const mockedInvoke = invoke as jest.MockedFunction<typeof invoke>;

const tournament = (): Tournament => ({
  id: 't1',
  name: 'Cup',
  description: '',
  format: 'swiss',
  status: 'in-progress',
  maxParticipants: 16,
  createdAt: 1,
  updatedAt: 1,
  rounds: 5,
});

const players = (n: number): Participant[] =>
  Array.from({ length: n }, (_, i) => ({
    id: `p${i + 1}`,
    tournamentId: 't1',
    name: `Player ${i + 1}`,
    seed: i + 1,
    rating: 2600 - i * 100,
  }));

const probeResponse = (available = true, autoEngine: 'bbp' | null = 'bbp') => ({
  bbp: {
    available,
    path: available ? '/managed/bbpPairings.exe' : undefined,
    detail: available ? 'bbpPairings is available' : 'bbpPairings missing',
    source: available ? 'managed' : undefined,
  },
  javafo: {
    available: false,
    detail: 'javafo.jar missing',
  },
  autoEngine,
  autoDetail: autoEngine
    ? 'bbpPairings will be used'
    : 'No exact external pairing engine was detected',
});

const mockEngine = (output: string) => {
  mockedInvoke.mockImplementation(async (command, args) => {
    if (command === 'external_pairing_probe') {
      return probeResponse() as never;
    }
    if (command === 'external_pairing_execute') {
      return {
        output,
        stdout: '',
        stderr: '',
        engine: 'bbp',
        path: '/managed/bbpPairings.exe',
        source: 'managed',
      } as never;
    }
    throw new Error(`unexpected command ${command}`);
  });
};

const executeRequests = (): Array<{ trfx: string }> =>
  mockedInvoke.mock.calls
    .filter(([command]) => command === 'external_pairing_execute')
    .map(([, args]) => (args as { request: { trfx: string } }).request);

const pairIds = (matches: Match[]): string[] =>
  matches
    .filter((match) => match.round === 1)
    .sort((a, b) => (a.slotIndex ?? 0) - (b.slotIndex ?? 0))
    .map((match) =>
      [match.participant1Id, match.participant2Id].sort().join('-')
    );

describe('desktop exact external pairing', () => {
  beforeEach(async () => {
    window.localStorage.clear();
    mockedInvoke.mockReset();
    (
      window as unknown as { __TAURI_INTERNALS__: unknown }
    ).__TAURI_INTERNALS__ = {};
    await clearAll();
  });

  afterEach(() => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown })
      .__TAURI_INTERNALS__;
  });

  it('replaces the built-in target round with validated exact-engine pairings', async () => {
    savePairingSettings({ engine: 'bbp' });
    mockEngine('2\n1 4\n2 3\n');

    const groups: Group[] = [];
    const result = await syncSchedule(tournament(), players(4), [], groups);
    const matches = await db.getMatches('t1');

    expect(result.pairing).toMatchObject({
      requested: 'bbp',
      engine: 'bbp',
      exact: true,
      path: '/managed/bbpPairings.exe',
    });
    expect(pairIds(matches)).toEqual(['p1-p4', 'p2-p3']);
    const [request] = executeRequests();
    expect(request.trfx).toContain('012 Cup');
    expect(request.trfx).toContain('062 4');
    expect(request.trfx).toContain('XXR 5');
    expect(request.trfx).toContain('XXC white1');
  });

  it('marks inactive players unavailable in deterministic TRF(x) input', async () => {
    savePairingSettings({ engine: 'bbp' });
    mockEngine('2\n1 3\n2 0\n');
    const participants = players(4).map((participant, index) =>
      index === 3
        ? { ...participant, active: false, withdrawnRound: 1 }
        : participant
    );

    const groups: Group[] = [];
    await syncSchedule(tournament(), participants, [], groups);

    const [request] = executeRequests();
    const inactiveLine = request.trfx
      .split('\r\n')
      .find((line) => line.includes('Player 4'));
    expect(inactiveLine?.endsWith('  0000 - Z')).toBe(true);
    const matches = await db.getMatches('t1');
    expect(
      matches.flatMap((match) => [match.participant1Id, match.participant2Id])
    ).not.toContain('p4');
  });

  it('preserves published manual pairings instead of recomputing a locked round', async () => {
    savePairingSettings({ engine: 'bbp' });
    mockEngine('2\n1 4\n2 3\n');

    await syncSchedule(tournament(), players(4), [], []);
    const matches = await db.getMatches('t1');
    const first = matches.find(
      (match) => match.round === 1 && match.slotIndex === 0
    );
    expect(first).toBeDefined();
    const manual = {
      ...first!,
      participant1Id: 'p4',
      participant2Id: 'p1',
      manual: true,
    };
    const merged = matches.map((match) =>
      match.id === manual.id ? manual : match
    );
    await db.updateMatch(manual);
    mockedInvoke.mockClear();

    await syncSchedule(tournament(), players(4), merged, []);

    const after = await db.getMatches('t1');
    const preserved = after.find((match) => match.id === manual.id);
    expect([preserved?.participant1Id, preserved?.participant2Id]).toEqual([
      'p4',
      'p1',
    ]);
    expect(
      mockedInvoke.mock.calls.filter(
        ([command]) => command === 'external_pairing_execute'
      )
    ).toHaveLength(0);
  });

  it('falls back clearly in automatic mode when exact output is inconsistent', async () => {
    savePairingSettings({ engine: 'auto' });
    mockEngine('1\n1 2\n');

    const groups: Group[] = [];
    const result = await syncSchedule(tournament(), players(4), [], groups);

    expect(result.pairing?.exact).toBe(false);
    expect(result.pairing?.warning).toContain('omitted active player');
    const matches = await db.getMatches('t1');
    expect(pairIds(matches)).toEqual(['p1-p3', 'p2-p4']);
  });

  it('never silently falls back when an explicit exact engine is unavailable', async () => {
    savePairingSettings({ engine: 'bbp' });
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'external_pairing_probe') {
        return probeResponse(false, null) as never;
      }
      throw new Error('execute must not be reached');
    });

    await expect(
      syncSchedule(tournament(), players(4), [], [])
    ).rejects.toThrow(/bbpPairings missing.*Settings/);
    expect(
      mockedInvoke.mock.calls.filter(
        ([command]) => command === 'external_pairing_execute'
      )
    ).toHaveLength(0);
  });

  it('rejects malformed exact output instead of importing duplicate pairings', async () => {
    savePairingSettings({ engine: 'auto' });
    mockEngine('1\n1 1\n');

    const result = await syncSchedule(tournament(), players(4), [], []);

    expect(result.pairing?.exact).toBe(false);
    expect(result.pairing?.warning).toContain('self-pairing');
  });

  it('holds later exact rounds for explicit preview before publication', async () => {
    savePairingSettings({ engine: 'bbp' });
    let output = '2\n1 4\n2 3\n';
    mockedInvoke.mockImplementation(async (command) => {
      if (command === 'external_pairing_probe') {
        return probeResponse() as never;
      }
      if (command === 'external_pairing_execute') {
        return {
          output,
          stdout: '',
          stderr: '',
          engine: 'bbp',
          path: '/managed/bbpPairings.exe',
          source: 'managed',
        } as never;
      }
      throw new Error(`unexpected command ${command}`);
    });

    const participants = players(4);
    const liveMatches: Match[] = [];
    await syncSchedule(tournament(), participants, liveMatches, []);
    const roundOne = await db.getMatches('t1');
    expect(roundOne.filter((match) => match.round === 1)).toHaveLength(2);
    const completedRound = roundOne.map((match) => ({
      ...match,
      participant1Score: 1,
      participant2Score: 0,
      winnerId: match.participant1Id,
      status: 'completed' as const,
    }));
    for (const match of completedRound) await db.updateMatch(match);
    mockedInvoke.mockClear();
    output = '2\n1 2\n3 4\n';

    const held = await syncSchedule(
      tournament(),
      participants,
      completedRound,
      []
    );

    expect(held.created).toBe(0);
    expect(
      (await db.getMatches('t1')).filter((match) => match.round === 2)
    ).toHaveLength(0);
    expect(
      mockedInvoke.mock.calls.filter(
        ([command]) => command === 'external_pairing_execute'
      )
    ).toHaveLength(0);

    const preview = await previewSwissPairings(
      tournament(),
      participants,
      completedRound,
      []
    );
    expect(preview.round).toBe(2);
    expect(preview.rows).toHaveLength(2);
    expect(
      mockedInvoke.mock.calls.filter(
        ([command]) => command === 'external_pairing_execute'
      )
    ).toHaveLength(1);

    await syncSchedule(
      tournament(),
      participants,
      completedRound,
      [],
      preview.plan
    );
    expect(
      (await db.getMatches('t1')).filter((match) => match.round === 2)
    ).toHaveLength(2);
    expect(
      mockedInvoke.mock.calls.filter(
        ([command]) => command === 'external_pairing_execute'
      )
    ).toHaveLength(1);
  });

  it('previews exact pairings read-only and publishes the same plan without re-executing', async () => {
    savePairingSettings({ engine: 'bbp' });
    mockEngine('2\n1 4\n 2 3\n'.replace(' 2 3', '2 3'));

    const participants = players(4);
    const preview = await previewSwissPairings(
      tournament(),
      participants,
      [],
      []
    );

    expect(await db.getMatches('t1')).toHaveLength(0);
    expect(preview.round).toBe(1);
    expect(preview.rows).toHaveLength(2);
    expect(
      mockedInvoke.mock.calls.filter(
        ([command]) => command === 'external_pairing_execute'
      )
    ).toHaveLength(1);

    const result = await syncSchedule(
      tournament(),
      participants,
      [],
      [],
      preview.plan
    );

    expect(result.pairing).toMatchObject({ engine: 'bbp', exact: true });
    expect(
      mockedInvoke.mock.calls.filter(
        ([command]) => command === 'external_pairing_execute'
      )
    ).toHaveLength(1);
    expect(pairIds(await db.getMatches('t1'))).toEqual(['p1-p4', 'p2-p3']);
  });

  it('refuses to publish a stale exact preview after pairing-relevant state changes', async () => {
    savePairingSettings({ engine: 'bbp' });
    mockEngine('2\n1 4\n2 3\n');
    const participants = players(4);
    const preview = await previewSwissPairings(
      tournament(),
      participants,
      [],
      []
    );

    participants[0].rating = 2599;

    await expect(
      syncSchedule(tournament(), participants, [], [], preview.plan)
    ).rejects.toThrow(/pairing preview is stale/);
    expect(await db.getMatches('t1')).toHaveLength(0);
    expect(
      mockedInvoke.mock.calls.filter(
        ([command]) => command === 'external_pairing_execute'
      )
    ).toHaveLength(1);
  });
});
