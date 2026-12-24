import React, { useEffect, useState } from 'react';
import {
  Palette,
  Radio,
  Info,
  ExternalLink,
  ListMusic,
  Sliders,
  FolderDown,
  Languages,
  Users,
} from 'lucide-react';
import { useNavigate } from 'react-router-dom';
import { useUIStore, usePlayerStore, useTogetherStore, useLibraryStore, EQ_BAND_LABELS, EQ_PRESETS } from '../store';
import { APP_VERSION } from '../lib/appVersion';
import { usePlayer } from '../lib/usePlayer';

type SettingsTab = 'general' | 'playback' | 'accounts' | 'data';

const SEED_COLORS = [
  { name: 'Lavender', hex: '#cbb9f5' },
  { name: 'Sakura Pink', hex: '#f0b8c6' },
  { name: 'Ocean Cyan', hex: '#a6e3e9' },
  { name: 'Mint Green', hex: '#a8e6cf' },
  { name: 'Amber Gold', hex: '#ffd3b6' },
  { name: 'Ruby Red', hex: '#ffaaa5' },
  { name: 'Violet Dark', hex: '#a29bfe' },
  { name: 'Sky Blue', hex: '#74b9ff' },
];

function SettingToggle({
  label,
  description,
  checked,
  onToggle,
  disabled = false,
}: {
  label: string;
  description: string;
  checked: boolean;
  onToggle: () => void;
  disabled?: boolean;
}) {
  return (
    <div className="flex items-center justify-between gap-4 p-3 rounded-xl bg-surface-container-high">
      <div className="min-w-0">
        <p className="text-sm font-medium text-on-surface">{label}</p>
        <p className="text-xs text-on-surface-variant">{description}</p>
      </div>
      <button
        type="button"
        onClick={onToggle}
        disabled={disabled}
        className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${
          checked ? 'bg-primary' : 'bg-surface-container-highest'
        }`}
        aria-label={label}
      >
        <span
          className={`inline-block h-4 w-4 transform rounded-full bg-white transition-transform ${
            checked ? 'translate-x-6' : 'translate-x-1'
          }`}
        />
      </button>
    </div>
  );
}

export default function SettingsPage() {
  const navigate = useNavigate();
  const [activeTab, setActiveTab] = useState<SettingsTab>('general');
  const { theme, setTheme, seedColor, setSeedColor, canvasEnabled, setCanvasEnabled } = useUIStore();
  const {
    normalization,
    crossfade,
    setCrossfade,
    lyricsOffset,
    setLyricsOffset,
    sponsorBlockEnabled,
    setSponsorBlockEnabled,
    discordRpcEnabled,
    setDiscordRpcEnabled,
    eqPreset,
    eqBands,
  } = usePlayerStore();
  const { hostingUrl, hostingClients, connectedUrl, togetherStatus } = useTogetherStore();
  const {
    toggleNormalization,
    changeEq,
    startTogetherHost,
    stopTogetherHost,
    joinTogetherRoom,
    leaveTogetherRoom,
  } = usePlayer();

  const [togetherJoinInput, setTogetherJoinInput] = useState('');
  const [backupStatus, setBackupStatus] = useState<string | null>(null);
  const [lastFmUsername, setLastFmUsername] = useState('');
  const [lastFmPassword, setLastFmPassword] = useState('');
  const [lastFmConfigured, setLastFmConfigured] = useState(false);
  const [lastFmConnected, setLastFmConnected] = useState(false);
  const [scrobbleStatus, setScrobbleStatus] = useState<string | null>(null);
  const [lbToken, setLbToken] = useState('');
  const [lbStatus, setLbStatus] = useState<string | null>(null);
  const [aiProvider, setAiProvider] = useState<'openai' | 'openrouter' | 'gemini'>('openai');
  const [aiModel, setAiModel] = useState('gpt-4o-mini');
  const [aiLanguage, setAiLanguage] = useState('English');
  const [aiApiKey, setAiApiKey] = useState('');
  const [aiStatus, setAiStatus] = useState<string | null>(null);
  const [ytConnected, setYtConnected] = useState(false);
  const [ytStatusMsg, setYtStatusMsg] = useState<string | null>(null);
  const [discordConfigured, setDiscordConfigured] = useState(false);
  const [updateStatus, setUpdateStatus] = useState<{
    checking: boolean;
    text?: string;
    url?: string;
  }>({ checking: false });

  useEffect(() => {
    window.electronAPI?.discord
      ?.getStatus()
      .then((status) => setDiscordConfigured(status.configured))
      .catch((error: unknown) => {
        console.error('Could not load Discord Rich Presence status:', error);
      });
    window.electronAPI?.scrobble
      ?.getStatus()
      .then((status) => {
        if (!status) return;
        setLastFmConfigured(status.configured);
        setLastFmConnected(status.connected);
        if (status.username) setLastFmUsername(status.username);
      })
      .catch((error: unknown) => {
        setScrobbleStatus(`Could not load Last.fm status: ${String(error)}`);
      });
    window.electronAPI?.ytmusic
      ?.getAccountStatus()
      .then((res) => {
        if (res) setYtConnected(res.connected);
      })
      .catch(() => {});
    window.electronAPI?.ai
      ?.getConfig()
      .then((cfg) => {
        if (!cfg) return;
        setAiProvider(cfg.provider);
        setAiModel(cfg.model);
        setAiLanguage(cfg.targetLanguage);
        if (cfg.configured) setAiStatus('API key configured');
      })
      .catch(() => {});
  }, []);

  const handleSaveAI = async (e: React.FormEvent) => {
    e.preventDefault();
    const res = await window.electronAPI?.ai?.configure({
      provider: aiProvider,
      apiKey: aiApiKey,
      model: aiModel,
      targetLanguage: aiLanguage,
    });
    if (res?.ok) {
      setAiApiKey('');
      setAiStatus(res.configured ? 'AI translation settings saved.' : 'Saved (add an API key to translate)');
    }
  };

  const handleSaveListenBrainz = async (e: React.FormEvent) => {
    e.preventDefault();
    const res = await window.electronAPI?.scrobble.configureListenBrainz(lbToken);
    if (res?.ok) {
      setLbStatus(lbToken.trim() ? 'ListenBrainz token saved.' : 'ListenBrainz disabled.');
    }
  };

  const handleCheckUpdates = async () => {
    setUpdateStatus({ checking: true });
    try {
      const res = await window.electronAPI?.checkUpdates();
      if (!res?.ok) {
        setUpdateStatus({ checking: false, text: `Update check failed: ${res?.error || 'No response from TuneRust updater.'}` });
        return;
      }
      if (res.hasUpdate) {
        setUpdateStatus({
          checking: false,
          text: `Update available: v${res.latestVersion} (current v${res.currentVersion})`,
          url: res.url,
        });
      } else {
        setUpdateStatus({ checking: false, text: `You are up to date (v${res.currentVersion})` });
      }
    } catch (error) {
      setUpdateStatus({ checking: false, text: `Update check failed: ${String(error)}` });
    }
  };

  const handleLastFmLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await window.electronAPI?.scrobble.login(lastFmUsername, lastFmPassword);
      if (res?.ok) {
        setLastFmConnected(true);
        setLastFmUsername(res.username);
        setScrobbleStatus(`Signed in to Last.fm as ${res.username}.`);
      } else {
        setScrobbleStatus('Could not sign in to Last.fm.');
      }
    } catch (error) {
      setScrobbleStatus(String(error));
    } finally {
      setLastFmPassword('');
    }
  };

  const handleLastFmLogout = async () => {
    try {
      await window.electronAPI?.scrobble.logout();
      setLastFmConnected(false);
      setScrobbleStatus('Signed out of Last.fm.');
    } catch (error) {
      setScrobbleStatus(`Could not sign out of Last.fm: ${String(error)}`);
    }
  };

  return (
    <div className="p-6 max-w-4xl space-y-6 pb-20">
      <div className="flex items-center justify-between flex-wrap gap-3">
        <div>
          <h1 className="text-2xl font-bold text-on-surface">Settings</h1>
          <p className="text-xs text-on-surface-variant mt-0.5">
            Appearance, playback, accounts, and backups (auto-saved)
          </p>
        </div>

        <div className="flex items-center gap-1 bg-surface-container p-1 rounded-xl">
          {(
            [
              { id: 'general', label: 'Appearance' },
              { id: 'playback', label: 'Playback & EQ' },
              { id: 'accounts', label: 'Accounts & AI' },
              { id: 'data', label: 'Sync & About' },
            ] as const
          ).map((t) => (
            <button
              key={t.id}
              onClick={() => setActiveTab(t.id)}
              className={`px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                activeTab === t.id
                  ? 'bg-primary text-on-primary'
                  : 'text-on-surface-variant hover:text-on-surface'
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>
      </div>

      {activeTab === 'general' && (
        <div className="space-y-5">
          <section className="bg-surface-container rounded-2xl p-5 space-y-5 border border-outline-variant/30">
            <div className="flex items-center gap-2.5">
              <Palette className="text-primary" size={20} />
              <h2 className="text-base font-semibold text-on-surface">Material You Theme</h2>
            </div>

            <div>
              <label className="text-xs font-medium text-on-surface-variant mb-2 block">Theme Mode</label>
              <div className="flex gap-2">
                {(['dark', 'amoled', 'light'] as const).map((mode) => (
                  <button
                    key={mode}
                    onClick={() => setTheme(mode)}
                    className={`px-4 py-2 rounded-xl text-xs font-medium capitalize transition-colors ${
                      theme === mode
                        ? 'bg-primary text-on-primary'
                        : 'bg-surface-container-high text-on-surface hover:bg-surface-container-highest'
                    }`}
                  >
                    {mode}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <label className="text-xs font-medium text-on-surface-variant mb-2 block">Accent Color</label>
              <div className="flex flex-wrap gap-3">
                {SEED_COLORS.map((c) => (
                  <button
                    key={c.hex}
                    onClick={() => setSeedColor(c.hex)}
                    className={`w-8 h-8 rounded-full transition-transform ${
                      seedColor === c.hex
                        ? 'scale-110 ring-2 ring-primary ring-offset-2 ring-offset-surface'
                        : 'hover:scale-105'
                    }`}
                    style={{ backgroundColor: c.hex }}
                    title={c.name}
                  />
                ))}
              </div>
            </div>

            <SettingToggle
              label="Ambient Now Playing Canvas"
              description="Animate blurred artwork backdrop inside Now Playing"
              checked={canvasEnabled}
              onToggle={() => setCanvasEnabled(!canvasEnabled)}
            />
          </section>

          <section className="bg-surface-container rounded-2xl p-5 space-y-3 border border-outline-variant/30">
            <h2 className="text-sm font-semibold text-on-surface">Desktop Integrations</h2>
            <SettingToggle
              label="Discord Rich Presence"
              description={
                discordConfigured
                  ? 'Show the current track on your Discord status'
                  : 'Unavailable in this build. Configure DISCORD_CLIENT_ID to enable.'
              }
              checked={discordConfigured && discordRpcEnabled}
              disabled={!discordConfigured}
              onToggle={() => setDiscordRpcEnabled(!discordRpcEnabled)}
            />
            <div className="flex items-center justify-between p-3 rounded-xl bg-surface-container-high">
              <div className="flex items-center gap-3">
                <FolderDown size={18} className="text-primary" />
                <div>
                  <p className="text-sm font-medium text-on-surface">Downloads Folder</p>
                  <p className="text-xs text-on-surface-variant">Saved offline tracks location</p>
                </div>
              </div>
              <span className="text-xs font-mono bg-surface-container-highest px-2.5 py-1 rounded-lg text-on-surface">
                ~/Music
              </span>
            </div>
          </section>
        </div>
      )}

      {activeTab === 'playback' && (
        <div className="space-y-5">
          <section className="bg-surface-container rounded-2xl p-5 space-y-4 border border-outline-variant/30">
            <SettingToggle
              label="Volume Normalization"
              description="Keep loudness balanced across quiet and loud tracks (mpv dynaudnorm)"
              checked={normalization}
              onToggle={toggleNormalization}
            />
            <SettingToggle
              label="SponsorBlock Auto-Skip"
              description="Skip non-music segments on YouTube tracks"
              checked={sponsorBlockEnabled}
              onToggle={() => setSponsorBlockEnabled(!sponsorBlockEnabled)}
            />

            <div className="p-3 rounded-xl bg-surface-container-high space-y-2">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm font-medium text-on-surface">Crossfade Duration</p>
                  <p className="text-xs text-on-surface-variant">Smooth blend between consecutive tracks</p>
                </div>
                <span className="text-xs font-bold text-primary tabular-nums">
                  {crossfade === 0 ? 'Off' : `${crossfade}s`}
                </span>
              </div>
              <input
                type="range"
                min={0}
                max={20}
                step={1}
                value={crossfade}
                onChange={(e) => setCrossfade(parseInt(e.target.value, 10))}
                className="w-full accent-primary cursor-pointer"
              />
            </div>

            <div className="p-3 rounded-xl bg-surface-container-high space-y-2">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm font-medium text-on-surface">Lyrics Sync Offset</p>
                  <p className="text-xs text-on-surface-variant">Shift synced lyrics earlier (-) or later (+)</p>
                </div>
                <span className="text-xs font-bold text-primary tabular-nums">
                  {lyricsOffset > 0 ? `+${lyricsOffset}ms` : `${lyricsOffset}ms`}
                </span>
              </div>
              <div className="flex items-center gap-3">
                <input
                  type="range"
                  min={-3000}
                  max={3000}
                  step={100}
                  value={lyricsOffset}
                  onChange={(e) => setLyricsOffset(parseInt(e.target.value, 10))}
                  className="w-full accent-primary cursor-pointer"
                />
                <button
                  onClick={() => setLyricsOffset(0)}
                  className="px-3 py-1 rounded-lg bg-surface-container-highest text-xs font-medium text-on-surface"
                >
                  Reset
                </button>
              </div>
            </div>
          </section>

          <section className="bg-surface-container rounded-2xl p-5 space-y-4 border border-outline-variant/30">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <Sliders className="text-primary" size={20} />
                <div>
                  <h2 className="text-base font-semibold text-on-surface">5-Band Graphic Equalizer</h2>
                  <p className="text-xs text-on-surface-variant">Active via mpv audio filter</p>
                </div>
              </div>
              <span className="text-xs font-semibold text-primary bg-primary/10 px-2.5 py-1 rounded-full">
                {eqPreset}
              </span>
            </div>

            <div className="flex flex-wrap gap-2">
              {Object.entries(EQ_PRESETS).map(([name, bands]) => (
                <button
                  key={name}
                  onClick={() => changeEq(bands, name)}
                  className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                    eqPreset === name
                      ? 'bg-primary text-on-primary'
                      : 'bg-surface-container-high text-on-surface-variant hover:text-on-surface'
                  }`}
                >
                  {name}
                </button>
              ))}
            </div>

            <div className="grid grid-cols-5 gap-3">
              {EQ_BAND_LABELS.map((label, idx) => {
                const val = eqBands[idx] ?? 0;
                return (
                  <div key={label} className="flex flex-col items-center gap-2 p-3 rounded-xl bg-surface-container-high">
                    <span className="text-[11px] font-mono font-semibold text-primary tabular-nums">
                      {val > 0 ? `+${val}dB` : `${val}dB`}
                    </span>
                    <input
                      type="range"
                      min={-12}
                      max={12}
                      step={1}
                      value={val}
                      onChange={(e) => {
                        const next = [...eqBands];
                        next[idx] = parseInt(e.target.value, 10);
                        changeEq(next, 'Custom');
                      }}
                      className="w-full accent-primary cursor-pointer"
                      aria-label={`${label} band`}
                    />
                    <span className="text-[11px] text-on-surface-variant">{label}</span>
                  </div>
                );
              })}
            </div>
          </section>
        </div>
      )}

      {activeTab === 'accounts' && (
        <div className="space-y-5">
          <section className="bg-surface-container rounded-2xl p-5 space-y-3 border border-outline-variant/30">
            <div className="flex items-center justify-between flex-wrap gap-3">
              <div className="flex items-center gap-2.5">
                <Radio className="text-error" size={20} />
                <div>
                  <h2 className="text-base font-semibold text-on-surface">YouTube Music Account</h2>
                  <p className="text-xs text-on-surface-variant">
                    {ytConnected ? 'Signed in with authenticated InnerTube session' : 'Optional sign-in for personalized feeds'}
                  </p>
                </div>
              </div>
              {ytConnected ? (
                <button
                  onClick={async () => {
                    await window.electronAPI?.ytmusic.logout();
                    setYtConnected(false);
                    setYtStatusMsg('Signed out of YouTube Music.');
                  }}
                  className="px-4 py-2 rounded-xl bg-error-container text-on-error-container font-semibold text-xs"
                >
                  Sign Out
                </button>
              ) : (
                <button
                  onClick={async () => {
                    setYtStatusMsg(null);
                    const res = await window.electronAPI?.ytmusic.login();
                    if (res?.ok) {
                      setYtConnected(true);
                      setYtStatusMsg('Signed in to YouTube Music.');
                    } else if (res?.error) {
                      setYtStatusMsg(res.error);
                    }
                  }}
                  className="px-4 py-2 rounded-xl bg-primary text-on-primary font-semibold text-xs"
                >
                  Sign In with Google
                </button>
              )}
            </div>
            {ytStatusMsg && <p className="text-xs text-primary">{ytStatusMsg}</p>}
          </section>

          <section className="bg-surface-container rounded-2xl p-5 flex items-center justify-between gap-3 border border-outline-variant/30">
            <div className="flex items-center gap-2.5">
              <ListMusic className="text-[#1DB954]" size={20} />
              <div>
                <h2 className="text-base font-semibold text-on-surface">Spotify Connect</h2>
                <p className="text-xs text-on-surface-variant">Import Liked Songs & Playlists into TuneRust</p>
              </div>
            </div>
            <button
              onClick={() => navigate('/spotify')}
              className="px-4 py-2 rounded-xl bg-[#1DB954] hover:bg-[#1ed760] text-black font-bold text-xs transition-colors"
            >
              Open Spotify
            </button>
          </section>

          <section className="bg-surface-container rounded-2xl p-5 space-y-3 border border-outline-variant/30">
            <h2 className="text-base font-semibold text-on-surface">Last.fm &amp; ListenBrainz Scrobbling</h2>
            <p className="text-xs text-on-surface-variant">
              Sign in with your Last.fm username and password. TuneRust handles its app credentials in the build; you do not need to enter an API key.
            </p>
            {!lastFmConfigured && (
              <p className="text-xs text-amber-400">
                Last.fm sign-in is not configured in this build. The app publisher must provide Last.fm API credentials.
              </p>
            )}
            {lastFmConnected ? (
              <div className="flex items-center justify-between gap-3">
                <p className="text-sm text-on-surface">Connected as {lastFmUsername}</p>
                <button
                  type="button"
                  onClick={handleLastFmLogout}
                  className="px-4 py-2 rounded-xl bg-surface-container-high hover:bg-surface-container-highest text-on-surface text-xs font-medium"
                >
                  Sign out
                </button>
              </div>
            ) : (
              <form onSubmit={handleLastFmLogin} className="space-y-3">
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                  <input
                    type="text"
                    autoComplete="username"
                    value={lastFmUsername}
                    onChange={(e) => setLastFmUsername(e.target.value)}
                    placeholder="Last.fm username"
                    className="w-full px-3 py-2 text-sm rounded-xl bg-surface-container-high text-on-surface border border-outline-variant/20 focus:outline-none focus:ring-1 focus:ring-primary"
                    required
                  />
                  <input
                    type="password"
                    autoComplete="current-password"
                    value={lastFmPassword}
                    onChange={(e) => setLastFmPassword(e.target.value)}
                    placeholder="Last.fm password"
                    className="w-full px-3 py-2 text-sm rounded-xl bg-surface-container-high text-on-surface border border-outline-variant/20 focus:outline-none focus:ring-1 focus:ring-primary"
                    required
                  />
                </div>
                <button
                  type="submit"
                  disabled={!lastFmConfigured}
                  className="px-4 py-2 rounded-xl bg-primary text-on-primary text-xs font-medium disabled:opacity-50"
                >
                  Sign in to Last.fm
                </button>
              </form>
            )}
              {scrobbleStatus && <p className="text-xs text-primary">{scrobbleStatus}</p>}

            <form onSubmit={handleSaveListenBrainz} className="flex flex-col sm:flex-row gap-3 pt-2 border-t border-outline-variant/20">
              <input
                type="password"
                value={lbToken}
                onChange={(e) => setLbToken(e.target.value)}
                placeholder="ListenBrainz User Token"
                className="flex-1 px-3 py-2 text-sm rounded-xl bg-surface-container-high text-on-surface border border-outline-variant/20 focus:outline-none focus:ring-1 focus:ring-primary"
              />
              <button
                type="submit"
                className="px-4 py-2 rounded-xl bg-surface-container-high hover:bg-surface-container-highest text-on-surface text-xs font-medium shrink-0"
              >
                Save Token
              </button>
            </form>
            {lbStatus && <p className="text-xs text-primary">{lbStatus}</p>}
          </section>

          <section className="bg-surface-container rounded-2xl p-5 space-y-3 border border-outline-variant/30">
            <div className="flex items-center gap-2.5">
              <Languages className="text-primary" size={20} />
              <div>
                <h2 className="text-base font-semibold text-on-surface">AI Lyrics Translation</h2>
                <p className="text-xs text-on-surface-variant">Translate lyrics with your own OpenAI, OpenRouter, or Gemini key</p>
              </div>
            </div>
            <form onSubmit={handleSaveAI} className="space-y-3">
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <select
                  value={aiProvider}
                  onChange={(e) => setAiProvider(e.target.value as 'openai' | 'openrouter' | 'gemini')}
                  className="w-full px-3 py-2 text-sm rounded-xl bg-surface-container-high text-on-surface border border-outline-variant/20"
                >
                  <option value="openai">OpenAI</option>
                  <option value="openrouter">OpenRouter</option>
                  <option value="gemini">Google Gemini</option>
                </select>
                <input
                  type="text"
                  value={aiModel}
                  onChange={(e) => setAiModel(e.target.value)}
                  placeholder="Model (e.g. gpt-4o-mini)"
                  className="w-full px-3 py-2 text-sm rounded-xl bg-surface-container-high text-on-surface border border-outline-variant/20"
                />
                <input
                  type="text"
                  value={aiLanguage}
                  onChange={(e) => setAiLanguage(e.target.value)}
                  placeholder="Target Language"
                  className="w-full px-3 py-2 text-sm rounded-xl bg-surface-container-high text-on-surface border border-outline-variant/20"
                />
              </div>
              <div className="flex flex-col sm:flex-row gap-3">
                <input
                  type="password"
                  value={aiApiKey}
                  onChange={(e) => setAiApiKey(e.target.value)}
                  placeholder="API Key (leave blank to keep existing)"
                  className="flex-1 px-3 py-2 text-sm rounded-xl bg-surface-container-high text-on-surface border border-outline-variant/20"
                />
                <button
                  type="submit"
                  className="px-4 py-2 rounded-xl bg-primary text-on-primary text-xs font-medium shrink-0"
                >
                  Save AI Settings
                </button>
              </div>
              {aiStatus && <p className="text-xs text-primary">{aiStatus}</p>}
            </form>
          </section>
        </div>
      )}

      {activeTab === 'data' && (
        <div className="space-y-5">
          <section className="bg-surface-container rounded-2xl p-5 space-y-4 border border-outline-variant/30">
            <div className="flex items-center justify-between flex-wrap gap-3">
              <div className="flex items-center gap-2.5">
                <Users className="text-primary" size={20} />
                <div>
                  <h2 className="text-base font-semibold text-on-surface">Together Mode (LAN Sync)</h2>
                  <p className="text-xs text-on-surface-variant">Host or join a playback room over LAN/VPN</p>
                </div>
              </div>
              {hostingUrl ? (
                <button
                  onClick={() => stopTogetherHost()}
                  className="px-4 py-2 rounded-xl bg-error/20 text-error text-xs font-semibold"
                >
                  Stop Hosting
                </button>
              ) : (
                <button
                  onClick={() => startTogetherHost()}
                  className="px-4 py-2 rounded-xl bg-primary text-on-primary text-xs font-semibold"
                >
                  Host Room
                </button>
              )}
            </div>

            {hostingUrl && (
              <div className="flex items-center justify-between flex-wrap gap-2 bg-primary/10 px-3.5 py-2.5 rounded-xl text-xs">
                <span className="text-on-surface font-mono select-all">{hostingUrl}</span>
                <span className="text-primary font-semibold">
                  {hostingClients} listener{hostingClients === 1 ? '' : 's'} connected
                </span>
              </div>
            )}

            <form
              onSubmit={(e) => {
                e.preventDefault();
                joinTogetherRoom(togetherJoinInput);
              }}
              className="flex flex-col sm:flex-row gap-3"
            >
              <input
                type="text"
                value={togetherJoinInput}
                onChange={(e) => setTogetherJoinInput(e.target.value)}
                placeholder="ws://192.168.x.x:47820"
                className="flex-1 px-3 py-2 text-sm rounded-xl bg-surface-container-high text-on-surface border border-outline-variant/20"
              />
              {connectedUrl ? (
                <button
                  type="button"
                  onClick={() => leaveTogetherRoom()}
                  className="px-4 py-2 rounded-xl bg-surface-container-high text-on-surface text-xs font-medium shrink-0"
                >
                  Leave Room
                </button>
              ) : (
                <button
                  type="submit"
                  className="px-4 py-2 rounded-xl bg-surface-container-high text-on-surface text-xs font-medium shrink-0"
                >
                  Join Room
                </button>
              )}
            </form>
            {togetherStatus && <p className="text-xs text-primary">{togetherStatus}</p>}
          </section>

          <section className="bg-surface-container rounded-2xl p-5 space-y-3 border border-outline-variant/30">
            <div className="flex items-center justify-between flex-wrap gap-3">
              <div>
                <h2 className="text-base font-semibold text-on-surface">Backup &amp; Restore</h2>
                <p className="text-xs text-on-surface-variant">Export or merge favorites, playlists, stats, and podcasts</p>
              </div>
              <div className="flex gap-2">
                <button
                  onClick={async () => {
                    const res = await window.electronAPI?.storage?.exportBackup();
                    if (res?.ok && res.path) setBackupStatus(`Exported backup to ${res.path}`);
                  }}
                  className="px-3.5 py-2 rounded-xl bg-primary text-on-primary text-xs font-semibold"
                >
                  Export JSON
                </button>
                <button
                  onClick={async () => {
                    const res = await window.electronAPI?.storage?.importBackup();
                    if (res?.ok && res.state) {
                      const lib = useLibraryStore.getState();
                      lib.setFavorites(res.state.favorites);
                      lib.setCustomPlaylists(res.state.playlists);
                      lib.setStats(res.state.playStats, res.state.totalListeningSeconds);
                      setBackupStatus(
                        `Restored ${res.state.favorites.length} favorites & ${res.state.playlists.length} playlists`
                      );
                    } else if (res?.error) {
                      setBackupStatus(res.error);
                    }
                  }}
                  className="px-3.5 py-2 rounded-xl bg-surface-container-high hover:bg-surface-container-highest text-xs font-semibold text-on-surface"
                >
                  Import JSON
                </button>
              </div>
            </div>
            {backupStatus && <p className="text-xs text-primary">{backupStatus}</p>}
          </section>

          <section className="bg-surface-container rounded-2xl p-5 space-y-3 border border-outline-variant/30">
            <div className="flex items-center justify-between flex-wrap gap-3">
              <div className="flex items-center gap-2.5">
                <Info className="text-primary" size={20} />
                <div>
                  <h2 className="text-base font-semibold text-on-surface">TuneRust</h2>
                  <p className="text-xs text-on-surface-variant">Version {APP_VERSION} • Tauri + Rust services</p>
                </div>
              </div>
              <button
                onClick={handleCheckUpdates}
                disabled={updateStatus.checking}
                className="px-3.5 py-2 rounded-xl bg-surface-container-high hover:bg-surface-container-highest text-xs font-semibold text-on-surface disabled:opacity-50"
              >
                {updateStatus.checking ? 'Checking...' : 'Check Updates'}
              </button>
            </div>

            {updateStatus.text && (
              <div className="flex items-center gap-3 text-xs text-primary bg-primary/10 px-3 py-2 rounded-xl">
                <span>{updateStatus.text}</span>
                {updateStatus.url && (
                  <button
                    onClick={() => window.electronAPI?.openExternal(updateStatus.url!)}
                    className="underline font-semibold"
                  >
                    Download Update
                  </button>
                )}
              </div>
            )}

            <div className="flex gap-4 pt-1">
              <button
                onClick={() => window.electronAPI?.openExternal('https://github.com/rukamori/ArchiveTune')}
                className="flex items-center gap-1.5 text-xs text-primary hover:underline"
              >
                Upstream ArchiveTune <ExternalLink size={12} />
              </button>
              <button
                onClick={() => window.electronAPI?.openExternal('https://github.com/nevemneznamhehe/TunerRust')}
                className="flex items-center gap-1.5 text-xs text-primary hover:underline"
              >
                Desktop Repository <ExternalLink size={12} />
              </button>
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
