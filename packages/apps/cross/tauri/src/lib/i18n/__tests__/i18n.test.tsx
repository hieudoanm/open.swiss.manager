import { fireEvent, render, screen } from '@testing-library/react';
import type { FC } from 'react';
import { I18nProvider, LANGUAGE_NAMES, useI18n } from '@/lib/i18n';

const Probe: FC = () => {
  const { lang, setLang, t } = useI18n();
  return (
    <div>
      <span data-testid="lang">{lang}</span>
      <span data-testid="save">{t('common.save')}</span>
      <span data-testid="round">{t('common.roundN', { n: '3' })}</span>
      <span data-testid="named">
        {t('common.deleteNamed', { name: 'Cup' })}
      </span>
      <button onClick={() => setLang('de')}>de</button>
      <button onClick={() => setLang('es')}>es</button>
      <button onClick={() => setLang('fr')}>fr</button>
      <button onClick={() => setLang('it')}>it</button>
      <button onClick={() => setLang('nl')}>nl</button>
      <button onClick={() => setLang('pt')}>pt</button>
      <button onClick={() => setLang('ar')}>ar</button>
      <button onClick={() => setLang('zh')}>zh</button>
      <button onClick={() => setLang('af')}>af</button>
      <button onClick={() => setLang('en')}>en</button>
    </div>
  );
};

const renderProbe = (): void => {
  render(
    <I18nProvider>
      <Probe />
    </I18nProvider>
  );
};

describe('i18n', () => {
  beforeEach(() => localStorage.clear());

  it('defaults to English and interpolates vars', () => {
    renderProbe();
    expect(screen.getByTestId('lang')).toHaveTextContent('en');
    expect(screen.getByTestId('save')).toHaveTextContent('Save');
    expect(screen.getByTestId('round')).toHaveTextContent('Round 3');
    expect(screen.getByTestId('named')).toHaveTextContent('Delete "Cup"?');
  });

  it('switches to German and persists the choice', () => {
    renderProbe();
    fireEvent.click(screen.getByText('de'));
    expect(screen.getByTestId('lang')).toHaveTextContent('de');
    expect(screen.getByTestId('save')).toHaveTextContent('Speichern');
    expect(localStorage.getItem('swiss-manager.lang')).toBe('de');
    fireEvent.click(screen.getByText('en'));
    expect(screen.getByTestId('save')).toHaveTextContent('Save');
  });

  it('switches to Spanish and French', () => {
    renderProbe();
    fireEvent.click(screen.getByText('es'));
    expect(screen.getByTestId('save')).toHaveTextContent('Guardar');
    expect(screen.getByTestId('round')).toHaveTextContent('Ronda 3');
    fireEvent.click(screen.getByText('fr'));
    expect(screen.getByTestId('save')).toHaveTextContent('Enregistrer');
    expect(screen.getByTestId('round')).toHaveTextContent('Ronde 3');
  });

  it('switches to Italian, Dutch, and Portuguese', () => {
    renderProbe();
    fireEvent.click(screen.getByText('it'));
    expect(screen.getByTestId('save')).toHaveTextContent('Salva');
    expect(screen.getByTestId('round')).toHaveTextContent('Turno 3');
    fireEvent.click(screen.getByText('nl'));
    expect(screen.getByTestId('save')).toHaveTextContent('Opslaan');
    expect(screen.getByTestId('round')).toHaveTextContent('Ronde 3');
    fireEvent.click(screen.getByText('pt'));
    expect(screen.getByTestId('save')).toHaveTextContent('Guardar');
    expect(screen.getByTestId('round')).toHaveTextContent('Ronda 3');
  });

  it('exposes the complete forty-language catalogue', () => {
    expect(Object.keys(LANGUAGE_NAMES)).toHaveLength(40);
    for (const code of [
      'ar',
      'zh',
      'ru',
      'uk',
      'af',
      'kk',
      'ky',
      'tg',
      'tk',
      'uz',
    ]) {
      expect(LANGUAGE_NAMES).toHaveProperty(code);
    }
  });

  it('switches extended catalogue languages and applies rtl direction', () => {
    renderProbe();
    fireEvent.click(screen.getByText('ar'));
    expect(screen.getByTestId('lang')).toHaveTextContent('ar');
    expect(screen.getByTestId('save')).toHaveTextContent('حفظ');
    expect(document.documentElement.dir).toBe('rtl');
    fireEvent.click(screen.getByText('zh'));
    expect(screen.getByTestId('save')).toHaveTextContent('保存');
    expect(document.documentElement.dir).toBe('ltr');
    fireEvent.click(screen.getByText('af'));
    expect(screen.getByTestId('save')).toHaveTextContent('Stoor');
  });

  it('restores a saved language on mount', () => {
    localStorage.setItem('swiss-manager.lang', 'de');
    renderProbe();
    expect(screen.getByTestId('lang')).toHaveTextContent('de');
  });

  it('ignores invalid stored languages', () => {
    localStorage.setItem('swiss-manager.lang', 'xx');
    renderProbe();
    expect(screen.getByTestId('lang')).toHaveTextContent('en');
  });
});
