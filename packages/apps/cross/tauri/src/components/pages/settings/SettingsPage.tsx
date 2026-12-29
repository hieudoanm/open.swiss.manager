'use client';

import type { FC } from 'react';
import { useEffect, useState } from 'react';
import { SettingRow } from './SettingRow';
import { SettingSection } from './SettingSection';
import type { TournamentFormat } from '@/types';
import { LANGUAGE_NAMES, useI18n, type Lang } from '@/lib/i18n';
import {
  loadPairingSettings,
  savePairingSettings,
  type PairingEnginePreference,
  type PairingSettings,
} from '@/lib/pairing-settings';
import {
  installBbpPairings,
  isTauriRuntime,
  probeExternalPairing,
  type PairingProbeResponse,
} from '@/lib/external-pairing';

export const SettingsPage: FC = () => {
  const { lang, setLang, t } = useI18n();
  const [theme, setTheme] = useState('nothing');
  const [dateTimeFormat, setDateTimeFormat] = useState('24h');
  const [timezone, setTimezone] = useState('UTC');
  const [defaultFormat, setDefaultFormat] =
    useState<TournamentFormat>('single-elimination');
  const [defaultMaxParticipants, setDefaultMaxParticipants] = useState(16);
  const [autoSave, setAutoSave] = useState(true);
  const [pairingSettings, setPairingSettings] = useState<PairingSettings>({
    engine: 'auto',
  });
  const [pairingProbe, setPairingProbe] = useState<PairingProbeResponse | null>(
    null
  );
  const [installingBbp, setInstallingBbp] = useState(false);
  const [bbpInstallMessage, setBbpInstallMessage] = useState<string | null>(
    null
  );
  const [bbpInstallIsError, setBbpInstallIsError] = useState(false);

  useEffect(() => {
    const loaded = loadPairingSettings();
    setPairingSettings(loaded);
    let live = true;
    probeExternalPairing(loaded).then((probe) => {
      if (live) setPairingProbe(probe);
    });
    return () => {
      live = false;
    };
  }, []);

  const updatePairingSettings = (patch: Partial<PairingSettings>): void => {
    const next = { ...pairingSettings, ...patch };
    setPairingSettings(next);
    savePairingSettings(next);
    void probeExternalPairing(next).then(setPairingProbe);
  };

  const installManagedBbp = async (): Promise<void> => {
    setInstallingBbp(true);
    setBbpInstallMessage(null);
    setBbpInstallIsError(false);
    try {
      const installed = await installBbpPairings();
      const refreshed = await probeExternalPairing(pairingSettings);
      setPairingProbe({
        ...refreshed,
        bbp: installed,
      });
      setBbpInstallMessage(installed.detail);
    } catch (error) {
      setBbpInstallIsError(true);
      setBbpInstallMessage(
        error instanceof Error ? error.message : String(error)
      );
    } finally {
      setInstallingBbp(false);
    }
  };

  return (
    <div className="flex min-h-dvh flex-col items-center px-6">
      <p className="text-base-content/50 mb-6 text-xs tracking-[0.2em] uppercase">
        {t('nav.settings')}
      </p>

      <h1 className="mb-3">{t('nav.settings')}</h1>

      <p className="text-base-content/50 mb-10 max-w-sm text-center text-sm">
        {t('settings.tagline')}
      </p>

      <div className="mx-auto flex w-full max-w-6xl flex-col gap-6 px-4 sm:px-6">
        <SettingSection title={t('settings.language')}>
          <SettingRow
            label={t('settings.language')}
            description={t('settings.languageHint')}>
            <select
              className="select select-bordered select-sm w-40"
              value={lang}
              onChange={(e) => setLang(e.target.value as Lang)}>
              {Object.entries(LANGUAGE_NAMES).map(([code, name]) => (
                <option key={code} value={code}>
                  {name}
                </option>
              ))}
            </select>
          </SettingRow>
        </SettingSection>

        <SettingSection title={t('settings.appearance')}>
          <SettingRow
            label={t('settings.theme')}
            description={t('settings.themeHint')}>
            <select
              className="select select-bordered select-sm w-40"
              value={theme}
              onChange={(e) => setTheme(e.target.value)}>
              <option value="nothing">Nothing</option>
              <option value="dark">Dark</option>
              <option value="light">Light</option>
              <option value="night">Night</option>
              <option value="dim">Dim</option>
              <option value="dracula">Dracula</option>
              <option value="nord">Nord</option>
            </select>
          </SettingRow>
        </SettingSection>

        <SettingSection title={t('settings.dateTime')}>
          <SettingRow
            label={t('settings.dateTimeFormat')}
            description={t('settings.dateTimeHint')}>
            <select
              className="select select-bordered select-sm w-40"
              value={dateTimeFormat}
              onChange={(e) => setDateTimeFormat(e.target.value)}>
              <option value="12h">12-hour (AM/PM)</option>
              <option value="24h">24-hour</option>
              <option value="iso">ISO 8601</option>
              <option value="relative">Relative</option>
            </select>
          </SettingRow>

          <SettingRow
            label={t('settings.timezone')}
            description={t('settings.timezoneHint')}>
            <select
              className="select select-bordered select-sm w-40"
              value={timezone}
              onChange={(e) => setTimezone(e.target.value)}>
              <option value="UTC">UTC</option>
              <option value="America/New_York">Eastern (ET)</option>
              <option value="America/Chicago">Central (CT)</option>
              <option value="America/Denver">Mountain (MT)</option>
              <option value="America/Los_Angeles">Pacific (PT)</option>
              <option value="Asia/Tokyo">Tokyo (JST)</option>
              <option value="Asia/Seoul">Seoul (KST)</option>
              <option value="Asia/Shanghai">Shanghai (CST)</option>
              <option value="Asia/Ho_Chi_Minh">Ho Chi Minh (ICT)</option>
              <option value="Europe/London">London (GMT)</option>
            </select>
          </SettingRow>
        </SettingSection>

        <SettingSection title={t('settings.pairing')}>
          <SettingRow
            label={t('settings.pairingEngine')}
            description={t('settings.pairingEngineHint')}>
            <select
              className="select select-bordered select-sm w-56"
              value={pairingSettings.engine}
              onChange={(e) =>
                updatePairingSettings({
                  engine: e.target.value as PairingEnginePreference,
                })
              }>
              <option value="auto">{t('settings.pairing.auto')}</option>
              <option value="bbp">{t('settings.pairing.bbp')}</option>
              <option value="javafo">{t('settings.pairing.javafo')}</option>
              <option value="builtin">{t('settings.pairing.builtin')}</option>
            </select>
          </SettingRow>

          <SettingRow
            label={t('settings.bbpPath')}
            description={t('settings.bbpPathHint')}>
            <input
              className="input input-bordered input-sm w-72"
              value={pairingSettings.bbpPath ?? ''}
              placeholder="bbpPairings.exe"
              onChange={(e) =>
                updatePairingSettings({ bbpPath: e.target.value })
              }
            />
          </SettingRow>

          <SettingRow
            label={t('settings.javafoJarPath')}
            description={t('settings.javafoJarPathHint')}>
            <input
              className="input input-bordered input-sm w-72"
              value={pairingSettings.javafoJarPath ?? ''}
              placeholder="javafo.jar"
              onChange={(e) =>
                updatePairingSettings({ javafoJarPath: e.target.value })
              }
            />
          </SettingRow>

          <SettingRow
            label={t('settings.javaPath')}
            description={t('settings.javaPathHint')}>
            <input
              className="input input-bordered input-sm w-72"
              value={pairingSettings.javaPath ?? ''}
              placeholder="java"
              onChange={(e) =>
                updatePairingSettings({ javaPath: e.target.value })
              }
            />
          </SettingRow>

          <div className="border-base-content/10 rounded-xl border p-3 text-xs">
            <p className="font-medium">{t('settings.pairingStatus')}</p>
            <p className="text-base-content/60 mt-1">
              {pairingProbe?.autoDetail ?? t('common.loading')}
            </p>
            {pairingProbe && (
              <div className="text-base-content/50 mt-2 flex flex-col gap-1">
                <span>
                  bbpPairings: {pairingProbe.bbp.detail}
                  {pairingProbe.bbp.path
                    ? ` — ${pairingProbe.bbp.path} (${pairingProbe.bbp.source ?? 'unknown source'})`
                    : ''}
                </span>
                <span>
                  JaVaFo: {pairingProbe.javafo.detail}
                  {pairingProbe.javafo.jarPath
                    ? ` — ${pairingProbe.javafo.jarPath} (${pairingProbe.javafo.source ?? 'unknown source'})`
                    : ''}
                </span>
              </div>
            )}
            <p className="text-base-content/50 mt-2">
              {t('settings.pairingInstallHint')}
            </p>
            <div className="mt-3 flex flex-wrap items-center gap-2">
              <button
                type="button"
                className="btn btn-outline btn-xs"
                disabled={installingBbp || !isTauriRuntime()}
                onClick={() => void installManagedBbp()}>
                {installingBbp
                  ? t('settings.installingBbp')
                  : t('settings.installBbp')}
              </button>
              <span className="text-base-content/50">
                {t('settings.installBbpHint')}
              </span>
            </div>
            {bbpInstallMessage && (
              <p
                className={`mt-2 ${
                  bbpInstallIsError ? 'text-error' : 'text-success'
                }`}
                role="status">
                {bbpInstallMessage}
              </p>
            )}
          </div>
        </SettingSection>

        <SettingSection title={t('settings.defaults')}>
          <SettingRow
            label={t('settings.defaultFormat')}
            description={t('settings.defaultFormatHint')}>
            <select
              className="select select-bordered select-sm w-40"
              value={defaultFormat}
              onChange={(e) =>
                setDefaultFormat(e.target.value as TournamentFormat)
              }>
              <option value="single-elimination">
                {t('format.single-elimination')}
              </option>
              <option value="double-elimination">
                {t('format.double-elimination')}
              </option>
              <option value="round-robin">{t('format.round-robin')}</option>
              <option value="swiss">{t('format.swiss')}</option>
              <option value="group-stage">{t('format.group-stage')}</option>
              <option value="double-round-robin">
                {t('format.double-round-robin')}
              </option>
            </select>
          </SettingRow>

          <SettingRow
            label={t('settings.defaultMax')}
            description={t('settings.defaultMaxHint')}>
            <select
              className="select select-bordered select-sm w-40"
              value={defaultMaxParticipants}
              onChange={(e) =>
                setDefaultMaxParticipants(Number(e.target.value))
              }>
              {[4, 8, 16, 32, 64].map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          </SettingRow>

          <SettingRow
            label={t('settings.autoSave')}
            description={t('settings.autoSaveHint')}>
            <input
              type="checkbox"
              className="toggle toggle-primary toggle-sm"
              checked={autoSave}
              onChange={(e) => setAutoSave(e.target.checked)}
            />
          </SettingRow>
        </SettingSection>
      </div>
    </div>
  );
};
