"""What Desmos's own functions do, for the editor: name | template | what it is | example. Every example was run in Desmos (API v1.13);
VALUES has what it gave. A function without an example belongs to the geometry tool: the graphing calculator refuses it."""
TEXT = r"""
max | max(a, b) or max(list) | The largest of the values. | max(3, 8, 5)
min | min(a, b) or min(list) | The smallest of the values. | min(3, 8, 5)
sin | sin(angle) | Sine: how high a point on the unit circle is at this angle. Angles are in radians unless the graph says degrees. | sin(pi / 2)
cos | cos(angle) | Cosine: how far right a point on the unit circle is at this angle. | cos(pi)
tan | tan(angle) | Tangent: sin / cos, the slope of the line at this angle. | tan(pi / 4)
csc | csc(angle) | Cosecant: 1 / sin. | csc(pi / 2)
sec | sec(angle) | Secant: 1 / cos. | sec(pi)
cot | cot(angle) | Cotangent: cos / sin. | cot(pi / 4)
arcsin | arcsin(value) | The angle whose sine is this value, from -pi/2 to pi/2. | arcsin(1)
arccos | arccos(value) | The angle whose cosine is this value, from 0 to pi. | arccos(-1)
arctan | arctan(value) or arctan(y, x) | The angle whose tangent is this value. With two values: the direction of the point (x, y), all the way round. | arctan(1, -1)
arccsc | arccsc(value) | The angle whose cosecant is this value. | arccsc(1)
arcsec | arcsec(value) | The angle whose secant is this value. | arcsec(-1)
arccot | arccot(value) | The angle whose cotangent is this value. | arccot(1)
sinh | sinh(x) | Hyperbolic sine: (e^x - e^(-x)) / 2. | sinh(1)
cosh | cosh(x) | Hyperbolic cosine: (e^x + e^(-x)) / 2, the shape of a hanging chain. | cosh(0)
tanh | tanh(x) | Hyperbolic tangent: an S-curve from -1 to 1, often used to squash a value (neural networks). | tanh(1)
csch | csch(x) | 1 / sinh(x). | csch(1)
sech | sech(x) | 1 / cosh(x). | sech(0)
coth | coth(x) | 1 / tanh(x). | coth(1)
arcsinh | arcsinh(value) | The x whose sinh is this value. | arcsinh(0)
arccosh | arccosh(value) | The x whose cosh is this value. | arccosh(1)
arctanh | arctanh(value) | The x whose tanh is this value. | arctanh(0.5)
arccsch | arccsch(value) | The x whose csch is this value. | arccsch(1)
arcsech | arcsech(value) | The x whose sech is this value. | arcsech(1)
arccoth | arccoth(value) | The x whose coth is this value. | arccoth(2)
log | log(x) or log(x, base) | Logarithm to the base 10: 10 to which power gives x. Or to another base. | log(1000)
derivative | derivative(f, x) | The slope of the formula f along the name x, at the value x has. Of a function curve write curve'(3). | [derivative(k^2, k) for k = [1, 2, 3]]
ln | ln(x) | Natural logarithm: e to which power gives x. | ln(e^2)
exp | exp(x) | e to the power x. | exp(0)
floor | floor(x) | Rounds down to a whole number. | floor(2.7)
ceil | ceil(x) | Rounds up to a whole number. | ceil(2.1)
round | round(x) or round(x, digits) | Rounds to the nearest whole number, or to so many decimals. | round(3.14159, 2)
mod | mod(a, b) | What is left when a is divided by b. Good for things that repeat: mod(clock, 60). | mod(7, 3)
sign | sign(x) | -1 for a negative number, 0 for 0, 1 for a positive one. | sign(-4)
abs | abs(x) or abs(point) | The number without its sign; of a point, its distance from (0, 0). abs(P - Q) is the distance between two points. | abs(-4)
sqrt | sqrt(x) | Square root. | sqrt(16)
nthroot | nthroot(x, n) | The n-th root of x, of a negative one, too, when n is odd. | nthroot(-27, 3)
nCr | nCr(n, r) | In how many ways r things can be picked out of n, order not counting. | nCr(5, 2)
nPr | nPr(n, r) | In how many orders r things can be picked out of n. | nPr(5, 2)
lcm | lcm(a, b) | The smallest number that a and b both divide. | lcm(4, 6)
gcd | gcd(a, b) | The largest number that divides both. | gcd(12, 18)
join | join(list, more) | Puts lists and single values one after the other in one list. | join([1, 2], 3, [4, 5])
sort | sort(list) or sort(list, keys) | From small to large; with keys, in the order of the keys. | sort([5, 6, 7], [3, 1, 2])
shuffle | shuffle(list) or shuffle(list, seed) | The list in a random order. The same seed gives the same order. | shuffle([1...5], 1).length
unique | unique(list) | Every value once. | unique([1, 1, 2, 3, 3])
random | random() or random(count) or random(list) or random(list, count, seed) | A random number from 0 to 1, a list of them, or random picks out of a list. The same seed gives the same result. | random(3).length
total | total(list) | All values added up. | total([1, 2, 3])
length | length(list) | How many values the list has. | length([5, 6, 7])
count | count(list) | How many values the list has. | count([5, 6, 7])
mean | mean(list) | The average. | mean([1, 2, 6])
median | median(list) | The middle value when they are sorted. | median([1, 2, 6])
quantile | quantile(list, share) | The value below which this share (0 to 1) of the list lies. | quantile([1...5], 0.25)
quartile | quartile(list, number) | Quantile in quarters: 0 smallest, 1 lower quarter, 2 median, 3 upper quarter, 4 largest. | quartile([1...5], 2)
stdev | stdev(list) | Standard deviation of a sample: how far values are spread around their mean (divides by n - 1). | stdev([1, 2, 3])
stdevp | stdevp(list) | Standard deviation of a whole population (divides by n). | stdevp([1, 3])
var | var(list) | Variance of a sample: stdev^2. As a word in front of a name, `var` only tells the reader that the value changes. | 
varp | varp(list) | Variance of a whole population: stdevp^2. | varp([1, 3])
cov | cov(xs, ys) | Covariance of a sample: do two lists rise together? | cov([1, 2, 3], [2, 4, 6])
covp | covp(xs, ys) | Covariance of a whole population. | covp([1, 3], [2, 4])
mad | mad(list) | Mean absolute deviation: the average distance from the mean. | mad([1, 2, 3])
corr | corr(xs, ys) | Correlation: 1 when the lists rise together in a straight line, -1 when one falls, 0 when unrelated. | corr([1, 2, 3], [2, 4, 6])
spearman | spearman(xs, ys) | Correlation of the ranks: 1 when both lists have the same order. | spearman([1, 2, 3], [2, 4, 9])
stats | stats(list) | Smallest, lower quarter, median, upper quarter and largest value. Only on a line by itself; no formula can use it. | stats([1...5])
polygon | polygon(point, point, ...) or polygon(points) | A filled shape with these corners. | polygon((0, 0), (2, 0), (0, 2))
rgb | rgb(red, green, blue) | A colour from its parts, each 0 to 255. | rgb(255, 128, 0)
hsv | hsv(hue, saturation, value) | A colour from its hue (0 to 360: red, yellow, green, blue ...), saturation and brightness (0 to 1). | hsv(120, 1, 1)
okhsv | okhsv(hue, saturation, value) | Like hsv, but all hues look equally bright. | okhsv(120, 1, 1)
oklab | oklab(light, a, b) | A colour from lightness (0 to 1), green to red (a) and blue to yellow (b); even steps look even. | oklab(0.7, 0.1, 0.1)
oklch | oklch(light, chroma, hue) | A colour from lightness (0 to 1), strength (about 0 to 0.4) and hue (0 to 360). | oklch(0.7, 0.1, 40)
lab | lab(light, a, b) | A colour from CIE lightness (0 to 100), green to red (a) and blue to yellow (b). | 
distance | distance(P, Q) | How far two points are apart. | distance((0, 0), (3, 4))
midpoint | midpoint(P, Q) | The point halfway between two points. | midpoint((0, 0), (2, 4))
repeat | repeat(value, times) | A list with the value so many times. | repeat(7, 3)
normaldist | normaldist(mean, deviation) | The normal distribution (bell curve). By itself it draws the curve; pdf, cdf and inversecdf ask it. | cdf(normaldist(0, 1), -1, 1)
tdist | tdist(freedom) | Student's t distribution. | cdf(tdist(5), -1, 1)
poissondist | poissondist(mean) | How often something happens that happens `mean` times on average. | pdf(poissondist(3), 2)
binomialdist | binomialdist(tries, chance) | How many of so many tries succeed. | pdf(binomialdist(4, 0.5), 2)
uniformdist | uniformdist(from, to) | Every value between the two is equally likely. | cdf(uniformdist(0, 4), 0, 1)
chisqdist | chisqdist(freedom) | The chi-square distribution: how large a sum of so many squares of normal numbers is. | cdf(chisqdist(2), 0, 2)
geodist | geodist(chance) | How many tries it takes until one succeeds. | pdf(geodist(0.5), 2)
discretedist | discretedist(values) or discretedist(values, weights) | These values, each as likely as its weight says. | pdf(discretedist([1, 2], [3, 1]), 1)
ztest | ztest(list, deviation) or ztest(list, deviation, list, deviation) | Is the mean 0, or are two means equal, when the deviation is known? Ask it for .p, .score, .conf(0.95). | ztest([1, 2, 3], 1).p
ttest | ttest(list) or ttest(list, list) | The same when the deviation isn't known: Student's test. | ttest([1, 2, 3]).p
zproptest | zproptest(hits, tries) or zproptest(hits, tries, hits, tries) | Is a share one half, or are two shares equal? | zproptest(12, 20).p
chisqtest | chisqtest(list, list, ...) | Are the columns of a table of counts independent of its rows? | chisqtest([10, 20], [20, 10]).p
chisqgof | chisqgof(counts) or chisqgof(counts, expected) | Do counts fit what was expected (without it: all the same)? | chisqgof([10, 20, 30]).p
tscore | tscore(list) or tscore(list, value) | How many standard errors the mean is away from 0, or from the value. | tscore([1, 2, 3])
null | null(test, value) or test.null(value) | The same test against another value than its usual one: ttest(list).null(5). | ttest([1, 2, 3]).null(1).p
pleft | pleft(test) | The p-value of the one-sided question: is it less? (.p: of the two-sided one) | ttest([1, 2, 3]).pleft
pright | pright(test) | The p-value of the one-sided question: is it more? | ttest([1, 2, 3]).pright
score | score(test) | The score of a test: z, t or chi-square. | ttest([1, 2, 3]).score
dof | dof(test) | Its degrees of freedom. | ttest([1, 2, 3]).dof
stderr | stderr(test) | The standard error. | ttest([1, 2, 3]).stderr
estimate | estimate(test) | What it estimates: the mean, the share, the difference. | ttest([1, 2, 3]).estimate
conf | conf(test, level) | The confidence interval: 0.95 for 95 percent. .lower and .upper are its ends. | ttest([1, 2, 3]).conf(0.95).lower
lower | lower(interval) | Where a confidence interval starts. | ttest([1, 2, 3]).conf(0.95).lower
upper | upper(interval) | Where a confidence interval ends. | ttest([1, 2, 3]).conf(0.95).upper
det | det(matrix) | The determinant: 0 when the matrix has no inverse. The matrix must be square. | det([1, 2; 3, 4])
trace | trace(matrix) | The sum of the diagonal. The matrix must be square. | trace([1, 2; 3, 4])
rref | rref(matrix) | The matrix after Gaussian elimination (reduced row echelon form): solves linear equations. | rref([1, 2, 5; 3, 4, 6])
rank | rank(matrix) | How many of its rows are independent. | rank([1, 2; 2, 4])
transpose | transpose(matrix) | Rows become columns. Also matrix^T, where nothing is called T. | transpose([1, 2; 3, 4])
rows | rows(matrix) | The list of its rows, each a matrix. rows(matrix).length says how many. | rows([1, 2; 3, 4])
columns | columns(matrix) | The list of its columns, each a matrix. | columns([1, 2; 3, 4])
pdf | pdf(distribution, x) | How likely the value x is (for a curve: its height at x). | pdf(normaldist(0, 1), 0)
cdf | cdf(distribution, x) or cdf(distribution, a, b) | The chance of a value up to x, or between a and b. | cdf(normaldist(0, 1), 0)
inversecdf | inversecdf(distribution, share) | The value below which this share lies. | inversecdf(normaldist(0, 1), 0.5)
histogram | histogram(list) or histogram(list, width) | Bars that count the values, one bar for each step of this width. | histogram([1, 2, 2, 3])
dotplot | dotplot(list) or dotplot(list, width) | One dot for every value, stacked. | dotplot([1, 2, 2, 3])
boxplot | boxplot(list) | A box from the lower to the upper quarter, with the median and the ends. | boxplot([1...5])
segment | segment(P, Q) | The straight line from P to Q. | 
line | line(P, Q) | The endless line through P and Q. | 
ray | ray(P, Q) | The line that starts at P and goes through Q. | 
vector | vector(P, Q) | An arrow from P to Q. | 
circle | circle(center, radius) | A circle. In the graphing calculator write its equation: x^2 + y^2 = 4. | 
arc | arc(P, Q, R) | The arc of a circle through three points. | 
angle | angle(P, Q, R) | The angle at Q. | 
directedangle | directedangle(P, Q, R) | The angle at Q with its direction. | 
triangle | triangle(P, Q, R) | A triangle in space. In the graphing calculator use polygon. | 
sphere | sphere(center, radius) | A ball around a point in space. | 
center | center(circle) | The middle of a circle. | 
radius | radius(circle) | The radius of a circle. | 
area | area(shape) | The area of a polygon or circle. | 
perimeter | perimeter(shape) | The length around a shape. | 
vertices | vertices(polygon) | The corners as a list of points. | 
segments | segments(polygon) | The sides as a list. | 
dilate | dilate(shape, center, factor) | The shape made larger or smaller from a point. | 
rotate | rotate(shape, center, angle) | The shape turned around a point. | 
translate | translate(shape, vector) | The shape moved. | 
reflect | reflect(shape, line) | The shape mirrored at a line. | 
start | start(segment) | Where a segment, ray or vector starts. | 
end | end(segment) | Where a segment or vector ends. | 
unit | unit(vector) | The vector with length 1. | 
parallel | parallel(line, P) | The line through P in the same direction. | 
perpendicular | perpendicular(line, P) | The line through P that crosses at a right angle. | 
anglebisector | anglebisector(P, Q, R) | The line that halves the angle at Q. | 
glider | glider(object, place) | A point on an object: 0 to 1 from its start to its end. | 
angles | angles(polygon) | Its angles as a list. | 
directedangles | directedangles(polygon) | Its angles with their direction. | 
supplement | supplement(angle) | What is missing to half a turn. | 
intersection | intersection(a, b) | Where two objects meet. | 
coterminal | coterminal(angle) | The same direction as an angle from 0 to one full turn. | 
tone | tone(pitch) or tone(pitch, volume) | A sound of this many hertz, volume 0 to 1. Heard while it is on screen and sound is on. | tone(440, 0)
real | real(z) | The real part of a complex number. Only in complex mode. | 
imag | imag(z) | The imaginary part of a complex number. Only in complex mode. | 
conj | conj(z) | The complex number mirrored at the real axis. Only in complex mode. | 
arg | arg(z) | The angle of a complex number. Only in complex mode. | 
erf | erf(x) | The error function: the area under a bell curve, from -1 to 1. | erf(0)
"""
WORDS = r"""
if | if a > b then 1 else 0 | A choice. Without `else` there is no value (nothing is drawn).
then | if ... then ... else ... | What it is when the condition holds.
else | if ... then ... else ... | What it is when no condition holds.
in | if 3 in owned then 1 else 0 | Is this number in the list? Also `3 not in owned`. After `for k` it goes through the list: [k^2 for k = owned].
clamp | clamp(x, lowest, highest) | The value, but never below the lowest or above the highest. Desmos gets min(max(x, lowest), highest).
part | part button(text, place)\n    point spot = place\n        label: text | Something written once and used often: button("Buy", (0, 1)), or part buy = button("Buy", (0, 1)); then buy.spot is the point in it.
sequence | sequence pay\n    money -> money + 3\n    wait 350 ms\n    popup -> 0 | Things that happen one after the other. Its name starts it; pay.running, pay.stop, pay.step and pay.clock belong to it.
wait | wait 350 ms | In a sequence: goes on after this time (ms, or s for seconds).
for | [k^2 for k = [1...5]] | Does the same for every value of a list and gives the list of results.
with | a + b with a = 1, b = 2 | Gives names to values inside this formula only.
and | a > 1 and a < 5 | Both must hold.
or | a < 1 or a > 5 | One of them is enough.
not | not (a > 1) | The opposite.
sum | sum(k = 1, 10, k^2) | Adds up a formula for k from the first number to the last. Underneath: lower, upper, of.
product | product(k = 1, 5, k) | Multiplies a formula for k from the first number to the last.
integral | integral(t = 0, 1, t^2) | The area under a formula between the two ends.
ticker | ticker\n    period: 20\n    clock -> clock + dt | Runs its actions again and again.
folder | folder "Title" | Keeps things together; what is in it stands four spaces further in. A title alone does the same.
action | action buy\n    money -> money - 3 | Things that happen, all with the values from before.
quote | quote "Tap a shell" | A text of its own, seen in the list of Desmos. If it has several lines, it stands under the word.
match | match kind\n    1: ...\n    else: ... | Picks by the value of something.
dt | clock -> clock + dt | Milliseconds since the last run of the ticker.
index | click: chosen -> index | Which one of a drawn list was clicked, counting from 1.
width | width | How wide the graph is on the screen, in pixels.
height | height | How high the graph is on the screen, in pixels.
pi | pi | 3.14159..., half a turn in radians.
tau | tau | 2 * pi, a full turn in radians.
infinity | infinity | Larger than every number.
show | show: yes | Is it seen in the graph?
color | color: red | Its colour: a name, "#c74440", or a formula such as rgb(...).
slider | slider: 0 to 10 | Makes the value a slider with these ends.
step | step: 1 | The steps of the slider.
playing | playing: yes | The slider moves by itself as soon as the graph is opened.
reversed | reversed: yes | The slider moves from the high end to the low one.
loopMode | loopMode: "LOOP_FORWARD" | How a slider moves: "LOOP_FORWARD_REVERSE" (back and forth, as it does anyway), "LOOP_FORWARD", "PLAY_ONCE" or "PLAY_INDEFINITELY".
period | period: 20 | The ticker runs at most once in this many milliseconds. Under a slider: so many milliseconds from one end to the other, 4000 if nothing is said.
label | label: "${money} coins" | A text beside the point, with values in it.
click | click: money -> money + 1 | What a click on it does.
lineWidth | lineWidth: 2.5 | How thick the line is, in pixels.
lineOpacity | lineOpacity: 0.5 | How solid the line is: 0 not seen, 1 solid.
lineStyle | lineStyle: "DASHED" | "SOLID", "DASHED" or "DOTTED".
fillOpacity | fillOpacity: 0.4 | How solid the filling is: 0 not seen, 1 solid.
pointSize | pointSize: 9 | How large the points are, in pixels.
pointOpacity | pointOpacity: 0.5 | How solid the points are: 0 not seen, 1 solid.
parametricDomain | parametricDomain: 0 to 2 * pi | From where to where t goes in a curve like (cos(t), sin(t)). Without it from 0 to 1.
polarDomain | polarDomain: 0 to 6 * pi | From where to where theta goes in a curve like r = theta.
parametricDomain3Du | parametricDomain3Du: -1 to 1 | From where to where u goes in a surface like (u, v, u * v) (Desmos 3D).
parametricDomain3Dv | parametricDomain3Dv: -1 to 1 | From where to where v goes in a surface like (u, v, u * v) (Desmos 3D).
parametricDomain3Dr | parametricDomain3Dr: 1 to 2 | From where to where r goes in a surface like z = r (Desmos 3D).
parametricDomain3Dphi | parametricDomain3Dphi: 0 to pi | From where to where φ goes in a surface like ρ = φ (Desmos 3D).
clickDescription | clickDescription: "throws the ball" | What a screen reader says of something that can be clicked.
dragMode | dragMode: "XY" | How it can be dragged: "NONE", "X", "Y", "XY" or "AUTO". A point with a click is not dragged: Desmos would ignore the click.
"""


