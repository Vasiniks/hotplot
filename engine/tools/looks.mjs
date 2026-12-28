// How Desmos sets formulas: writes tests/looks.json. Run: node looks.mjs   (or: node looks.mjs 'x^2' ... or @file to print some)
// All places are in pixels beside the upper left corner of the formula, as the list shows it (letters 20.24 high).
import { start } from './desmos.mjs';
import fs from 'fs';

const some = String.raw`
y=x^{2}
f\left(x\right)=x^{2}+3x-5
5\cdot2!
a\cdot b\times c\div d
f'\left(x\right)=f''\left(x\right)
g_{f}+f_{g}+ff
\frac{d}{dx}x^{2}
\theta\pi\alpha\lambda\tau\phi\rho\beta\gamma\omega\sigma\Delta\Omega\Gamma
P.x+P.y
L.\operatorname{length}
-1--2+-3
x^{2^{2}}
x_{1}^{2}+x_{12}+x_{ab}^{cd}
m_{oney}\to m_{oney}+1
\begin{bmatrix}1&2\\3&4\end{bmatrix}
\begin{bmatrix}1&2+x&\frac{1}{2}\\3&4&\end{bmatrix}^{-1}
\begin{bmatrix}1\end{bmatrix}
\log_{2}\left(8\right)+\log_{2}8
\prod_{n=1}^{5}n
\sum_{n=1}^{10}n^{2}+1
\sum_{ }^{ }x
\sum_{i=1}^{\operatorname{length}\left(L\right)}\frac{L\left[i\right]}{2}
x\le y\ge z<w>v\ne u
a\sim b\approx c
\frac{ }{ }
\sqrt{ }+x^{ }+x_{ }
\left(\right)+\left[\right]+\left\{\right\}+\left|\right|
\ln\left(x\right)\cos x
\int_{ }^{ }
\int_{0}^{1}x^{2}dx
\int_{-\infty}^{\frac{1}{2}}e^{-t^{2}}dt+1
\left(\frac{1}{2},\frac{x^{2}}{3}\right)
\sqrt{\frac{a}{b}}
\sqrt{2}+\sqrt{x^{2}+y^{2}}+\sqrt{\sqrt{x}}
\sqrt[3]{8}+\sqrt[n]{\frac{a}{b}}+\sqrt[]{}+\sqrt[100]{x}
\operatorname{polygon}\left(P,Q\right)
\left[1,2,3\right]\left[2\right]
1000000+123.4567+0.1234+1234+12345+123456
\left[1...10\right]+\left[1,3...99\right]
\left[i\cdot2\operatorname{for}i=\left[1...10\right]\right]
a\operatorname{with}b=3
\left\{x>3:1,x\le2:-1,0\right\}
\left\{x>0\right\}
\left\{\frac{x}{2}>0:x^{2}\right\}
\left|x\right|+\left|\frac{x}{y}\right|
50\%\operatorname{of}200
50\%\operatorname{of}\frac{x}{2}
a:b,c;d
\left(x,y\right)\to\left(1,2\right)
\operatorname{mean}\left(L\right)+\operatorname{stdev}\left(L\right)
\sin x+\sin^{2}x+\sin^{-1}\left(x\right)+\sin\left(x\right)
2\sin2x\cos y
x\operatorname{for}y
\min\left(a,b\right)\max\left(a,b\right)
\operatorname{rgb}\left(255,128,0\right)
\frac{\frac{a}{b}}{\frac{c}{d}}
\frac{1}{1+\frac{1}{1+\frac{1}{x}}}
x^{\frac{1}{2}}+x^{\frac{a}{b}+1}
e^{i\pi}+1=0
e^{-\frac{x^{2}}{2}}
\left(\left(\left(x\right)\right)\right)
\left(x^{2}\right)^{2}
\left(x_{1}\right)_{2}
\left[\left(1,2\right),\left(3,4\right)\right]
90\degree+45\degree
x!+\left(x+1\right)!
a\pm b\mp c
\infty+-\infty
\vec{v}+\hat{x}+\bar{x}+\dot{y}+\tilde{z}
\overline{AB}+\underline{x}
\overrightarrow{AB}+\overleftarrow{AB}+\overleftrightarrow{AB}+\overarc{AB}
\binom{n}{k}+1
\left\langle1,2\right\rangle
\angle ABC\parallel d\perp e
\triangle ABC\cong\triangle DEF\square
\varepsilon\vartheta\varphi\varpi\varrho\varsigma\varkappa\digamma\Upsilon
\zeta\eta\iota\kappa\mu\nu\xi\upsilon\chi\psi\epsilon
\Theta\Lambda\Xi\Pi\Sigma\Phi\Psi
\coprod_{a}^{b}c\forall x\mid y
"abc"
a\ b
a?b@c#d\$e\&f/g
ABCDEFGHIJKLM
NOPQRSTUVWXYZ
abcdefghijklm
nopqrstuvwxyz
0123456789
\sum_{n=0}^{\infty}\frac{x^{n}}{n!}
\prod_{n=\frac{1}{2}}^{x^{2}}\left(n\right)
A_{1}^{\frac{a}{b}}B
x_{\frac{1}{2}}+x_{a_{b}}
x^{a^{b^{c^{d}}}}
\sum_{a}^{b}\sum_{c}^{d}x+\int_{\int_{0}^{1}x}^{1}x
\operatorname{floor}\left(\frac{x}{10}\right)\cdot10+\operatorname{mod}\left(x,10\right)
r=1+\sin\left(6\theta\right)
\frac{x^{2}}{4}+\frac{y^{2}}{9}=1
\left(\cos t,\sin t\right)
v_{0}t+\frac{1}{2}at^{2}
\frac{-b\pm\sqrt{b^{2}-4ac}}{2a}
y_{1}\sim mx_{1}+b
\operatorname{nCr}\left(5,2\right)\operatorname{total}\left(L\right)
\left[P.x\operatorname{for}P=L\right]
x=3\left\{0<y<5\right\}
f\left(\begin{bmatrix}a\\b\end{bmatrix}\right)
\frac{\begin{bmatrix}a&b\end{bmatrix}}{2}
\exp x\operatorname{and}y
\left(\frac{1}{2}\right)^{2}+\left|x\right|^{\left|x\right|}
\sqrt{x}^{2}+\frac{1}{2}^{2}+5^{2}+f^{2}+f_{1}
`.trim().split('\n');

