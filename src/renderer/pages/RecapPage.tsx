import React, { useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { BarChart3, ChevronLeft, ChevronRight, Clock3, Headphones, Music2, Users } from 'lucide-react';

type RecapPeriod = 'month' | 'year';

interface ListeningRecap {
  playCount: number;
  uniqueTracks: number;
  uniqueArtists: number;
  listeningSeconds: number;
  topTracks: Array<{
    id: string;
    title?: string;
    artist?: string;
    plays: number;
    listenedSeconds: number;
  }>;
  topArtists: Array<{ name: string; plays: number; listenedSeconds: number }>;
}

function getPeriodRange(period: RecapPeriod, offset: number) {
  const now = new Date();
  const start = period === 'month'
    ? new Date(now.getFullYear(), now.getMonth() + offset, 1)
    : new Date(now.getFullYear() + offset, 0, 1);
  const end = period === 'month'
    ? new Date(start.getFullYear(), start.getMonth() + 1, 1)
    : new Date(start.getFullYear() + 1, 0, 1);
  const label = period === 'month'
    ? start.toLocaleDateString(undefined, { month: 'long', year: 'numeric' })
    : start.getFullYear().toString();

  return { startMs: start.getTime(), endMs: end.getTime(), label };
}

function formatListenTime(seconds: number) {
  if (seconds < 60) return `${Math.round(seconds)} sec`;
  if (seconds < 3600) return `${Math.round(seconds / 60)} min`;
  return `${(seconds / 3600).toFixed(1)} hr`;
}

export default function RecapPage() {
  const [period, setPeriod] = useState<RecapPeriod>('month');
  const [offset, setOffset] = useState(0);
  const range = useMemo(() => getPeriodRange(period, offset), [period, offset]);
  const { data, isLoading, isError } = useQuery<ListeningRecap>({
    queryKey: ['listeningRecap', range.startMs, range.endMs],
    queryFn: () => window.electronAPI.stats.getRecap(range.startMs, range.endMs),
  });

  const summary = data ?? {
    playCount: 0,
    uniqueTracks: 0,
    uniqueArtists: 0,
    listeningSeconds: 0,
    topTracks: [],
    topArtists: [],
  };

  return (
    <div className="p-6 space-y-6 pb-24">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="signal-label text-[10px] uppercase text-primary">Personal analytics / listening history</p>
          <h1 className="mt-2 text-3xl font-semibold tracking-tight text-on-surface">Your recap<span className="text-primary">.</span></h1>
          <p className="mt-1 text-sm text-on-surface-variant">A private look at what you have been listening to.</p>
        </div>
        <div className="flex items-center gap-1 rounded-lg border border-outline-variant/60 bg-surface-container p-1">
          {(['month', 'year'] as const).map((value) => (
            <button
              key={value}
              onClick={() => {
                setPeriod(value);
                setOffset(0);
              }}
              aria-pressed={period === value}
              className={`rounded-md px-3 py-1.5 text-xs font-medium capitalize transition-colors ${
                period === value ? 'bg-primary text-on-primary' : 'text-on-surface-variant hover:text-on-surface'
              }`}
            >
              {value}
            </button>
          ))}
        </div>
      </header>

      <section className="flex items-center justify-between rounded-xl border border-outline-variant/50 bg-surface-container px-4 py-3">
        <button
          onClick={() => setOffset((value) => value - 1)}
          className="rounded-md p-2 text-on-surface-variant transition-colors hover:bg-surface-container-high hover:text-on-surface"
          aria-label={`Previous ${period}`}
        >
          <ChevronLeft size={17} />
        </button>
        <p className="signal-label text-xs uppercase text-on-surface">{range.label}</p>
        <button
          onClick={() => setOffset((value) => Math.min(0, value + 1))}
          disabled={offset === 0}
          className="rounded-md p-2 text-on-surface-variant transition-colors hover:bg-surface-container-high hover:text-on-surface disabled:cursor-not-allowed disabled:opacity-30"
          aria-label={`Next ${period}`}
        >
          <ChevronRight size={17} />
        </button>
      </section>

      {isError ? (
        <div className="rounded-xl border border-error/30 bg-error/5 px-5 py-4 text-sm text-error" role="alert">
          Could not load your listening recap. Try again in a moment.
        </div>
      ) : (
        <>
          <section className="grid grid-cols-2 xl:grid-cols-4 gap-3">
            {[
              { label: 'Plays', value: summary.playCount.toLocaleString(), icon: Headphones },
              { label: 'Listening time', value: formatListenTime(summary.listeningSeconds), icon: Clock3 },
              { label: 'Unique tracks', value: summary.uniqueTracks.toLocaleString(), icon: Music2 },
              { label: 'Unique artists', value: summary.uniqueArtists.toLocaleString(), icon: Users },
            ].map(({ label, value, icon: Icon }) => (
              <article key={label} className="stat-panel rounded-xl border border-outline-variant/50 p-4">
                <div className="flex items-center justify-between">
                  <p className="signal-label text-[9px] uppercase text-on-surface-variant">{label}</p>
                  <Icon size={15} className="text-primary" />
                </div>
                <p className="mt-3 text-2xl font-semibold tabular-nums text-on-surface">
                  {isLoading ? '—' : value}
                </p>
              </article>
            ))}
          </section>

          {summary.playCount === 0 && !isLoading ? (
            <section className="rounded-2xl border border-outline-variant/50 bg-surface-container px-6 py-12 text-center">
              <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-xl border border-primary/25 bg-primary/10 text-primary">
                <BarChart3 size={22} />
              </div>
              <h2 className="mt-4 text-lg font-semibold text-on-surface">Your story starts with a track.</h2>
              <p className="mx-auto mt-2 max-w-md text-sm leading-6 text-on-surface-variant">
                TuneRust records plays and actual listening time locally. Your recap will appear here as you listen.
              </p>
            </section>
          ) : (
            <div className="grid grid-cols-1 xl:grid-cols-2 gap-4">
              <section className="rounded-xl border border-outline-variant/50 bg-surface-container p-5">
                <div className="flex items-center justify-between gap-3">
                  <div>
                    <p className="signal-label text-[9px] uppercase text-primary">Top rotation</p>
                    <h2 className="mt-1 text-base font-semibold text-on-surface">Most played tracks</h2>
                  </div>
                  <Music2 size={17} className="text-on-surface-variant" />
                </div>
                <div className="mt-4 divide-y divide-outline-variant/40">
                  {summary.topTracks.map((track, index) => (
                    <div key={track.id} className="flex items-center gap-3 py-3">
                      <span className="signal-label w-5 text-xs text-on-surface-variant">{String(index + 1).padStart(2, '0')}</span>
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-sm font-medium text-on-surface">{track.title || 'Unknown track'}</p>
                        <p className="truncate text-xs text-on-surface-variant">{track.artist || 'Unknown artist'}</p>
                      </div>
                      <span className="signal-label shrink-0 text-[10px] text-primary">{track.plays} plays</span>
                    </div>
                  ))}
                  {summary.topTracks.length === 0 && <p className="py-8 text-center text-sm text-on-surface-variant">Listening data will appear here.</p>}
                </div>
              </section>

              <section className="rounded-xl border border-outline-variant/50 bg-surface-container p-5">
                <div className="flex items-center justify-between gap-3">
                  <div>
                    <p className="signal-label text-[9px] uppercase text-primary">Your sound</p>
                    <h2 className="mt-1 text-base font-semibold text-on-surface">Top artists</h2>
                  </div>
                  <Users size={17} className="text-on-surface-variant" />
                </div>
                <div className="mt-4 space-y-3">
                  {summary.topArtists.map((artist, index) => {
                    const maxPlays = summary.topArtists[0]?.plays || 1;
                    return (
                      <div key={artist.name} className="space-y-1.5">
                        <div className="flex items-center justify-between gap-3 text-xs">
                          <span className="truncate font-medium text-on-surface">{artist.name}</span>
                          <span className="signal-label shrink-0 text-[10px] text-on-surface-variant">{artist.plays} plays</span>
                        </div>
                        <div className="h-1.5 overflow-hidden rounded-full bg-surface-container-highest">
                          <div
                            className={`h-full rounded-full ${index === 0 ? 'bg-primary' : 'bg-primary/55'}`}
                            style={{ width: `${Math.max(4, (artist.plays / maxPlays) * 100)}%` }}
                          />
                        </div>
                      </div>
                    );
                  })}
                  {summary.topArtists.length === 0 && <p className="py-8 text-center text-sm text-on-surface-variant">Artist stats will appear here.</p>}
                </div>
              </section>
            </div>
          )}
        </>
      )}
    </div>
  );
}
