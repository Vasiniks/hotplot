# Hidden functions of Desmos

60 functions that Desmos's graphing calculator calculates with, but its editor doesn't know. What that means: [language.md](language.md).

How the list was made (2026-12-27, API v1.13): Desmos's code has a table of its built-in functions. Each was called with fitting values in
the real calculator, and each name was typed into a line to see whether the editor knows it. In the list is what gave a value and was not known.
The functions of the geometry tool (`segmentGlider`, `circleCircleIntersection` ...) are missing: the graphing calculator refuses them.

These are undocumented: Desmos could change them. The idea and a longer list of names without tests:
[desmos_black_magic](https://github.com/the-can-of-soup/desmos_black_magic).

Take care with the counting: `argmin` and `argmax` count from 1 like Desmos's lists, `sortPerm`, `uniquePerm` and `elementsAt` from 0.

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
