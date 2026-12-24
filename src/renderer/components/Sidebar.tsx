import React from 'react';
import { useNavigate, useLocation } from 'react-router-dom';
import { Activity, BarChart3, Home, Search, ListMusic, Library, Podcast, Settings, Music2, Puzzle } from 'lucide-react';
import { APP_VERSION } from '../lib/appVersion';

const NAV_ITEMS = [
  { icon: Home, label: 'Home', path: '/home' },
  { icon: Search, label: 'Search', path: '/search' },
  { icon: ListMusic, label: 'Spotify', path: '/spotify' },
  { icon: BarChart3, label: 'Recap', path: '/recap' },
  { icon: Library, label: 'Library', path: '/library' },
  { icon: Podcast, label: 'Podcasts', path: '/podcasts' },
  { icon: Puzzle, label: 'Marketplace', path: '/marketplace' },
  { icon: Settings, label: 'Settings', path: '/settings' },
];

export default function Sidebar() {
  const navigate = useNavigate();
  const { pathname } = useLocation();

  return (
    <aside className="tunerust-sidebar relative z-10 w-60 shrink-0 bg-surface-container flex flex-col py-4 gap-1 border-r border-outline-variant/60">
      <div className="flex items-center gap-3 px-4 py-3 mb-4">
        <div className="brand-mark flex items-center justify-center w-10 h-10 rounded-xl border border-primary/30 bg-primary/10 text-primary">
          <Music2 size={20} strokeWidth={2.2} />
        </div>
        <div className="min-w-0">
          <span className="block font-bold text-on-surface tracking-tight">TuneRust</span>
          <span className="block mt-0.5 text-[9px] font-mono uppercase tracking-[0.2em] text-on-surface-variant">
            Personal audio system
          </span>
        </div>
      </div>

      {NAV_ITEMS.map(({ icon: Icon, label, path }) => {
        const active = pathname === path || (path === '/home' && (pathname === '/' || pathname === ''));
        return (
          <button
            key={path}
            onClick={() => navigate(path)}
            aria-current={active ? 'page' : undefined}
            className={`nav-item relative flex items-center gap-3 px-4 py-3 mx-2 rounded-lg text-sm font-medium transition-all duration-200 ${
              active
                ? 'bg-primary/10 text-primary border border-primary/20'
                : 'text-on-surface-variant border border-transparent hover:bg-surface-container-high hover:text-on-surface'
            }`}
          >
            <Icon size={20} strokeWidth={active ? 2.5 : 1.8} />
            {label}
          </button>
        );
      })}

      <div className="mt-auto mx-3 pt-4 border-t border-outline-variant/40">
        <div className="flex items-center gap-2 px-2 py-2 text-[10px] font-mono uppercase tracking-wider text-on-surface-variant">
          <span className="signal-dot" />
          <span>Audio core ready</span>
        </div>
        <div className="flex items-end gap-[3px] h-6 px-2 pb-1" aria-hidden="true">
          {[7, 13, 9, 18, 11, 6, 15, 9, 19, 12, 7, 14].map((height, index) => (
            <span
              key={index}
              className="signal-bar flex-1 rounded-full bg-primary/70"
              style={{ height: `${height}px`, animationDelay: `${index * 65}ms` }}
            />
          ))}
        </div>
        <div className="flex items-center justify-between px-2 mt-1 text-[9px] font-mono text-on-surface-variant/70">
          <span className="inline-flex items-center gap-1"><Activity size={10} /> SYSTEM</span>
          <span>{APP_VERSION}</span>
        </div>
      </div>
    </aside>
  );
}
