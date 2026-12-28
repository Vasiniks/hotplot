// A menu under a button, as VS Code has them.
export type Entry = { label: string; key?: string; on?: boolean; run: () => void } | { head: string } | 'line';

export function openMenu(under: HTMLElement, entries: Entry[]) {
  document.querySelector('.menu')?.remove();
  const menu = document.createElement('ul');
  menu.className = 'menu'; menu.setAttribute('role', 'menu');
  const shut = () => { menu.remove(); removeEventListener('pointerdown', outside, true); removeEventListener('blur', shut); };
  const outside = (e: Event) => { if (!menu.contains(e.target as Node)) shut(); };
  for (const e of entries) {
    const li = document.createElement('li');
    li.setAttribute('role', 'none');
    if (e === 'line') li.append(document.createElement('hr'));
    else if ('head' in e) { li.className = 'head'; li.textContent = e.head; }
    else {
      const b = document.createElement('button'), mark = document.createElement('span');
      b.type = 'button';
      b.setAttribute('role', e.on === undefined ? 'menuitem' : 'menuitemcheckbox');
      if (e.on !== undefined) b.setAttribute('aria-checked', String(e.on));
      mark.className = 'codicon' + (e.on ? ' codicon-check' : '');
      b.append(mark, e.label);
      if (e.key) b.append(Object.assign(document.createElement('span'), { className: 'key', textContent: e.key }));
      b.onclick = () => { shut(); e.run(); };
      li.append(b);
    }
    menu.append(li);
  }
  document.body.append(menu);
  const r = under.getBoundingClientRect(), m = menu.getBoundingClientRect();
  menu.style.top = `${Math.min(r.bottom + 2, innerHeight - m.height - 8)}px`;
  menu.style.left = `${Math.max(4, Math.min(r.left, innerWidth - m.width - 8))}px`;
  const items = [...menu.querySelectorAll('button')];
  items[0]?.focus();
  menu.onkeydown = e => {
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'Escape') { shut(); under.focus(); }
    else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); items[(i + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length]?.focus(); }
    else if (e.key === 'Tab') shut();
  };
  addEventListener('pointerdown', outside, true); addEventListener('blur', shut);
}
