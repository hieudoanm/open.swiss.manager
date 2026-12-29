import { invoke } from '@tauri-apps/api/core';
import type { PairingSettings } from '@/lib/pairing-settings';
import {
  swissExternalPairingInput,
  swissExternalPairingParse,
  type SwissPairing,
} from '@/lib/swiss';

export type ExactPairingEngine = 'bbp' | 'javafo';

export interface EngineProbe {
  available: boolean;
  path?: string;
  detail: string;
  source?: string;
}

export interface JavafoProbe {
  available: boolean;
  jarPath?: string;
  javaPath?: string;
  detail: string;
  source?: string;
}

export interface PairingProbeResponse {
  bbp: EngineProbe;
  javafo: JavafoProbe;
  autoEngine?: ExactPairingEngine | null;
  autoDetail: string;
}

interface PairingExecuteResponse {
  output: string;
  stdout: string;
  stderr: string;
  engine: ExactPairingEngine;
  path: string;
  source: string;
}

export interface ExactPairingResult {
  pairings: SwissPairing[];
  engine: ExactPairingEngine;
  path: string;
  source: string;
  stdout: string;
  stderr: string;
}

export const isTauriRuntime = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const unavailableEngine = (detail: string): EngineProbe => ({
  available: false,
  detail,
});

const browserProbe = (detail: string): PairingProbeResponse => ({
  bbp: unavailableEngine(detail),
  javafo: {
    available: false,
    detail,
  },
  autoEngine: null,
  autoDetail: detail,
});

export const probeExternalPairing = async (
  settings: PairingSettings
): Promise<PairingProbeResponse> => {
  if (!isTauriRuntime()) {
    return browserProbe(
      'Exact external pairing requires the Tauri desktop shell; the browser development runtime uses the built-in approximation'
    );
  }
  try {
    return await invoke<PairingProbeResponse>('external_pairing_probe', {
      request: {
        bbpPath: settings.bbpPath,
        javafoJarPath: settings.javafoJarPath,
        javaPath: settings.javaPath,
      },
    });
  } catch (error) {
    return browserProbe(
      `Could not inspect external pairing engines: ${
        error instanceof Error ? error.message : String(error)
      }`
    );
  }
};

/// Install or update the managed bbpPairings engine through the desktop
/// shell. The shell selects a checked official prebuilt archive when one
/// exists for the current platform/architecture and otherwise builds the
/// pinned upstream source tag in the per-user OpenSwissManager data directory.
export const installBbpPairings = async (): Promise<EngineProbe> => {
  if (!isTauriRuntime()) {
    throw new Error(
      'Managed bbpPairings installation requires the Tauri desktop shell'
    );
  }
  return invoke<EngineProbe>('external_pairing_install_bbp');
};

export const exactEngineAvailable = (
  probe: PairingProbeResponse,
  engine: ExactPairingEngine
): boolean => (engine === 'bbp' ? probe.bbp.available : probe.javafo.available);

export const exactEngineDetail = (
  probe: PairingProbeResponse,
  engine: ExactPairingEngine
): string => (engine === 'bbp' ? probe.bbp.detail : probe.javafo.detail);

/// Execute one exact-engine pairing request. This function deliberately does
/// not fall back to the internal approximation: callers decide whether an
/// auto-mode failure may be downgraded, while explicit engine selection must
/// surface the error unchanged.
export const executeExactPairing = async (input: {
  engine: ExactPairingEngine;
  settings: PairingSettings;
  metaJson: string;
  playerJson: string;
  targetRound: number;
  unavailableIds: number[];
}): Promise<ExactPairingResult> => {
  if (!isTauriRuntime()) {
    throw new Error(
      'Exact external pairing requires the Tauri desktop shell; use automatic mode in the browser or run the desktop app'
    );
  }
  const trfx = await swissExternalPairingInput(
    input.metaJson,
    input.playerJson,
    input.targetRound,
    input.unavailableIds,
    input.engine
  );
  const response = await invoke<PairingExecuteResponse>(
    'external_pairing_execute',
    {
      request: {
        engine: input.engine,
        trfx,
        bbpPath: input.settings.bbpPath,
        javafoJarPath: input.settings.javafoJarPath,
        javaPath: input.settings.javaPath,
      },
    }
  );
  try {
    const pairings = await swissExternalPairingParse(
      response.output,
      input.playerJson,
      input.targetRound
    );
    return {
      pairings,
      engine: response.engine,
      path: response.path,
      source: response.source,
      stdout: response.stdout,
      stderr: response.stderr,
    };
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    const stderr = response.stderr.trim();
    throw new Error(
      `${response.engine} returned inconsistent pairings: ${detail}${
        stderr ? ` (engine stderr: ${stderr})` : ''
      }`
    );
  }
};
