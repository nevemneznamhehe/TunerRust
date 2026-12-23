import { create } from 'zustand';

export const EQ_BAND_LABELS = ['60Hz', '230Hz', '910Hz', '3.6kHz', '14kHz'] as const;

export const EQ_PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0],
  'Bass Boost': [6, 4, 0, -1, 0],
  Vocal: [-2, -1, 4, 4, 1],
  Treble: [-1, 0, 1, 4, 6],
  Rock: [5, 2, -1, 3, 5],
  Electronic: [5, 3, 0, 2, 5],
};

export interface Track {
  id: string;
  title: string;
  artist: string;
  album?: string;
  thumbnail?: string;
  duration: number;
  source: 'youtube' | 'local' | 'spotify' | 'podcast';
  path?: string; // for local files
}

interface PlayerState {
  currentTrack: Track | null;
  queue: Track[];
  originalQueue: Track[]; // for shuffle undo (fixes #1317)
  queueIndex: number;
  isPlaying: boolean;
  position: number;
  duration: number;
  volume: number;
  repeat: 'none' | 'one' | 'all';
  shuffle: boolean;
  loading: boolean;
  playbackError: string | null;
  speed: number;
  normalization: boolean;
  crossfade: number; // 0 to 20 seconds (fixes #504)
  sleepTimer: number | 'track' | null; // minutes remaining, 'track' for end-of-song, or null if off
  history: Track[]; // recently played
  lyricsOffset: number; // in milliseconds (-5000 to +5000, fixes #987)
  lyricsFontSize: 'small' | 'medium' | 'large';
  lyricsControlsMode: 'hide' | 'auto' | 'show';
  sponsorBlockEnabled: boolean;
  discordRpcEnabled: boolean;
  eqPreset: string;
  eqBands: number[];

  // Actions
  setCurrentTrack: (track: Track) => void;
  setQueue: (tracks: Track[], startIndex?: number) => void;
  addToQueue: (track: Track) => void;
  addMultipleToQueue: (tracks: Track[]) => void;
  removeFromQueue: (index: number) => void;
  reorderQueue: (fromIndex: number, toIndex: number) => void;
  clearQueue: () => void;
  setIsPlaying: (playing: boolean) => void;
  setPosition: (pos: number) => void;
  setDuration: (dur: number) => void;
  setVolume: (vol: number) => void;
  setRepeat: (mode: 'none' | 'one' | 'all') => void;
  toggleShuffle: () => void;
  setLoading: (loading: boolean) => void;
  setPlaybackError: (error: string | null) => void;
  setSpeed: (speed: number) => void;
  setNormalization: (norm: boolean) => void;
  setCrossfade: (seconds: number) => void;
  setSleepTimer: (minutes: number | 'track' | null) => void;
  setLyricsOffset: (offset: number) => void;
  setLyricsFontSize: (size: 'small' | 'medium' | 'large') => void;
  setLyricsControlsMode: (mode: 'hide' | 'auto' | 'show') => void;
  setSponsorBlockEnabled: (enabled: boolean) => void;
  setDiscordRpcEnabled: (enabled: boolean) => void;
  setEqualizer: (bands: number[], preset?: string) => void;
  setHistory: (tracks: Track[]) => void;
  addToHistory: (track: Track) => void;
  nextTrack: () => Track | null;
  prevTrack: () => Track | null;
}

let prefsHydrated = false;
export function markPreferencesHydrated() {
  prefsHydrated = true;
}

function savePrefs(partial: Record<string, unknown>) {
  if (!prefsHydrated) return;
  try {
    (window as any)?.electronAPI?.storage?.savePreferences?.(partial)?.catch?.(() => {});
  } catch {
    // ignore outside Electron
  }
}

