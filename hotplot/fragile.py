"""Desmos's hidden functions ("fragile" ones): it calculates with them, but its editor doesn't know their names. They can't be typed there,
and a line that has one breaks when it is edited in Desmos. From Hotplot they are safe: the source is edited, not the graph.

This list was tried one by one in the graphing calculator (API v1.13, 2026-12-27): all of these give a value there. The many hidden
functions of the geometry tool (segments, circles, lines, angles) are refused by the graphing calculator and are not here.

name: (fewest values, most values or None, what it gives). None of the names is reserved: a definition of your own with the same name wins.
"""
FRAGILE = {
    # numbers
    "hypot": (2, 2, "sqrt(a^2 + b^2)"),
    "rtxsqpone": (1, 1, "sqrt(x^2 + 1)"),
    "rtxsqmone": (1, 1, "sqrt(x^2 - 1)"),
    "logbase": (2, 2, "logarithm of a to the base b"),
    "factorial": (1, 1, "x!"),
    "polyGamma": (2, 2, "derivative number n of the digamma function at x: polyGamma(n, x)"),
    # lists. Mind the counting: argmin, argmax and the quantile positions count from 1, sortPerm, uniquePerm and elementsAt from 0
    "argmin": (1, None, "position of the smallest value, counting from 1"),
    "argmax": (1, None, "position of the largest value, counting from 1"),
    "listMin": (1, None, "smallest value of a list"),
    "listMax": (1, None, "largest value of a list"),
    "sortPerm": (1, 1, "positions in sorted order, counting from 0"),
    "uniquePerm": (1, 1, "positions where a value stands for the first time, counting from 0"),
    "elementsAt": (2, 2, "the values of a list at positions counted from 0: elementsAt(list, sortPerm(list))"),
    "lowerQuantileIndex": (2, 2, "position of the value at or below a quantile"),
    "upperQuantileIndex": (2, 2, "position of the value at or above a quantile"),
    "quartileIndex": (2, 2, "position of a quartile, may lie between two values"),
    "lowerQuartileIndex": (2, 2, "position of the value at or below a quartile"),
    "upperQuartileIndex": (2, 2, "position of the value at or above a quartile"),
    # points
    "pointDot": (2, 2, "a.x b.x + a.y b.y"),
    "pointDet": (2, 2, "a.x b.y - a.y b.x"),
    "pointPerp": (1, 1, "the point turned by a quarter around (0, 0)"),
    "distanceThreeD": (2, 2, "distance of two 3D points"),
    "chooseNonIncidentPoint": (3, 3, "a point that is not on the line through the others"),
    # moving points and polygons: transformPolygon(rotation((0, 0), angle), shape)
    "rotation": (2, 2, "a turn around a point by an angle, for transformPoint and transformPolygon"),
    "dilation": (2, 2, "a stretch from a point by a factor, for transformPoint and transformPolygon"),
    "compose": (2, 2, "two of these, one after the other"),
    "inverse": (1, 1, "the opposite of one of these"),
    "transformPoint": (2, 2, "a point after a turn or stretch"),
    "transformPolygon": (2, 2, "a polygon after a turn or stretch"),
    # polygons
    "polygonGlider": (2, 2, "a point on the edge of a polygon: 0 to 1 is the first side, 1 to 2 the second"),
    "polygonEdgeByParameter": (2, 2, "the side of a polygon at that place"),
    "polygonInteriorUndirectedAngles": (1, 1, "the inner angles of a polygon"),
    "polygonInteriorDirectedAngles": (1, 1, "the same, with a direction"),
    "directedAngleMarker": (3, 3, "an angle mark: corner, start, size"),
    "scaleTangentPolygon": (2, 2, "a polygon's points times a number"),
    "addTangentPolygon": (2, 2, "two polygons' points added"),
    # chances. cdf: between two values; pdf: at a value; inv: the value at a chance
    "normalcdf": (2, 4, "from, to, mean = 0, deviation = 1"),
    "normalpdf": (1, 3, "at, mean = 0, deviation = 1"),
    "invNorm": (1, 1, "of the standard normal distribution"),
    "tcdf": (5, 5, "from, to, degrees of freedom, middle, scale"),
    "tpdf": (2, 2, "at, degrees of freedom"),
    "invT": (2, 2, "chance, degrees of freedom"),
    "binomcdf": (3, 4, "from, to, tries, chance = 0.5"),
    "binompdf": (2, 3, "at, tries, chance = 0.5"),
    "invBinom": (3, 3, "chance, tries, chance of one"),
    "poissoncdf": (3, 3, "from, to, mean"),
    "poissonpdf": (2, 2, "at, mean"),
    "invPoisson": (2, 2, "chance, mean"),
    "geocdf": (3, 3, "from, to, chance"),
    "geopdf": (2, 2, "at, chance"),
    "invGeo": (2, 2, "chance, chance of one"),
    "uniformcdf": (2, 4, "from, to, low = 0, high = 1"),
    "uniformpdf": (1, 3, "at, low = 0, high = 1"),
    "invUniform": (3, 3, "chance, low, high"),
    "chisqcdf": (3, 3, "from, to, degrees of freedom"),
    "chisqpdf": (2, 2, "at, degrees of freedom"),
    "invChisq": (2, 2, "chance, degrees of freedom"),
    "chisqIndependenceExpectedValues": (2, 2, "row totals, column totals"),
    # Desmos's own helpers
    "validateSampleCount": (1, 1, "the number, or an error if it can't be a count"),
    "numberToString": (1, 1, "a number as text"),
}
