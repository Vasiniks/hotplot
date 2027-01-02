# Functions

Made from `hotplot/functions.py`. Search this page for a word instead of reading all of it. All of these work on a list, too, value by value, and `list.total` is the same as `total(list)`, `bell.cdf(0, 1)` as `cdf(bell, 0, 1)`.

The words of the language itself (`sum`, `product`, `integral`, `clamp`, `if`, `for`, `in`) are in [language.md](language.md), and `index`, `dt` in [happen.md](happen.md).
`width` and `height` are the size of the graph on the screen, in pixels; `pi`, `tau`, `infinity` are numbers.

## Numbers

- `abs(x)`, `abs(point)`: The number without its sign; of a point, its distance from (0, 0). abs(P - Q) is the distance between two points. `abs(-4)` is 4.
- `sign(x)`: -1 for a negative number, 0 for 0, 1 for a positive one. `sign(-4)` is -1.
- `floor(x)`: Rounds down to a whole number. `floor(2.7)` is 2.
- `ceil(x)`: Rounds up to a whole number. `ceil(2.1)` is 3.
- `round(x)`, `round(x, digits)`: Rounds to the nearest whole number, or to so many decimals. `round(3.14159, 2)` is 3.14.
- `mod(a, b)`: What is left when a is divided by b. Good for things that repeat: mod(clock, 60). `mod(7, 3)` is 1.
- `min(a, b)`, `min(list)`: The smallest of the values. `min(3, 8, 5)` is 3.
- `max(a, b)`, `max(list)`: The largest of the values. `max(3, 8, 5)` is 8.
- `sqrt(x)`: Square root. `sqrt(16)` is 4.
- `nthroot(x, n)`: The n-th root of x, of a negative one, too, when n is odd. `nthroot(-27, 3)` is -3.
- `exp(x)`: e to the power x. `exp(0)` is 1.
- `ln(x)`: Natural logarithm: e to which power gives x. `ln(e^2)` is 2.
- `log(x)`, `log(x, base)`: Logarithm to the base 10: 10 to which power gives x. Or to another base. `log(1000)` is 3.
- `derivative(f, x)`: The slope of the formula f along the name x, at the value x has. Of a function curve write curve'(3). `[derivative(k^2, k) for k = [1, 2, 3]]` is [2, 4, 6].
- `gcd(a, b)`: The largest number that divides both. `gcd(12, 18)` is 6.
- `lcm(a, b)`: The smallest number that a and b both divide. `lcm(4, 6)` is 12.
- `nCr(n, r)`: In how many ways r things can be picked out of n, order not counting. `nCr(5, 2)` is 10.
- `nPr(n, r)`: In how many orders r things can be picked out of n. `nPr(5, 2)` is 20.
- `erf(x)`: The error function: the area under a bell curve, from -1 to 1. `erf(0)` is 0.

## Angles

- `sin(angle)`: Sine: how high a point on the unit circle is at this angle. Angles are in radians unless the graph says degrees. `sin(pi / 2)` is 1.
- `cos(angle)`: Cosine: how far right a point on the unit circle is at this angle. `cos(pi)` is -1.
- `tan(angle)`: Tangent: sin / cos, the slope of the line at this angle. `tan(pi / 4)` is 1.
- `arcsin(value)`: The angle whose sine is this value, from -pi/2 to pi/2. `arcsin(1)` is 1.5708.
- `arccos(value)`: The angle whose cosine is this value, from 0 to pi. `arccos(-1)` is 3.14159.
- `arctan(value)`, `arctan(y, x)`: The angle whose tangent is this value. With two values: the direction of the point (x, y), all the way round. `arctan(1, -1)` is 2.35619.

## Lists

- `join(list, more)`: Puts lists and single values one after the other in one list. `join([1, 2], 3, [4, 5])` is [1, 2, 3, 4, 5].
- `sort(list)`, `sort(list, keys)`: From small to large; with keys, in the order of the keys. `sort([5, 6, 7], [3, 1, 2])` is [6, 7, 5].
- `shuffle(list)`, `shuffle(list, seed)`: The list in a random order. The same seed gives the same order.
- `unique(list)`: Every value once. `unique([1, 1, 2, 3, 3])` is [1, 2, 3].
- `repeat(value, times)`: A list with the value so many times. `repeat(7, 3)` is [7, 7, 7].
- `random()`, `random(count)`, `random(list)`, `random(list, count, seed)`: A random number from 0 to 1, a list of them, or random picks out of a list. The same seed gives the same result.
- `length(list)`: How many values the list has. `length([5, 6, 7])` is 3.
- `count(list)`: How many values the list has. `count([5, 6, 7])` is 3.
- `total(list)`: All values added up. `total([1, 2, 3])` is 6.

## Statistics

