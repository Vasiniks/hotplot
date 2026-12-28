// Runs beside the page, in the extension's own world: tells the page's script where the extension's files are.
document.documentElement.dataset.hotplot = chrome.runtime.getURL('');
