import React from 'react';
import { Minus, Square, X, Disc3, Radio } from 'lucide-react';

export default function TitleBar() {
  return (
    <div
      data-tauri-drag-region
      className="titlebar-drag relative z-10 flex items-center h-11 px-4 bg-surface-container/95 select-none shrink-0 border-b border-outline-variant/50"
    >
      {/* App name */}
      <span className="inline-flex items-center gap-2 text-[11px] font-mono font-semibold text-on-surface-variant tracking-wide">
        <Disc3 size={15} className="text-primary" />
        TUNERUST <span className="text-on-surface-variant/40">/</span> AUDIO CONSOLE
      </span>

      <div className="flex-1" />

      <span className="hidden sm:inline-flex items-center gap-1.5 mr-4 text-[9px] font-mono uppercase tracking-wider text-on-surface-variant/80">
        <Radio size={11} className="text-primary" /> Playback ready
      </span>

      <div className="titlebar-no-drag flex items-center gap-1">
        <button
          onClick={() => window.electronAPI?.minimize()}
          className="w-8 h-8 flex items-center justify-center rounded-md hover:bg-surface-container-high transition-colors text-on-surface-variant"
          aria-label="Minimize"
        >
          <Minus size={14} />
        </button>
        <button
          onClick={() => window.electronAPI?.maximize()}
          className="w-8 h-8 flex items-center justify-center rounded-md hover:bg-surface-container-high transition-colors text-on-surface-variant"
          aria-label="Maximize"
        >
          <Square size={12} />
        </button>
        <button
          onClick={() => window.electronAPI?.close()}
          className="w-8 h-8 flex items-center justify-center rounded-md hover:bg-error hover:text-on-error transition-colors text-on-surface-variant"
          aria-label="Close"
        >
          <X size={14} />
        </button>
      </div>
    </div>
  );
}