- `mean(list)`: The average. `mean([1, 2, 6])` is 3.
- `median(list)`: The middle value when they are sorted. `median([1, 2, 6])` is 2.
- `quantile(list, share)`: The value below which this share (0 to 1) of the list lies. `quantile([1...5], 0.25)` is 2.
- `quartile(list, number)`: Quantile in quarters: 0 smallest, 1 lower quarter, 2 median, 3 upper quarter, 4 largest. `quartile([1...5], 2)` is 3.
- `stdev(list)`: Standard deviation of a sample: how far values are spread around their mean (divides by n - 1). `stdev([1, 2, 3])` is 1.
- `stdevp(list)`: Standard deviation of a whole population (divides by n). `stdevp([1, 3])` is 1.
- `var(list)`: Variance of a sample: stdev^2. As a word in front of a name, `var` only tells the reader that the value changes.
- `varp(list)`: Variance of a whole population: stdevp^2. `varp([1, 3])` is 1.
- `mad(list)`: Mean absolute deviation: the average distance from the mean. `mad([1, 2, 3])` is 0.666667.
- `cov(xs, ys)`: Covariance of a sample: do two lists rise together? `cov([1, 2, 3], [2, 4, 6])` is 2.
- `covp(xs, ys)`: Covariance of a whole population. `covp([1, 3], [2, 4])` is 1.
- `corr(xs, ys)`: Correlation: 1 when the lists rise together in a straight line, -1 when one falls, 0 when unrelated. `corr([1, 2, 3], [2, 4, 6])` is 1.
- `spearman(xs, ys)`: Correlation of the ranks: 1 when both lists have the same order. `spearman([1, 2, 3], [2, 4, 9])` is 1.
- `stats(list)`: Smallest, lower quarter, median, upper quarter and largest value. Only on a line by itself; no formula can use it.
- `histogram(list)`, `histogram(list, width)`: Bars that count the values, one bar for each step of this width.
- `dotplot(list)`, `dotplot(list, width)`: One dot for every value, stacked.
- `boxplot(list)`: A box from the lower to the upper quarter, with the median and the ends.

## Chances

- `normaldist(mean, deviation)`: The normal distribution (bell curve). By itself it draws the curve; pdf, cdf and inversecdf ask it. `cdf(normaldist(0, 1), -1, 1)` is 0.682689.
- `tdist(freedom)`: Student's t distribution. `cdf(tdist(5), -1, 1)` is 0.636783.
- `poissondist(mean)`: How often something happens that happens `mean` times on average. `pdf(poissondist(3), 2)` is 0.224042.
- `binomialdist(tries, chance)`: How many of so many tries succeed. `pdf(binomialdist(4, 0.5), 2)` is 0.375.
- `uniformdist(from, to)`: Every value between the two is equally likely. `cdf(uniformdist(0, 4), 0, 1)` is 0.25.
- `chisqdist(freedom)`: The chi-square distribution: how large a sum of so many squares of normal numbers is. `cdf(chisqdist(2), 0, 2)` is 0.632121.
- `geodist(chance)`: How many tries it takes until one succeeds. `pdf(geodist(0.5), 2)` is 0.25.
- `discretedist(values)`, `discretedist(values, weights)`: These values, each as likely as its weight says. `pdf(discretedist([1, 2], [3, 1]), 1)` is 0.75.
- `pdf(distribution, x)`: How likely the value x is (for a curve: its height at x). `pdf(normaldist(0, 1), 0)` is 0.398942.
- `cdf(distribution, x)`, `cdf(distribution, a, b)`: The chance of a value up to x, or between a and b. `cdf(normaldist(0, 1), 0)` is 0.5.
- `inversecdf(distribution, share)`: The value below which this share lies. `inversecdf(normaldist(0, 1), 0.5)` is 0.

## Tests

