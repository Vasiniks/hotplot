// Runs beside the page, in the extension's own world: tells the page's script where the extension's files are, and the page's style which look is chosen.
document.documentElement.dataset.hotplot = chrome.runtime.getURL('');

const wear = (settings: unknown) => { document.documentElement.dataset.hotplotLook = (settings as { theme?: string } | undefined)?.theme ?? 'light'; };
void chrome.storage.local.get('settings').then(all => wear(all.settings));
chrome.storage.onChanged.addListener((changes, area) => { if (area === 'local' && changes.settings) wear(changes.settings.newValue); });
