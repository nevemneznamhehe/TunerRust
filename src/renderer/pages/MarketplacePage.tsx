import React, { useEffect, useMemo, useState } from 'react';
import { AlertCircle, Check, Download, Package, Palette, Puzzle } from 'lucide-react';
import { invokeBackend } from '../lib/desktopBridge';
import { applyInstalledExtensions, InstalledAddons } from '../lib/extensionRuntime';
import { useUIStore } from '../store';

type MarketplaceItem = {
  id: string;
  name: string;
  kind: 'theme' | 'extension';
  description: string;
  author: string;
  themeMode?: 'dark' | 'light' | 'amoled';
  seedColor?: string;
};

type Filter = 'all' | 'theme' | 'extension';

const EMPTY_ADDONS: InstalledAddons = { themes: [], extensions: [] };

export default function MarketplacePage() {
  const [items, setItems] = useState<MarketplaceItem[]>([]);
  const [installed, setInstalled] = useState<InstalledAddons>(EMPTY_ADDONS);
  const [filter, setFilter] = useState<Filter>('all');
  const [error, setError] = useState<string | null>(null);
  const [busyPackage, setBusyPackage] = useState<string | null>(null);
  const { theme, seedColor, setTheme, setSeedColor } = useUIStore();

  useEffect(() => {
    let active = true;
    Promise.all([
      invokeBackend<MarketplaceItem[]>('marketplace:getCatalog'),
      invokeBackend<InstalledAddons>('marketplace:getInstalled'),
    ])
      .then(([catalog, addons]) => {
        if (!active) return;
        setItems(catalog);
        setInstalled(addons);
        applyInstalledExtensions(addons.extensions);
      })
      .catch((cause: unknown) => {
        if (active) setError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => {
      active = false;
    };
  }, []);

  const visibleItems = useMemo(
    () => items.filter((item) => filter === 'all' || item.kind === filter),
    [filter, items]
  );

  async function toggleExtension(item: MarketplaceItem) {
    setBusyPackage(item.id);
    setError(null);
    try {
      const installing = !installed.extensions.includes(item.id);
      const next = await invokeBackend<InstalledAddons>(
        installing ? 'marketplace:install' : 'marketplace:uninstall',
        item.id,
        item.kind
      );
      setInstalled(next);
      applyInstalledExtensions(next.extensions);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusyPackage(null);
    }
  }

  async function applyTheme(item: MarketplaceItem) {
    if (!item.themeMode || !item.seedColor) return;
    setBusyPackage(item.id);
    setError(null);
    try {
      let next = installed;
      if (!installed.themes.includes(item.id)) {
        next = await invokeBackend<InstalledAddons>('marketplace:install', item.id, item.kind);
        setInstalled(next);
      }
      setTheme(item.themeMode);
      setSeedColor(item.seedColor);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusyPackage(null);
    }
  }

  return (
    <div className="p-6 md:p-8 max-w-5xl mx-auto space-y-6">
      <header className="space-y-2">
        <div className="flex items-center gap-3">
          <div className="w-11 h-11 rounded-2xl bg-primary/15 text-primary flex items-center justify-center">
            <Package size={22} />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-on-surface">TuneRust Marketplace</h1>
            <p className="text-sm text-on-surface-variant">
              Themes and safe, TuneRust-native interface extensions.
            </p>
          </div>
        </div>
        <p className="text-xs text-on-surface-variant bg-surface-container rounded-xl p-3">
          Spicetify extensions target Spotify’s interface and cannot run here directly. Marketplace
          packages use TuneRust’s own supported API; this initial catalog is built in and does not
          execute third-party code.
        </p>
      </header>

      {error && (
        <div className="flex items-start gap-2 rounded-xl border border-error/30 bg-error/10 p-3 text-sm text-error">
          <AlertCircle size={16} className="mt-0.5 shrink-0" />
          <span>{error}</span>
        </div>
      )}

      <div className="flex gap-2" role="group" aria-label="Filter marketplace items">
        {(['all', 'theme', 'extension'] as const).map((value) => (
          <button
            key={value}
            onClick={() => setFilter(value)}
            className={`rounded-full px-4 py-2 text-xs font-semibold capitalize transition-colors ${
              filter === value
                ? 'bg-primary text-on-primary'
                : 'bg-surface-container-high text-on-surface-variant hover:bg-surface-container-highest'
            }`}
          >
            {value === 'all' ? 'All' : `${value}s`}
          </button>
        ))}
      </div>

      <section className="grid gap-4 sm:grid-cols-2">
        {visibleItems.map((item) => {
          const isTheme = item.kind === 'theme';
          const isInstalled = (isTheme ? installed.themes : installed.extensions).includes(item.id);
          const isApplied = isTheme && theme === item.themeMode && seedColor === item.seedColor;
          return (
            <article
              key={item.id}
              className="rounded-2xl border border-outline-variant/30 bg-surface-container p-5 space-y-4"
            >
              <div className="flex items-start justify-between gap-3">
                <div className="flex items-center gap-3">
                  <div
                    className="w-10 h-10 rounded-xl flex items-center justify-center bg-surface-container-high text-primary"
                    style={isTheme && item.seedColor ? { color: item.seedColor } : undefined}
                  >
                    {isTheme ? <Palette size={20} /> : <Puzzle size={20} />}
                  </div>
                  <div>
                    <h2 className="font-semibold text-on-surface">{item.name}</h2>
                    <p className="text-xs text-on-surface-variant">by {item.author}</p>
                  </div>
                </div>
                {isTheme && item.seedColor && (
                  <span
                    className="w-5 h-5 rounded-full border border-outline-variant"
                    style={{ backgroundColor: item.seedColor }}
                    aria-label={`${item.name} accent`}
                  />
                )}
              </div>
              <p className="text-sm text-on-surface-variant min-h-10">{item.description}</p>
              {isTheme ? (
                <button
                  onClick={() => void applyTheme(item)}
                  disabled={busyPackage === item.id || isApplied}
                  className="w-full rounded-xl bg-primary px-4 py-2.5 text-xs font-semibold text-on-primary disabled:opacity-60"
                >
                  {isApplied ? <><Check size={14} className="inline mr-1" />Applied</> : 'Install & Apply'}
                </button>
              ) : (
                <button
                  onClick={() => void toggleExtension(item)}
                  disabled={busyPackage === item.id}
                  className={`w-full rounded-xl px-4 py-2.5 text-xs font-semibold transition-colors ${
                    isInstalled
                      ? 'bg-surface-container-high text-on-surface hover:bg-error/15 hover:text-error'
                      : 'bg-primary text-on-primary'
                  } disabled:opacity-60`}
                >
                  {isInstalled ? 'Uninstall' : <><Download size={14} className="inline mr-1" />Install</>}
                </button>
              )}
            </article>
          );
        })}
      </section>
    </div>
  );
}