# The page for the manual: python -m hotplot.functions > plugin/skills/hotplot/manual/functions.md
SECTIONS = {
    "Numbers": "abs sign floor ceil round mod min max sqrt nthroot exp ln log derivative gcd lcm nCr nPr erf",
    "Angles": "sin cos tan arcsin arccos arctan",
    "Lists": "join sort shuffle unique repeat random length count total",
    "Statistics": "mean median quantile quartile stdev stdevp var varp mad cov covp corr spearman stats histogram dotplot boxplot",
    "Chances": "normaldist tdist poissondist binomialdist uniformdist chisqdist geodist discretedist pdf cdf inversecdf",
    "Tests": "ztest ttest zproptest chisqtest chisqgof null pleft pright score dof stderr estimate conf lower upper tscore",
    "Matrices": "det trace rref rank transpose rows columns",
    "Points, shapes, colors": "distance midpoint polygon rgb hsv okhsv oklch oklab lab",
    "Other": "unit tone real imag conj arg"}
PAGE = """# Functions

Made from `hotplot/functions.py`. Search this page for a word instead of reading all of it. All of these work on a list, too, value by value, and `list.total` is the same as `total(list)`, `bell.cdf(0, 1)` as `cdf(bell, 0, 1)`.

The words of the language itself (`sum`, `product`, `integral`, `clamp`, `if`, `for`, `in`) are in [language.md](language.md), and `index`, `dt` in [happen.md](happen.md).
`width` and `height` are the size of the graph on the screen, in pixels; `pi`, `tau`, `infinity` are numbers.
"""
MORE = """
## Without a surprise

As in mathematics: `csc` `sec` `cot` `arccsc` `arcsec` `arccot`, `sinh` `cosh` `tanh` `csch` `sech` `coth` `arcsinh` `arccosh` `arctanh` `arccsch` `arcsech` `arccoth`.

## Only in Desmos's geometry tool

The graphing calculator refuses these ([geometry.md](geometry.md)): """
HIDDEN = """

## Hidden functions

Desmos calculates with these, but its editor doesn't know them: a line with one breaks when it is edited inside Desmos. In Hotplot they are written like any other,
and a definition of your own with the same name wins. They are undocumented, so Desmos could change them. Each was tried in the graphing calculator (API v1.13, 2026-12-27).
**Counting:** `argmin` and `argmax` count from 1 like lists (of several equal values `argmin` gives the first and `argmax` the last, and 0 for an empty list), `sortPerm`, `uniquePerm` and `elementsAt` from 0.

| Function | Values | Gives |
|---|---|---|
"""