// so that a mistake can't hide: formulas put together by chance, always the same ones
let seed = 12345;
const dice = n => { seed = (seed * 1103515245 + 12345) % 2147483648; return Math.floor(seed / 65536) % n; };
const pick = l => l[dice(l.length)];
const leaf = () => pick(['x', 'y', 'a', 'f', '1', '2', '34', '0.5', '12345', '\\pi ', '\\theta ', 'P.x', '+', '-', '=', ',', '\\cdot ', '\\le ', '!', "'", '\\sin ', '\\operatorname{mean}', '\\operatorname{for}', ':', '\\to ', 'e', '\\infty ', '\\%\\operatorname{of}', '...']);
const chance = deep => {
  let out = '';
  for (let k = 1 + dice(deep ? 3 : 5); k > 0; k--) {
    const r = () => dice(9) ? chance(deep + 1) : ' ', w = deep > 1 ? 0 : dice(22);
    out += w < 12 ? leaf() : w === 12 ? `\\frac{${r()}}{${r()}}` : w === 13 ? `\\sqrt{${r()}}` : w === 14 ? `x^{${r()}}` : w === 15 ? `x_{${r()}}` : w === 16 ? `x_{${r()}}^{${r()}}` : w === 17 ? `\\left(${r()}\\right)`
      : w === 18 ? pick([`\\left[${r()}\\right]`, `\\left\\{${r()}\\right\\}`, `\\left|${r()}\\right|`]) : w === 19 ? `\\sum_{${r()}}^{${r()}}` : w === 20 ? `\\int_{${r()}}^{${r()}}` : pick([`\\sqrt[${r()}]{${r()}}`, `\\begin{bmatrix}${r()}&${r()}\\\\${r()}&${r()}\\end{bmatrix}`]);
  }
  return out;
};