- `ztest(list, deviation)`, `ztest(list, deviation, list, deviation)`: Is the mean 0, or are two means equal, when the deviation is known? Ask it for .p, .score, .conf(0.95). `ztest([1, 2, 3], 1).p` is 0.000532006.
- `ttest(list)`, `ttest(list, list)`: The same when the deviation isn't known: Student's test. `ttest([1, 2, 3]).p` is 0.0741799.
- `zproptest(hits, tries)`, `zproptest(hits, tries, hits, tries)`: Is a share one half, or are two shares equal? `zproptest(12, 20).p` is 0.371093.
- `chisqtest(list, list, ...)`: Are the columns of a table of counts independent of its rows? `chisqtest([10, 20], [20, 10]).p` is 0.00982327.
- `chisqgof(counts)`, `chisqgof(counts, expected)`: Do counts fit what was expected (without it: all the same)? `chisqgof([10, 20, 30]).p` is 0.00673795.
- `null(test, value)`, `test.null(value)`: The same test against another value than its usual one: ttest(list).null(5). `ttest([1, 2, 3]).null(1).p` is 0.225403.
- `pleft(test)`: The p-value of the one-sided question: is it less? (.p: of the two-sided one) `ttest([1, 2, 3]).pleft` is 0.96291.
- `pright(test)`: The p-value of the one-sided question: is it more? `ttest([1, 2, 3]).pright` is 0.03709.
- `score(test)`: The score of a test: z, t or chi-square. `ttest([1, 2, 3]).score` is 3.4641.
- `dof(test)`: Its degrees of freedom. `ttest([1, 2, 3]).dof` is 2.
- `stderr(test)`: The standard error. `ttest([1, 2, 3]).stderr` is 0.57735.
- `estimate(test)`: What it estimates: the mean, the share, the difference. `ttest([1, 2, 3]).estimate` is 2.
- `conf(test, level)`: The confidence interval: 0.95 for 95 percent. .lower and .upper are its ends. `ttest([1, 2, 3]).conf(0.95).lower` is -0.484138.
- `lower(interval)`: Where a confidence interval starts. `ttest([1, 2, 3]).conf(0.95).lower` is -0.484138.
- `upper(interval)`: Where a confidence interval ends. `ttest([1, 2, 3]).conf(0.95).upper` is 4.48414.
- `tscore(list)`, `tscore(list, value)`: How many standard errors the mean is away from 0, or from the value. `tscore([1, 2, 3])` is 3.4641.

## Matrices

- `det(matrix)`: The determinant: 0 when the matrix has no inverse. The matrix must be square. `det([1, 2; 3, 4])` is -2.
- `trace(matrix)`: The sum of the diagonal. The matrix must be square. `trace([1, 2; 3, 4])` is 5.
- `rref(matrix)`: The matrix after Gaussian elimination (reduced row echelon form): solves linear equations. `rref([1, 2, 5; 3, 4, 6])` is [1, 0, -4; 0, 1, 4.5].
- `rank(matrix)`: How many of its rows are independent. `rank([1, 2; 2, 4])` is 1.
- `transpose(matrix)`: Rows become columns. Also matrix^T, where nothing is called T. `transpose([1, 2; 3, 4])` is [1, 3; 2, 4].
- `rows(matrix)`: The list of its rows, each a matrix. rows(matrix).length says how many. `rows([1, 2; 3, 4])` is [[1, 2;], [3, 4;]].
- `columns(matrix)`: The list of its columns, each a matrix. `columns([1, 2; 3, 4])` is [[1; 3], [2; 4]].

## Points, shapes, colors

- `distance(P, Q)`: How far two points are apart. `distance((0, 0), (3, 4))` is 5.
- `midpoint(P, Q)`: The point halfway between two points. `midpoint((0, 0), (2, 4))` is (1, 2).
- `polygon(point, point, ...)`, `polygon(points)`: A filled shape with these corners.
- `rgb(red, green, blue)`: A colour from its parts, each 0 to 255.
- `hsv(hue, saturation, value)`: A colour from its hue (0 to 360: red, yellow, green, blue ...), saturation and brightness (0 to 1).
- `okhsv(hue, saturation, value)`: Like hsv, but all hues look equally bright.
- `oklch(light, chroma, hue)`: A colour from lightness (0 to 1), strength (about 0 to 0.4) and hue (0 to 360).
- `oklab(light, a, b)`: A colour from lightness (0 to 1), green to red (a) and blue to yellow (b); even steps look even.
- `lab(light, a, b)`: A colour from CIE lightness (0 to 100), green to red (a) and blue to yellow (b).

## Other

- `unit(vector)`: The vector with length 1.
- `tone(pitch)`, `tone(pitch, volume)`: A sound of this many hertz, volume 0 to 1. Heard while it is on screen and sound is on.
- `real(z)`: The real part of a complex number. Only in complex mode.
- `imag(z)`: The imaginary part of a complex number. Only in complex mode.
- `conj(z)`: The complex number mirrored at the real axis. Only in complex mode.
- `arg(z)`: The angle of a complex number. Only in complex mode.

## Without a surprise

As in mathematics: `csc` `sec` `cot` `arccsc` `arcsec` `arccot`, `sinh` `cosh` `tanh` `csch` `sech` `coth` `arcsinh` `arccosh` `arctanh` `arccsch` `arcsech` `arccoth`.

## Only in Desmos's geometry tool

The graphing calculator refuses these ([geometry.md](geometry.md)): `segment` `line` `ray` `vector` `circle` `arc` `angle` `directedangle` `center` `radius` `area` `perimeter` `vertices` `segments` `dilate` `rotate` `translate` `reflect` `start` `end` `parallel` `perpendicular` `anglebisector` `glider` `angles` `directedangles` `supplement` `intersection` `coterminal`.

Only in Desmos 3D ([space.md](space.md)): `sphere` `triangle`, and `segment` `vector` there, too.