def page():
    """manual/functions.md"""
    from .fragile import FRAGILE
    cards, out = about(), [PAGE]
    for title, names in SECTIONS.items():
        out.append(f"\n## {title}\n\n")
        for n in names.split():
            c = cards[n]
            forms = ", ".join(f"`{f}`" for f in c["template"].split(" or "))
            example = f" `{c['example']}` is {c['value']}." if c.get("value") and not c["example"].endswith(".length") else ""
            out.append(f"- {forms}: {c['text']}{example}\n")
    refused = [n for n, c in cards.items() if c.get("geometry")]
    values = lambda a, b: f"{a}" if a == b else f"{a} or more" if b is None else f"{a} to {b}"  # noqa: E731
    return "".join([*out, MORE, " ".join(f"`{n}`" for n in refused if n not in ("sphere", "triangle")), ".\n\nOnly in Desmos 3D ([space.md](space.md)): `sphere` `triangle`, and `segment` `vector` there, too.", HIDDEN, *(f"| `{n}` | {values(a, b)} | {s} |\n" for n, (a, b, s) in FRAGILE.items())])


def rows(text):
    return [[x.strip() for x in r.split(" | ")] if r.count(" | ") > 1 else [x.strip() for x in r.split("|")] for r in text.strip().split("\n")]