const own = process.argv[2]?.startsWith('@') ? fs.readFileSync(process.argv[2].slice(1), 'utf8').split('\n').filter(Boolean) : process.argv.slice(2);
const list = own.length ? own : [...some, ...Array.from({ length: 300 }, () => chance(0))];
const d = await start({ width: 1280, height: 1000, options: { keypad: false, expressions: true, settingsMenu: true, zoomButtons: true } });
const seen = await d.page.evaluate(async list => {
  Calc.setExpressions([{ id: '1', latex: 'x' }]);
  await new Promise(r => setTimeout(r, 300));
  const field = document.querySelector('.dcg-mq-editable-field'), m = field._mqMathFieldInstance;
  const f = x => Math.round(x * 1000) / 1000;
  return list.map(latex => {
    m.latex('');
    m.latex(latex);
    const root = field.querySelector('.dcg-mq-root-block'), R = root.getBoundingClientRect();
    // the list gives the field 8 above and below, where the formula itself has 2
    const left = R.left - root.scrollLeft, top = R.top + 6, y = { latex, letters: [], shapes: [], bars: [], slots: [], wide: 0, high: f(R.height - 12) };
    const at = b => [f(b.left - left), f(b.top - top), f(b.width), f(b.height)];
    const dim = n => { let o = 1; for (; n !== root; n = n.parentElement) o *= getComputedStyle(n).opacity; return o; };
    const walk = n => {
      if (n.nodeType === 3) {
        const cs = getComputedStyle(n.parentElement), size = parseFloat(cs.fontSize), times = cs.fontFamily.startsWith('"Times') || n.data === 'ϒ';
        let from = 0;
        for (const c of n.data) {
          const r = document.createRange();
          r.setStart(n, from); r.setEnd(n, from += c.length);
          const [x, t] = at(r.getBoundingClientRect());
          if (c.trim() && c !== '\u200b') y.letters.push([c, x, f(t + Math.round(size * (times ? 0.891 : 0.7842))), f(size), cs.fontStyle === 'italic' ? 1 : 0]);
        }
        return;
      }
      if (n.nodeType !== 1) return;
      const cs = getComputedStyle(n), has = c => n.classList.contains('dcg-mq-' + c);
      if (cs.display === 'none') return;
      const box = at(n.getBoundingClientRect());
      if (n.tagName === 'svg') {
        const p = n.parentElement, kind = p.classList.contains('dcg-mq-sqrt-prefix') ? 'root' : n.innerHTML.includes('L4.2 27') ? 'angle' : n.getAttribute('viewBox');
        y.shapes.push([kind, ...box, dim(n)]);
      } else if (n !== root) {
        if (cs.borderTopWidth !== '0px') y.bars.push([box[0], box[1], box[2]]);
        if (cs.borderBottomWidth === '1px') y.bars.push([box[0], f(box[1] + box[3] - 1), box[2]]);
        if (has('empty') && !has('quiet-delimiter')) y.slots.push(box);
      }
      if (n.parentElement === root) y.wide = Math.max(y.wide, f(box[0] + box[2] + parseFloat(cs.marginRight)));
      for (const c of n.childNodes) walk(c);
    };
    walk(root);
    return y;
  });
}, list);
await d.close();
if (own.length) console.log('[\n' + seen.map(s => JSON.stringify(s)).join(',\n') + '\n]');
else fs.writeFileSync(new URL('../tests/looks.json', import.meta.url), '[\n' + seen.map(s => JSON.stringify(s)).join(',\n') + '\n]\n');
if (!own.length) console.log(seen.length, 'formulas');
