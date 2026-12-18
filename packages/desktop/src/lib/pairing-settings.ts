export type PairingEnginePreference = 'auto' | 'builtin' | 'bbp' | 'javafo';

export interface PairingSettings {
  engine: PairingEnginePreference;
  bbpPath?: string;
  javafoJarPath?: string;
  javaPath?: string;
}

export const DEFAULT_PAIRING_SETTINGS: PairingSettings = {
  engine: 'auto',
};

const STORAGE_KEY = 'swiss-manager-pairing-settings';
const ENGINES: ReadonlySet<PairingEnginePreference> = new Set([
  'auto',
  'builtin',
  'bbp',
  'javafo',
]);

const clean = (value: unknown): string | undefined =>
  typeof value === 'string' && value.trim() ? value.trim() : undefined;

export const normalizePairingSettings = (
  input?: Partial<PairingSettings> | null
): PairingSettings => ({
  engine: input?.engine && ENGINES.has(input.engine) ? input.engine : 'auto',
  bbpPath: clean(input?.bbpPath),
  javafoJarPath: clean(input?.javafoJarPath),
  javaPath: clean(input?.javaPath),
});

export const loadPairingSettings = (): PairingSettings => {
  if (typeof window === 'undefined') return DEFAULT_PAIRING_SETTINGS;
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_PAIRING_SETTINGS;
    return normalizePairingSettings(
      JSON.parse(raw) as Partial<PairingSettings>
    );
  } catch {
    return DEFAULT_PAIRING_SETTINGS;
  }
};

export const savePairingSettings = (settings: PairingSettings): void => {
  if (typeof window === 'undefined') return;
  window.localStorage.setItem(
    STORAGE_KEY,
    JSON.stringify(normalizePairingSettings(settings))
  );
};
