import React, { useEffect } from 'react';
import { HashRouter, Routes, Route, Navigate, useLocation } from 'react-router-dom';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { AlertCircle, X } from 'lucide-react';
import Sidebar from './components/Sidebar';
import TitleBar from './components/TitleBar';
import MiniPlayer from './components/MiniPlayer';
import NowPlayingOverlay from './components/NowPlayingOverlay';
import HomePage from './pages/HomePage';
import SearchPage from './pages/SearchPage';
import SpotifyPage from './pages/SpotifyPage';
import LibraryPage from './pages/LibraryPage';
import PodcastsPage from './pages/PodcastsPage';
import SettingsPage from './pages/SettingsPage';
import RecapPage from './pages/RecapPage';
import { useUIStore, usePlayerStore } from './store';
import { usePlayer, usePlayerEvents } from './lib/usePlayer';
import MarketplacePage from './pages/MarketplacePage';
import { invokeBackend } from './lib/desktopBridge';
import { applyInstalledExtensions, InstalledAddons } from './lib/extensionRuntime';

const queryClient = new QueryClient({
  defaultOptions: {
    queries: { staleTime: 5 * 60 * 1000, gcTime: 5 * 60 * 1000, retry: 1 },
  },
});

function AppContent() {
  usePlayerEvents();
  const location = useLocation();
  const reduceMotion = useReducedMotion();
  const { showNowPlaying } = useUIStore();
  const { currentTrack } = usePlayer();
  const playbackError = usePlayerStore((s) => s.playbackError);
  const setPlaybackError = usePlayerStore((s) => s.setPlaybackError);
  const [updateNotice, setUpdateNotice] = React.useState<{ version: string; url: string } | null>(null);

  useEffect(() => {
    let active = true;
    invokeBackend<InstalledAddons>('marketplace:getInstalled')
      .then((addons) => {
        if (active) applyInstalledExtensions(addons.extensions);
      })
      .catch((error: unknown) => console.error('Could not load installed extensions:', error));
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let active = true;
    window.electronAPI?.checkUpdates()
      .then((result) => {
        if (active && result?.ok && result.hasUpdate && result.latestVersion && result.url) {
          setUpdateNotice({ version: result.latestVersion, url: result.url });
        }
      })
      .catch((error: unknown) => console.error('Could not check TuneRust releases:', error));
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!playbackError) return;
    const timer = setTimeout(() => setPlaybackError(null), 6000);
    return () => clearTimeout(timer);
  }, [playbackError, setPlaybackError]);

  return (
    <div className="tunerust-shell relative flex flex-col h-full bg-surface text-on-surface overflow-hidden select-none">
      {/* Custom Titlebar */}
      <TitleBar />

      <div className="flex flex-1 overflow-hidden">
        {/* Left Sidebar */}
        <Sidebar />

        {/* Main Content Area */}
        <main className="flex-1 overflow-y-auto overflow-x-hidden relative">
          <AnimatePresence mode="wait" initial={false}>
            <motion.div
              key={location.pathname}
              initial={reduceMotion ? false : { opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={reduceMotion ? undefined : { opacity: 0, y: -4 }}
              transition={{ duration: reduceMotion ? 0 : 0.18, ease: 'easeOut' }}
            >
              <Routes location={location}>
                <Route path="/" element={<HomePage />} />
                <Route path="/home" element={<HomePage />} />
                <Route path="/search" element={<SearchPage />} />
                <Route path="/spotify" element={<SpotifyPage />} />
                <Route path="/recap" element={<RecapPage />} />
                <Route path="/library" element={<LibraryPage />} />
                <Route path="/podcasts" element={<PodcastsPage />} />
                <Route path="/marketplace" element={<MarketplacePage />} />
                <Route path="/settings" element={<SettingsPage />} />
                <Route path="*" element={<Navigate to="/" replace />} />
              </Routes>
            </motion.div>
          </AnimatePresence>
        </main>
      </div>

      {/* Mini Player (bottom bar) */}
      {currentTrack && <MiniPlayer />}

      {/* Playback Error Toast */}
      {playbackError && (
        <div className="fixed bottom-24 right-5 z-50 max-w-sm flex items-start gap-2.5 px-4 py-3 rounded-xl bg-error-container text-on-error-container shadow-xl border border-error/20 text-xs">
          <AlertCircle size={16} className="shrink-0 mt-0.5 text-error" />
          <span className="flex-1 leading-relaxed break-words">{playbackError}</span>
          <button
            onClick={() => setPlaybackError(null)}
            className="shrink-0 opacity-70 hover:opacity-100"
            aria-label="Dismiss error"
          >
            <X size={14} />
          </button>
        </div>
      )}

      {updateNotice && (
        <div className="fixed bottom-24 left-5 z-50 max-w-sm flex items-center gap-3 px-4 py-3 rounded-xl bg-primary-container text-on-primary-container shadow-xl border border-primary/20 text-xs">
          <span className="flex-1">TuneRust v{updateNotice.version} is available.</span>
          <button
            onClick={() => window.electronAPI?.openExternal(updateNotice.url)}
            className="font-semibold underline"
          >
            View release
          </button>
          <button
            onClick={() => setUpdateNotice(null)}
            className="opacity-70 hover:opacity-100"
            aria-label="Dismiss update notice"
          >
            <X size={14} />
          </button>
        </div>
      )}

      {/* Full Now Playing Overlay */}
      {showNowPlaying && <NowPlayingOverlay />}
    </div>
  );
}

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <HashRouter>
        <AppContent />
      </HashRouter>
    </QueryClientProvider>
  );
}
