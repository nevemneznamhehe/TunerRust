import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import { openUrl } from '@tauri-apps/plugin-opener';
import { open } from '@tauri-apps/plugin-dialog';

type JsonRecord = Record<string, unknown>;

export const invokeBackend = <T>(channel: string, ...args: unknown[]) =>
  invoke<T>('backend_invoke', { channel, args });

const call = invokeBackend;

function subscribe<T>(eventName: string, callback: (event: T) => void) {
  let disposed = false;
  let unlisten: UnlistenFn | undefined;
  void listen<T>(eventName, (event) => callback(event.payload))
    .then((stopListening) => {
      if (disposed) stopListening();
      else unlisten = stopListening;
    })
    .catch((error: unknown) => console.error(`Could not subscribe to ${eventName}:`, error));
  return () => {
    disposed = true;
    unlisten?.();
  };
}

const desktopApi = {
  minimize: () => call<void>('window:minimize'),
  maximize: () => call<void>('window:maximize'),
  close: () => call<void>('window:close'),
  player: {
    play: (url: string, meta: JsonRecord) => call('player:play', url, meta),
    pause: () => call<void>('player:pause'),
    resume: () => call<void>('player:resume'),
    stop: () => call<void>('player:stop'),
    seek: (seconds: number) => call<void>('player:seek', seconds),
    setVolume: (volume: number) => call<void>('player:setVolume', volume),
    setSpeed: (speed: number) => call('player:setSpeed', speed),
    setNormalization: (enabled: boolean) => call('player:setNormalization', enabled),
    setEqualizer: (gains: number[]) => call('player:setEqualizer', gains),
    downloadTrack: (track: JsonRecord) => call('player:downloadTrack', track),
    getStatus: () => call('player:getStatus'),
    onProgress: (callback: (info: JsonRecord) => void) => subscribe('player:progress', callback),
    onEnded: (callback: () => void) => subscribe('player:ended', callback),
  },
  ytmusic: {
    search: (query: string) => call('ytmusic:search', query),
    searchCollections: (query: string, kind: string) =>
      call('ytmusic:searchCollections', query, kind),
    getStreamUrl: (videoId: string) => call('ytmusic:getStreamUrl', videoId),
    getHome: () => call('ytmusic:getHome'),
    getHomeFeed: (moodParams = '', forceRefresh = false) =>
      call('ytmusic:getHomeFeed', moodParams, forceRefresh),
    getCategory: (category: string, forceRefresh = false) =>
      call('ytmusic:getCategory', category, forceRefresh),
    getArtist: (artistId: string) => call('ytmusic:getArtist', artistId),
    getAlbum: (albumId: string) => call('ytmusic:getAlbum', albumId),
    getPlaylist: (playlistId: string) => call('ytmusic:getPlaylist', playlistId),
    getSuggested: (videoId: string) => call('ytmusic:getSuggested', videoId),
    getAccountStatus: () => call('ytmusic:getAccountStatus'),
    login: () => call('ytmusic:login'),
    logout: () => call('ytmusic:logout'),
  },
  spotify: {
    getStatus: () =>
      call<{ connected: boolean; configured: boolean; user?: JsonRecord }>('spotify:getStatus'),
    login: () => call<{ ok: boolean; user?: JsonRecord }>('spotify:login'),
    connectManual: (spDc: string) =>
      call<{ ok: boolean; user?: JsonRecord }>('spotify:connectManual', spDc),
    disconnect: () => call<{ ok: boolean }>('spotify:disconnect'),
    getLikedSongs: (limit?: number, offset?: number) =>
      call('spotify:getLikedSongs', limit, offset),
    getPlaylists: (limit?: number) => call('spotify:getPlaylists', limit),
    getPlaylistTracks: (playlistId: string) => call('spotify:getPlaylistTracks', playlistId),
    resolveTrack: (track: JsonRecord) => call('spotify:resolveTrack', track),
  },
  library: {
    scan: (directory: string) => call('library:scan', directory),
    addDirectory: async () => {
      const path = await open({ directory: true, multiple: false });
      return path?.toString() ?? null;
    },
    addFiles: async () => {
      const paths = await open({
        multiple: true,
        filters: [{ name: 'Audio files', extensions: ['mp3', 'flac', 'wav', 'ogg', 'm4a', 'aac', 'opus'] }],
      });
      return Array.isArray(paths) ? paths.map((path) => path.toString()) : null;
    },
    getMetadata: (filePath: string) => call('library:getMetadata', filePath),
  },
  lyrics: {
    get: (title: string, artist: string, duration: number, videoId?: string) =>
      call('lyrics:get', title, artist, duration, videoId),
  },
  scrobble: {
    getStatus: () =>
      call<{ ok: boolean; configured: boolean; connected: boolean; username?: string }>(
        'scrobble:getStatus',
      ),
    login: (username: string, password: string) =>
      call<{ ok: boolean; connected: boolean; username: string }>(
        'scrobble:login',
        username,
        password,
      ),
    logout: () => call<{ ok: boolean; connected: boolean }>('scrobble:logout'),
    configureListenBrainz: (token: string) => call('scrobble:configureListenBrainz', token),
    updateNowPlaying: (track: JsonRecord) => call<{ ok: boolean }>('scrobble:nowPlaying', track),
    scrobble: (track: JsonRecord) => call<{ ok: boolean }>('scrobble:scrobble', track),
  },
  sponsorblock: {
    getSegments: (videoId: string) => call('sponsorblock:getSegments', videoId),
  },
  discord: {
    getStatus: () => call<{ configured: boolean }>('discord:getStatus'),
    setActivity: (track: JsonRecord | null) => call('discord:setActivity', track),
  },
  storage: {
    getState: () => call('storage:getState'),
    toggleFavorite: (track: JsonRecord) => call('storage:toggleFavorite', track),
    createPlaylist: (name: string) => call('storage:createPlaylist', name),
    deletePlaylist: (playlistId: string) => call('storage:deletePlaylist', playlistId),
    addTrackToPlaylist: (playlistId: string, track: JsonRecord) =>
      call('storage:addTrackToPlaylist', playlistId, track),
    removeTrackFromPlaylist: (playlistId: string, trackId: string) =>
      call('storage:removeTrackFromPlaylist', playlistId, trackId),
    recordPlay: (track: JsonRecord) => call('storage:recordPlay', track),
    recordListeningTime: (eventId: string, seconds: number) =>
      call('storage:recordListeningTime', eventId, seconds),
    savePreferences: (partial: JsonRecord) => call('storage:savePreferences', partial),
    saveDirectories: (directories: string[]) => call('storage:saveDirectories', directories),
    exportM3U: (playlistId: string) => call('storage:exportM3U', playlistId),
    importM3U: () => call('storage:importM3U'),
    exportBackup: () => call('storage:exportBackup'),
    importBackup: () => call('storage:importBackup'),
  },
  stats: {
    getRecap: (startMs: number, endMs: number) =>
      call('stats:getRecap', startMs, endMs),
  },
  ai: {
    getConfig: () => call('ai:getConfig'),
    configure: (input: JsonRecord) => call('ai:configure', input),
    translateLyrics: (lines: string[], targetLanguage?: string) =>
      call('ai:translateLyrics', lines, targetLanguage),
  },
  together: {
    startHost: (port?: number) => call('together:startHost', port),
    stopHost: () => call('together:stopHost'),
    broadcast: (state: JsonRecord) => call('together:broadcast', state),
    getHostStatus: () => call('together:getHostStatus'),
  },
  podcasts: {
    search: (query: string) => call('podcasts:search', query),
    getFeed: (feedUrl: string) => call('podcasts:getFeed', feedUrl),
    listSubscriptions: () => call('podcasts:listSubscriptions'),
    subscribe: (show: JsonRecord) => call('podcasts:subscribe', show),
    unsubscribe: (feedUrl: string) => call('podcasts:unsubscribe', feedUrl),
  },
  checkUpdates: () => call('app:checkUpdates'),
  openExternal: (url: string) => openUrl(url),
  onTrayAction: (callback: (action: 'toggle' | 'prev' | 'next') => void) =>
    subscribe('tray:action', callback),
};

export function installDesktopBridge() {
  Object.defineProperty(window, 'electronAPI', {
    configurable: false,
    enumerable: false,
    value: desktopApi,
  });
}