def about():
    """{name: {"kind", "template", "text", "example", "value"}} of functions, hidden functions and the words of the language"""
    from .fragile import FRAGILE
    out = {n: {"kind": "word", "template": t.replace("\\n", "\n"), "text": s} for n, t, s in rows(WORDS)}
    out.update({n: {"kind": "hidden", "template": f"{n}({', '.join('abcdefgh'[:max(a, 1)])}{', ...' if b is None else ''})", "text": s[0].upper() + s[1:]}
                for n, (a, b, s) in FRAGILE.items()})
    for n, t, s, *e in rows(TEXT):
        out[n] = {"kind": "function", "template": t, "text": s, **({"example": e[0], "value": VALUES.get(n)} if e and e[0] else {"geometry": n not in ("var", "lab", "real", "imag", "conj", "arg", "unit")})}
    return out


VALUES = {
    "max": "8", "min": "3", "sin": "1", "cos": "-1", "tan": "1", "csc": "1", "sec": "-1", "cot": "1", "arcsin": "1.5708", "arccos": "3.14159",
    "arctan": "2.35619", "arccsc": "1.5708", "arcsec": "3.14159", "arccot": "0.785398", "sinh": "1.1752", "cosh": "1", "tanh": "0.761594", "csch":
    "0.850918", "sech": "1", "coth": "1.31304", "arcsinh": "0", "arccosh": "0", "arctanh": "0.549306", "log": "3", "ln": "2", "exp": "1", "floor":
    "2", "ceil": "3", "round": "3.14", "mod": "1", "sign": "-1", "abs": "4", "sqrt": "4", "nCr": "10", "nPr": "20", "lcm": "12", "gcd": "6", "join":
    "[1, 2, 3, 4, 5]", "sort": "[6, 7, 5]", "shuffle": "5", "unique": "[1, 2, 3]", "random": "3", "total": "6", "length": "3", "count": "3", "mean":
    "3", "median": "2", "quantile": "2", "quartile": "3", "stdev": "1", "stdevp": "1", "varp": "1", "cov": "2", "covp": "1", "mad": "0.666667",
    "corr": "1", "spearman": "1", "distance": "5", "midpoint": "(1, 2)", "repeat": "[7, 7, 7]", "erf": "0", "normaldist": "0.682689", "tdist":
    "0.636783", "poissondist": "0.224042", "binomialdist": "0.375", "uniformdist": "0.25", "pdf": "0.398942", "cdf": "0.5", "inversecdf": "0",
    "nthroot": "-3", "derivative": "[2, 4, 6]", "arccsch": "0.881374", "arcsech": "0", "arccoth": "0.549306", "chisqdist": "0.632121", "geodist": "0.25", "discretedist": "0.75",
    "ztest": "0.000532006", "ttest": "0.0741799", "zproptest": "0.371093", "chisqtest": "0.00982327", "chisqgof": "0.00673795", "tscore": "3.4641",
    "null": "0.225403", "pleft": "0.96291", "pright": "0.03709", "score": "3.4641", "dof": "2", "stderr": "0.57735", "estimate": "2",
    "conf": "-0.484138", "lower": "-0.484138", "upper": "4.48414", "det": "-2", "trace": "5", "rref": "[1, 0, -4; 0, 1, 4.5]", "rank": "1",
    "transpose": "[1, 3; 2, 4]", "rows": "[[1, 2;], [3, 4;]]", "columns": "[[1; 3], [2; 4]]"}

if __name__ == "__main__":
    import sys
    sys.stdout.buffer.write(page().encode("utf-8"))
