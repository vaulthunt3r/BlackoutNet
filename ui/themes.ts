import catalog from './themes.json' with {type:'json'};

export const themes = catalog;
export function themeId(value = 'system', legacyPalette = 'phosphor'): string {
 const id = value === 'pixel' ? legacyPalette : value;
 return id === 'system' || themes.some(t => t.id === id) ? id : 'system';
}
export function resolveTheme(value: string, legacyPalette: string, systemDark: boolean) {
 const id = themeId(value, legacyPalette);
 return themes.find(t => t.id === (id === 'system' ? systemDark ? 'dark' : 'light' : id))!;
}
export function applyTheme(value: string, legacyPalette: string, systemDark: boolean) {
 const theme = resolveTheme(value, legacyPalette, systemDark);
 const root = document.documentElement;
 root.dataset.skin = 'pixel';
 root.dataset.theme = theme.dark ? 'dark' : 'light';
 root.dataset.palette = theme.id;
 for (const key of ['bg', 'surface', 'sidebar', 'text', 'muted', 'accent', 'tx', 'info'] as const) root.style.setProperty(`--${key}`, theme[key]);
 const accentText=theme.accent_text??(theme.dark?theme.bg:'#ffffff');
 root.style.setProperty('--accent-text',accentText);
 root.style.setProperty('--selection-bg',theme.selection_bg??theme.accent);
 root.style.setProperty('--selection-text',theme.selection_text??accentText);
 root.style.setProperty('--network-green',theme.network_green??(theme.dark?'#6bea98':'#197b42'));
 root.style.setProperty('--danger', theme.dark ? '#ffb3a4' : '#a13227');
 root.style.setProperty('--danger-bg', theme.dark ? '#301c19' : '#fff0ed');
 return theme;
}
