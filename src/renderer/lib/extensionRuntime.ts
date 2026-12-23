export interface InstalledAddons {
  themes: string[];
  extensions: string[];
}

export function applyInstalledExtensions(extensionIds: string[]) {
  const root = document.documentElement;
  root.dataset.tunerustCompact = String(extensionIds.includes('compact-sidebar'));
  root.dataset.tunerustFocus = String(extensionIds.includes('focus-mode'));
}
