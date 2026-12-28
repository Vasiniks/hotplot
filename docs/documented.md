# What Desmos documents, and what of it is here

Made by `python compiler/tests/documented.py --write` from the list in `compiler/tests/documented.txt`: the calculator's own function menu (recorded from API v1.13), the API's documentation,
and what search results quote of the help pages (help.desmos.com itself refuses programs). Only what is missing or differs stands here.

- 232 formulas with 203 functions and notations: 220 have a form in the language that becomes the same formula, 12 have not.
- Imported and built again 232 are the same; 14 stay `latex "..."`.
- Without a place in the manual: 0. Without a hover card: 0. With an odd remark of `check`: 0.
- Values: Desmos and the engine agree on 219 (of these 31 are refused by both, for they belong to the geometry tool), differ on 0; 13 weren't compared: random ones, an action, and the four that only draw or stand alone.

## No form in the language

An import keeps these as `latex "..."`, so nothing is lost.

| In Desmos | Write |
|---|---|
| `\sin^{-1}\left(0.5\right)` | `arcsin(0.5)` |
| `\sin^{2}\left(0.5\right)` | `sin(0.5)^2` |
| `\left(a,a\right)\operatorname{for}1<a<3` | `(1 + 2 * t, 1 + 2 * t)` |
| `\left[\frac{d}{dx}x^{2}\operatorname{for}x=\left[3\right]\right]` | `fcn f(x) = x^2, then f'(3)` |
| `f''\left(3\right)` | `fcn slope(x) = f'(x), then slope'(3)` |
| `k\to 3` | `k -> 3, in an action` |
| `\left\{k>1\operatorname{and}k<5:1,0\right\}` | `if k > 1 and k < 5 then 1 else 0` |
| `\left\{k<1\operatorname{or}k>1:1,0\right\}` | `if k < 1 or k > 1 then 1 else 0` |
| `90\degree` | `90 * pi / 180` |
| `5!` | `product(n = 1, 5, n)` |
| `30\%\operatorname{of}50` | `0.3 * 50` |
| `3\times4` | `3 * 4` |