export const usePlayerStore = create<PlayerState>((set, get) => ({
  currentTrack: null,
  queue: [],
  originalQueue: [],
  queueIndex: 0,
  isPlaying: false,
  position: 0,
  duration: 0,
  volume: 0.8,
  repeat: 'none',
  shuffle: false,
  loading: false,
  playbackError: null,
  speed: 1.0,
  normalization: false,
  crossfade: 0,
  sleepTimer: null,
  history: [],
  lyricsOffset: 0,
  lyricsFontSize: 'medium',
  lyricsControlsMode: 'show',
  sponsorBlockEnabled: true,
  discordRpcEnabled: true,
  eqPreset: 'Flat',
  eqBands: [0, 0, 0, 0, 0],

  setCurrentTrack: (track) => {
    set({ currentTrack: track });
    get().addToHistory(track);
  },
  setQueue: (tracks, startIndex = 0) =>
    set({ queue: [...tracks], originalQueue: [...tracks], queueIndex: startIndex }),
  addToQueue: (track) =>
    set((s) => ({ queue: [...s.queue, track], originalQueue: [...s.originalQueue, track] })),
  addMultipleToQueue: (tracks) =>
    set((s) => {
      const existing = new Set(s.queue.map((t) => t.id));
      const unique = tracks.filter((t) => !existing.has(t.id));
      return {
        queue: [...s.queue, ...unique],
        originalQueue: [...s.originalQueue, ...unique],
      };
    }),
  removeFromQueue: (index) =>
    set((s) => {
      const newQueue = s.queue.filter((_, i) => i !== index);
      const newIndex = index < s.queueIndex ? s.queueIndex - 1 : s.queueIndex;
      return { queue: newQueue, queueIndex: Math.max(0, newIndex) };
    }),
  reorderQueue: (fromIndex, toIndex) =>
    set((s) => {
      const newQueue = [...s.queue];
      const [moved] = newQueue.splice(fromIndex, 1);
      newQueue.splice(toIndex, 0, moved);
      return { queue: newQueue };
    }),
  clearQueue: () => set({ queue: [], originalQueue: [], queueIndex: 0 }),
  setIsPlaying: (isPlaying) => set({ isPlaying }),
  setPosition: (position) => set({ position }),
  setDuration: (duration) => set({ duration }),
  setVolume: (volume) => {
    set({ volume });
    savePrefs({ volume });
  },
  setRepeat: (repeat) => set({ repeat }),
  toggleShuffle: () =>
    set((s) => {
      if (!s.shuffle) {
        // Turning shuffle ON: keep current track at index 0, shuffle the rest
        const current = s.queue[s.queueIndex];
        const others = s.queue.filter((_, i) => i !== s.queueIndex);
        for (let i = others.length - 1; i > 0; i--) {
          const j = Math.floor(Math.random() * (i + 1));
          [others[i], others[j]] = [others[j], others[i]];
        }
        return {
          shuffle: true,
          queue: current ? [current, ...others] : others,
          queueIndex: 0,
        };
      } else {
        // Turning shuffle OFF (Shuffle Undo): restore original order!
        const current = s.queue[s.queueIndex];
        const originalIdx = current ? s.originalQueue.findIndex((t) => t.id === current.id) : 0;
        return {
          shuffle: false,
          queue: [...s.originalQueue],
          queueIndex: Math.max(0, originalIdx),
        };
      }
    }),
  setLoading: (loading) => set({ loading }),
  setPlaybackError: (playbackError) => set({ playbackError }),
  setSpeed: (speed) => set({ speed }),
  setNormalization: (normalization) => {
    set({ normalization });
    savePrefs({ normalization });
  },
  setCrossfade: (crossfade) => {
    set({ crossfade });
    savePrefs({ crossfade });
  },
  setSleepTimer: (sleepTimer) => set({ sleepTimer }),
  setLyricsOffset: (lyricsOffset) => {
    const clamped = Math.max(-5000, Math.min(5000, lyricsOffset));
    set({ lyricsOffset: clamped });
    savePrefs({ lyricsOffset: clamped });
  },
  setLyricsFontSize: (lyricsFontSize) => {
    set({ lyricsFontSize });
    savePrefs({ lyricsFontSize });
  },
  setLyricsControlsMode: (lyricsControlsMode) => {
    set({ lyricsControlsMode });
    savePrefs({ lyricsControlsMode });
  },
  setSponsorBlockEnabled: (sponsorBlockEnabled) => {
    set({ sponsorBlockEnabled });
    savePrefs({ sponsorBlockEnabled });
  },
  setDiscordRpcEnabled: (discordRpcEnabled) => {
    set({ discordRpcEnabled });
    savePrefs({ discordRpcEnabled });
  },
  setEqualizer: (eqBands, preset) => {
    const sliced = eqBands.slice(0, 5);
    const nextPreset = preset || 'Custom';
    set({ eqBands: sliced, eqPreset: nextPreset });
    savePrefs({ eqBands: sliced, eqPreset: nextPreset });
  },
  setHistory: (history) => set({ history: history.slice(0, 30) }),
  addToHistory: (track) =>
    set((s) => {
      const filtered = s.history.filter((t) => t.id !== track.id);
      return { history: [track, ...filtered].slice(0, 30) };
    }),

  nextTrack: () => {
    const { queue, queueIndex, repeat, shuffle } = get();
    if (queue.length === 0) return null;
    if (repeat === 'one') return queue[queueIndex];
    let next: number;
    if (shuffle) {
      next = Math.floor(Math.random() * queue.length);
    } else {
      next = queueIndex + 1;
    }
    if (next >= queue.length) {
      if (repeat === 'all') next = 0;
      else return null;
    }
    set({ queueIndex: next });
    return queue[next];
  },

  prevTrack: () => {
    const { queue, queueIndex, position } = get();
    if (queue.length === 0) return null;
    // If more than 3s in, restart current track
    if (position > 3) return queue[queueIndex];
    const prev = Math.max(0, queueIndex - 1);
    set({ queueIndex: prev });
    return queue[prev];
  },
}));

interface UIState {
  page: string;
  showNowPlaying: boolean;
  showLyrics: boolean;
  theme: 'dark' | 'light' | 'amoled';
  seedColor: string;
  canvasEnabled: boolean;