## Hidden functions

Desmos calculates with these, but its editor doesn't know them: a line with one breaks when it is edited inside Desmos. In Hotplot they are written like any other,
and a definition of your own with the same name wins. They are undocumented, so Desmos could change them. Each was tried in the graphing calculator (API v1.13, 2026-12-27).
**Counting:** `argmin` and `argmax` count from 1 like lists (of several equal values `argmin` gives the first and `argmax` the last, and 0 for an empty list), `sortPerm`, `uniquePerm` and `elementsAt` from 0.

| Function | Values | Gives |
|---|---|---|
| `hypot` | 2 | sqrt(a^2 + b^2) |
| `rtxsqpone` | 1 | sqrt(x^2 + 1) |
| `rtxsqmone` | 1 | sqrt(x^2 - 1) |
| `logbase` | 2 | logarithm of a to the base b |
| `factorial` | 1 | x! |
| `polyGamma` | 2 | derivative number n of the digamma function at x: polyGamma(n, x) |
| `argmin` | 1 or more | position of the smallest value, counting from 1 |
| `argmax` | 1 or more | position of the largest value, counting from 1 |
| `listMin` | 1 or more | smallest value of a list |
| `listMax` | 1 or more | largest value of a list |
| `sortPerm` | 1 | positions in sorted order, counting from 0 |
| `uniquePerm` | 1 | positions where a value stands for the first time, counting from 0 |
| `elementsAt` | 2 | the values of a list at positions counted from 0: elementsAt(list, sortPerm(list)) |
| `lowerQuantileIndex` | 2 | position of the value at or below a quantile |
| `upperQuantileIndex` | 2 | position of the value at or above a quantile |
| `quartileIndex` | 2 | position of a quartile, may lie between two values |
| `lowerQuartileIndex` | 2 | position of the value at or below a quartile |
| `upperQuartileIndex` | 2 | position of the value at or above a quartile |
| `pointDot` | 2 | a.x b.x + a.y b.y |
| `pointDet` | 2 | a.x b.y - a.y b.x |
| `pointPerp` | 1 | the point turned by a quarter around (0, 0) |
| `distanceThreeD` | 2 | distance of two 3D points |
| `chooseNonIncidentPoint` | 3 | a point that is not on the line through the others |
| `rotation` | 2 | a turn around a point by an angle, for transformPoint and transformPolygon |
| `dilation` | 2 | a stretch from a point by a factor, for transformPoint and transformPolygon |
| `compose` | 2 | two of these, one after the other |
| `inverse` | 1 | the opposite of one of these |
| `transformPoint` | 2 | a point after a turn or stretch |
| `transformPolygon` | 2 | a polygon after a turn or stretch |
| `polygonGlider` | 2 | a point on the edge of a polygon: 0 to 1 is the first side, 1 to 2 the second |
| `polygonEdgeByParameter` | 2 | the side of a polygon at that place |
| `polygonInteriorUndirectedAngles` | 1 | the inner angles of a polygon |
| `polygonInteriorDirectedAngles` | 1 | the same, with a direction |
| `directedAngleMarker` | 3 | an angle mark: corner, start, size |
| `scaleTangentPolygon` | 2 | a polygon's points times a number |
| `addTangentPolygon` | 2 | two polygons' points added |
| `normalcdf` | 2 to 4 | from, to, mean = 0, deviation = 1 |
| `normalpdf` | 1 to 3 | at, mean = 0, deviation = 1 |
| `invNorm` | 1 | of the standard normal distribution |
| `tcdf` | 5 | from, to, degrees of freedom, middle, scale |
| `tpdf` | 2 | at, degrees of freedom |
| `invT` | 2 | chance, degrees of freedom |
| `binomcdf` | 3 to 4 | from, to, tries, chance = 0.5 |
| `binompdf` | 2 to 3 | at, tries, chance = 0.5 |
| `invBinom` | 3 | chance, tries, chance of one |
| `poissoncdf` | 3 | from, to, mean |
| `poissonpdf` | 2 | at, mean |
| `invPoisson` | 2 | chance, mean |
| `geocdf` | 3 | from, to, chance |
| `geopdf` | 2 | at, chance |
| `invGeo` | 2 | chance, chance of one |
| `uniformcdf` | 2 to 4 | from, to, low = 0, high = 1 |
| `uniformpdf` | 1 to 3 | at, low = 0, high = 1 |
| `invUniform` | 3 | chance, low, high |
| `chisqcdf` | 3 | from, to, degrees of freedom |
| `chisqpdf` | 2 | at, degrees of freedom |
| `invChisq` | 2 | chance, degrees of freedom |
| `chisqIndependenceExpectedValues` | 2 | row totals, column totals |
| `validateSampleCount` | 1 | the number, or an error if it can't be a count |
| `numberToString` | 1 | a number as text |