  setPage: (page: string) => void;
  setShowNowPlaying: (show: boolean) => void;
  setShowLyrics: (show: boolean) => void;
  setTheme: (theme: 'dark' | 'light' | 'amoled') => void;
  setSeedColor: (color: string) => void;
  setCanvasEnabled: (enabled: boolean) => void;
}

function setColorToken(token: string, color: string) {
  document.documentElement.style.setProperty(`--md-${token}`, color);
  const hex = color.match(/^#([a-f\d]{6})$/i)?.[1];
  if (hex) {
    const rgb = [0, 2, 4].map((offset) => parseInt(hex.slice(offset, offset + 2), 16));
    document.documentElement.style.setProperty(`--md-${token}-rgb`, rgb.join(', '));
  }
}

export const useUIStore = create<UIState>((set) => ({
  page: 'home',
  showNowPlaying: false,
  showLyrics: false,
  theme: 'dark',
  seedColor: '#cbb9f5',
  canvasEnabled: true,

  setPage: (page) => set({ page }),
  setShowNowPlaying: (showNowPlaying) => set({ showNowPlaying }),
  setShowLyrics: (showLyrics) => set({ showLyrics }),
  setCanvasEnabled: (canvasEnabled) => {
    set({ canvasEnabled });
    savePrefs({ canvasEnabled });
  },
  setTheme: (theme) => {
    set({ theme });
    savePrefs({ theme });
    if (theme === 'amoled') {
      setColorToken('surface', '#000000');
      setColorToken('surface-container', '#0a0a0c');
      setColorToken('surface-container-high', '#141418');
      setColorToken('surface-container-highest', '#1e1e24');
    } else if (theme === 'light') {
      setColorToken('surface', '#fdf7ff');
      setColorToken('surface-container', '#f3ecf6');
      setColorToken('surface-container-high', '#eee6f0');
      setColorToken('surface-container-highest', '#e8e0ea');
      setColorToken('on-surface', '#1d1a20');
      setColorToken('on-surface-variant', '#49454e');
    } else {
      setColorToken('surface', '#080c12');
      setColorToken('surface-container', '#0c121b');
      setColorToken('surface-container-high', '#121b27');
      setColorToken('surface-container-highest', '#1a2734');
      setColorToken('on-surface', '#e6f0f2');
      setColorToken('on-surface-variant', '#9aadb6');
    }
  },
  setSeedColor: (seedColor) => {
    set({ seedColor });
    setColorToken('primary', seedColor);
    savePrefs({ seedColor });
  },
}));

export interface CustomPlaylist {
  id: string;
  name: string;
  tracks: Track[];
  createdAt: number;
}

export interface TrackPlayStat {
  track: Track;
  playCount: number;
  lastPlayedAt: number;
}

interface LibraryState {
  tracks: Track[];
  directories: string[];
  isScanning: boolean;
  favorites: Track[];
  customPlaylists: CustomPlaylist[];
  playStats: Record<string, TrackPlayStat>;
  totalListeningSeconds: number;

  setTracks: (tracks: Track[]) => void;
  addDirectory: (dir: string) => void;
  setDirectories: (dirs: string[]) => void;
  setIsScanning: (scanning: boolean) => void;
  setFavorites: (favorites: Track[]) => void;
  setCustomPlaylists: (playlists: CustomPlaylist[]) => void;
  setStats: (playStats: Record<string, TrackPlayStat>, totalListeningSeconds: number) => void;
}

export const useLibraryStore = create<LibraryState>((set) => ({
  tracks: [],
  directories: [],
  isScanning: false,
  favorites: [],
  customPlaylists: [],
  playStats: {},
  totalListeningSeconds: 0,

  setTracks: (tracks) => set({ tracks }),
  addDirectory: (dir) =>
    set((s) => {
      const next = [...new Set([...s.directories, dir])];
      try {
        (window as any)?.electronAPI?.storage?.saveDirectories?.(next)?.catch?.(() => {});
      } catch {
        // ignore outside Electron
      }
      return { directories: next };
    }),
  setDirectories: (directories) => set({ directories }),
  setIsScanning: (isScanning) => set({ isScanning }),
  setFavorites: (favorites) => set({ favorites }),
  setCustomPlaylists: (customPlaylists) => set({ customPlaylists }),
  setStats: (playStats, totalListeningSeconds) => set({ playStats, totalListeningSeconds }),
}));

interface TogetherState {
  hostingUrl: string | null;
  hostingClients: number;
  connectedUrl: string | null;
  togetherStatus: string | null;
  setHosting: (hostingUrl: string | null, hostingClients?: number) => void;
  setConnected: (connectedUrl: string | null) => void;
  setTogetherStatus: (togetherStatus: string | null) => void;
}

export const useTogetherStore = create<TogetherState>((set) => ({
  hostingUrl: null,
  hostingClients: 0,
  connectedUrl: null,
  togetherStatus: null,
  setHosting: (hostingUrl, hostingClients = 0) => set({ hostingUrl, hostingClients }),
  setConnected: (connectedUrl) => set({ connectedUrl }),
  setTogetherStatus: (togetherStatus) => set({ togetherStatus }),
}));
