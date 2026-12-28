// How Desmos's field answers to keys: writes tests/keys.json. Run: node keys.mjs   (or: node keys.mjs @file, node keys.mjs 'x^2 :: <Left>1' to print some)
// A line is `what is there :: keys`, or only keys. <Left> is a named key, <Shift-Left> one with another held; «...» is pasted.
// After every key: the LaTeX, and the tree with the cursor: ▌ where it is, ▐ the other end of what is chosen, ° outside a bracket that isn't typed yet,
// #2[a&b] a matrix of two columns. A key that leaves the field ends the line with where it went to.
import { start } from './desmos.mjs';
import { helpers } from './field.mjs';
import fs from 'fs';

const some = String.raw`
y=x^2+1
x^2<Right>+1/2<Right>
sqrtx<Right>+1
(1,2
(1,2)+3
sin(x)/2
sinx/2
abc/def
a1b2
a12<Right>3
a_bc<Right>d
a^b_c
1/<Left>2
{x>0:1,x<0:2}
|x|+|y
[1...10]
mean(L)
a->a+1
a<=b>=c
x!=2
pitheta
sum1<Up>3<Right>n
int0<Up>1<Right>x
nthroot3<Right>8
cbrt8
percent
5%of
5%
polygon(1
for with
a b
x'
x~y
a*b
a**b
a^23+1
a^-1
a^+
a^=
x^2=
x^2y+
^2
_2
x+^2
x+_2
(^
x,^2
x^2^3
x^2<Right>^3
x_2<Right>^3
x_2<Right>_3
x^2<Right>_3
x^2_3
x_a^2
x_a<Right>^2_3
2_3
2^3
)
a)
a+b)
(a)b)
a]
a}
a|
a||
|a|b|
||
a(b]
[a)
{a]
(a|b)
(a|b|c)
|(a|
a+b :: <Home>(
a+b :: <Home>(<Right><Right>)
a+b :: <Left>)
a+b :: <Left>(
a+b :: <Left>(<End>)
\left(a+b\right)c :: <Home><Right><Right>)
\left(a+b\right)c :: <Home><Right><Right>(
\left(a+b\right)c :: <Home><Right><Right><Right><Right><Backspace>
\left(a+b\right)c :: <Left><Backspace>
\left(a+b\right)c :: <Left><Backspace>)
\left(a+b\right)c :: <Left><Backspace><Backspace><Backspace><Backspace><Backspace>
\left(a+b\right)c :: <Home><Right><Backspace>
\left(a+b\right)c :: <Home><Right><Backspace><Backspace>
\left(a+b\right)c :: <Home><Right><Backspace>(
\left(a+b\right)c :: <Home><Del>
\left(a+b\right)c :: <Home><Del><Del>
\left(a+b\right)c :: <Left><Left><Del>
(<Backspace>
(a<Backspace><Backspace>
(a<Home><Del>
\frac{a}{b}c :: <Left><Backspace>
\frac{a}{b}c :: <Left><Backspace><Backspace>
\frac{a}{b}c :: <Left><Backspace><Backspace><Backspace>
\frac{a}{b}c :: <Left><Backspace><Backspace><Backspace><Backspace>
\frac{ab}{cd}e :: <Home><Right><Backspace>
\frac{ab}{cd}e :: <Home><Right><Backspace><Backspace>
\frac{ab}{cd}e :: <Home><Del>
\frac{ab}{cd}e :: <Home><Del><Del><Del><Del>
\frac{ab}{cd}e :: <Left><Left><Left><Left><Backspace>
\frac{ab}{cd}e :: <Left><Left><Del>
\sqrt{ab}c :: <Left><Backspace>
\sqrt{ab}c :: <Left><Backspace><Backspace><Backspace><Backspace>
\sqrt{ab}c :: <Home><Right><Backspace>
\sqrt{ab}c :: <Home><Del>
\sqrt[3]{ab}c :: <Left><Backspace><Backspace><Backspace><Backspace><Backspace>
\sqrt[3]{ab}c :: <Home><Right><Backspace>
\sqrt[3]{ab}c :: <Home><Right><Right><Backspace>
\sqrt[3]{ab}c :: <Home><Right><Right><Right><Backspace>
x^{ab}c :: <Left><Backspace>
x^{ab}c :: <Left><Backspace><Backspace><Backspace><Backspace>
x^{ab}c :: <Home><Right><Right><Backspace>
x^{ab}c :: <Home><Right><Del>
x^{ab}c :: <Home><Del>
x_{ab}^{cd}e :: <Left><Backspace>
x_{ab}^{cd}e :: <Left><Backspace><Backspace><Backspace><Backspace><Backspace><Backspace>
x_{ab}^{cd}e :: <Home><Right><Right><Backspace>
x_{ab}^{cd}e :: <Home><Right><Right><Right><Right><Right><Right>
x_{ab}^{cd}e :: <Left><Left><Down>
x_{ab}^{cd}e :: <Left><Left><Down><Backspace><Backspace><Backspace>
\sum_{n=1}^{3}n :: <Left><Backspace>
\sum_{n=1}^{3}n :: <Left><Backspace><Backspace><Backspace>
\sum_{n=1}^{3}n :: <Home><Right><Backspace>
\sum_{n=1}^{3}n :: <Home><Right><Right><Right><Right><Right><Right><Right>
\sum_{n=1}^{3}n :: <Left><Left><Left><Left><Left><Left><Left><Left><Left>
\sum_{n=1}^{3}n :: <Home><Del>
\int_{1}^{3}n :: <Left><Backspace><Backspace><Backspace><Backspace>
\int_{1}^{3}n :: <Home><Right><Right><Right><Right><Right><Right>
/
/2
a+b/c
a*b/c
a=b/c
a,b/c
a:b/c
a b/c
a!/c
a'/c
5%/2
a->b/c
2sin x/c
\sin x :: /
a\operatorname{for}b :: /
2.5/c
1...5/c
x^2/c
x^2<Right>/c
x_2/c
2(a+b)/c
f(x)g(x)/c
|x|/c
a[1]/c
{x>0}/c
a+b :: <Left>/
a+b :: <Left><Left>/
ab :: <Left>/
\frac{a}{b} :: /
2\frac{a}{b} :: /
\sqrt{x} :: 2/
\sum_{n=1}^{3} :: /
\sum_{n=1}^{3}n :: /
\left(1,2\right).x :: /
a.b/c
\theta\pi :: /
a~b/c
a<b/c
-b/c
a-b/c
a--b/c
\infty :: /
a\ne b :: /
a^-2/3
1/2+3
1/2<Right>+3
1/x^2
1/x^2<Right><Right>+
12/34/56
<Del>
a<Del>
<Backspace>
ab<Ctrl-Backspace>
ab+cd<Ctrl-Backspace>
sin(x)+ab<Ctrl-Backspace><Ctrl-Backspace>
ab :: <Home><Ctrl-Del>
ab+cd :: <Home><Ctrl-Del>
\frac{ab}{cd} :: <Left><Left><Ctrl-Backspace>
ab :: <Home><Shift-Del>
ab :: <Shift-Backspace>
ab+cd :: <Ctrl-Left>
ab+cd :: <Home><Ctrl-Right><Ctrl-Right>
\frac{ab}{cd}e :: <Left><Left><Home><Home>
\frac{ab}{cd}e :: <Left><Left><End><End>
\frac{ab}{cd}e :: <Left><Left><Ctrl-Home>
\frac{ab}{cd}e :: <Home><Right><Ctrl-End>
\frac{ab}{cd}e :: <Home><Right><Down>
\frac{ab}{cd}e :: <Home><Right><Right><Down><Up>
\frac{ab}{cd}e :: <Home><Right><Right><Right><Down>
\frac{ab}{cd}e :: <Home><Down>
\frac{ab}{cd}e :: <Home><Up>
\frac{ab}{cd}e :: <Left><Down>
\frac{ab}{cd}e :: <Left><Up>
\frac{ab}{cd}e :: <Down>
x^{2}y :: <Left><Up>
x^{2}y :: <Left><Down>
x^{2}y :: <Left><Down>1<Up>
x^{2}y :: <Home><Right><Up>
x^{2}y :: <Home><Right><Down>
x_{2}y :: <Left><Up>
x_{2}y :: <Left><Left><Up>
x_{2}^{3}y :: <Left><Up>
x_{2}^{3}y :: <Left><Down>
x_{2}y :: <Left><Down>
xy :: <Left><Up>
\sum_{n=1}^{3}n :: <Left><Down>
\sum_{n=1}^{3}n :: <Left><Up>
\sum_{n=1}^{3}n :: <Home><Up>
\sum_{n=1}^{3}n :: <Home><Down>
\sum_{n=1}^{3}n :: <Home><Down><Right><Right><Right><Right><Right>
\sum_{n=1}^{3}n :: <Home><Down><Right><Left><Left><Up><Left><Up>
\sqrt[3]{x}y :: <Left><Up>
\sqrt[3]{x}y :: <Left><Left><Up>
\sqrt[3]{x}y :: <Home><Right><Down>
\sqrt[3]{x}y :: <Left><Down>
\sqrt[3]{x}y :: <Home><Down>
\frac{\frac{a}{b}}{c} :: <Home><Right><Right><Down><Down><Up><Up>
\frac{\frac{a}{b}}{c} :: <Home><Right><Right><Up>
\frac{x^{2}}{c} :: <Home><Right><Right><Right><Down><Up>
\frac{abcdef}{g} :: <Left><Left><Up>
\frac{abcdef}{g} :: <Left><Left><Left><Up>
\frac{abcdef}{gh} :: <Left><Left><Up><Down>
x_a b
x^2 b
x^a b
(a b
1/2 3
sqrt4 5
sum n
  
a,b c
api
xpi
sinpi
spi
pisin
xsqrt
ssqrt2
asum
psum
alphabeta
arctan
arcsinh
sinx
xsinx
asinb
exp
expx
minmax
fora
length
L.length
lengthy
sin2
sin12
sinh2
a.2
x.y1
f1
f(x)1
)1
2a1
pi1
theta1
theta12
infty1
infinity
alpha_1
a'1
a!1
e1
d1
i1
dx1
x1<Backspace>
x12<Backspace>
x12<Backspace><Backspace><Backspace>
x_ab<Right><Backspace>
x_ab<Right>1
x_a<Right>1
x_1a<Right>2
x_1<Right><Backspace>
x^1<Right>2
x^1<Right><Backspace>
x^1<Right>_2<Right>3
x1^2<Right>3
x1y
x1+
x1.5
x1..
x_1.5
mean1
mean(1
total1
log2
log_2
log_2<Right>8
log2(
ln2
nthroot
frac
fracab
matrix
cross
xcrossy
degrees
tau
phi
rho
int
integral
prod
sumn
sum<Backspace>
sum<Left>x
abc<Left><Left>pi
s<Left>q<Right>
sqt<Left>r<Right>
sqr :: <Home>t
qrt :: <Home>s
in :: <Home>s
ix :: <Home>s<Right>n
sin :: <Left>x
sixn :: <Left><Backspace>
ab for i
for
withfor
aforb
and
or
gammaDelta
omega
hypot
polygonpolygon
rgbhsv
nCr
\
\alpha
\alpha 
a\sqrt 
modet
covarp
minnv
minv
mint
print
midpoint
midpointx
mid :: point
epi
sumsum
signum
signumx
stdevp
stdDevp
expi
exphi
ab<Shift-Left>
ab<Shift-Left><Shift-Left><Shift-Left>
abc<Shift-Left><Left>
abc<Shift-Left><Right>
abc<Shift-Left>x
abc<Shift-Left><Shift-Left>/
abc<Shift-Left><Shift-Left>(
abc<Shift-Left><Shift-Left>)
abc<Shift-Left><Shift-Left>|
abc<Shift-Left><Shift-Left>[
abc<Shift-Left><Shift-Left>{
abc<Shift-Left><Shift-Left>}
abc<Shift-Left><Shift-Left>^
abc<Shift-Left><Shift-Left>_
abc<Shift-Left><Shift-Left>+
abc<Shift-Left><Shift-Left>1
abc<Shift-Left><Shift-Left><Backspace>
abc<Shift-Left><Shift-Left><Del>
abc<Shift-Left><Shift-Left><Up>
abc<Shift-Left><Shift-Left><Down>
abc<Shift-Left><Shift-Left><Home>
abc<Shift-Left><Shift-Left><Tab>
abc<Shift-Left><Shift-Left> 
abc<Shift-Left><Shift-Left>,
abc<Shift-Left><Shift-Left>«2+3»
abc<Shift-Home>
abc<Shift-Home>/
abc<Home><Shift-End>
abc<Ctrl-a>
abc<Ctrl-A>
abc<Ctrl-A>/
\frac{ab}{cd}e :: <Shift-Left><Shift-Left><Shift-Left>
\frac{ab}{cd}e :: <Left><Left><Left><Shift-Left><Shift-Left>
\frac{ab}{cd}e :: <Left><Left><Left><Shift-Right><Shift-Right><Shift-Right>
\frac{ab}{cd}e :: <Left><Left><Left><Shift-Right><Shift-Right><Shift-Right><Shift-Left>
\frac{ab}{cd}e :: <Left><Left><Left><Shift-Down>
\frac{ab}{cd}e :: <Left><Left><Left><Shift-Up>
\frac{ab}{cd}e :: <Shift-Up>
\frac{ab}{cd}e :: <Shift-Down>
\frac{ab}{cd}e :: <Left><Left><Left><Shift-Up><Shift-Up>
\frac{ab}{cd}e :: <Left><Left><Shift-Home><Shift-Home>
\frac{ab}{cd}e :: <Left><Left><Shift-Left><Shift-Left><Shift-Left><Shift-Left>x
\frac{ab}{cd}e :: <Left><Left><Ctrl-Shift-Home>
\frac{ab}{cd}e :: <Left><Left><Shift-Ctrl-Home>
\frac{ab}{cd}e :: <Left><Left><Ctrl-A>
\frac{ab}{cd}e :: <Left><Left><Shift-Home><Left>
\frac{ab}{cd}e :: <Left><Left><Shift-Home><Right>
\left(ab\right)c :: <Left><Left><Shift-Left><Shift-Left><Shift-Left>
\left(ab\right)c :: <Left><Left><Shift-Right><Shift-Right>
x_{12}y :: <Left><Shift-Left>
x_{12}y :: <Shift-Left><Shift-Left><Shift-Left>
x_{12}y :: <Shift-Left><Shift-Left><Backspace>
x^{12}y :: <Left><Shift-Left>
x^{12}y :: <Shift-Left><Shift-Left><Shift-Left>
x^{12}y :: <Left><Left><Shift-Left><Shift-Left><Shift-Left>
x^{12}y :: <Left><Left><Left><Shift-Right><Shift-Right><Shift-Right>
sin x :: <Shift-Left><Shift-Left><Shift-Left>
ab<Tab>
ab<Shift-Tab>
\frac{ab}{cd}e :: <Left><Left><Tab>
\frac{ab}{cd}e :: <Left><Left><Tab><Tab><Tab>
\frac{ab}{cd}e :: <Left><Shift-Tab><Shift-Tab><Shift-Tab>
\sum_{n=1}^{3}n :: <Left><Left><Tab>
\sum_{n=1}^{3}n :: <Home><Tab><Tab>
\left(ab\right)c :: <Left><Left><Tab><Tab>
x^{12}y :: <Left><Left><Tab>
(ab<Tab>
(ab<Right>
(ab<Right><Left>
(a,b<Right>+
sin(x<Right>+1
sin(x+1/2
(a<Enter>
ab<Enter>
ab<Escape>
ab<Esc>
ab<Shift-Left><Esc>
ab+cd :: <Left><Left><Shift-Up>
ab+cd :: <Left><Left><Shift-Down>
\frac{ab}{cd}e :: <Left><Left><Left><Shift-Down><Shift-Down>
\frac{ab}{cd}e :: <Left><Left><Down><Shift-Up>
x^{ab}c :: <Left><Left><Shift-Down><Shift-Down>
\sqrt[3]{ab}c :: <Home><Right><Tab><Tab>
\sqrt[3]{ab}c :: <Home><Right><Right><Right><Tab>
\sum_{n=1}^{3}n :: <Home><Down><Tab><Tab>
\left(ab\right)c :: <Left><Left><Shift-Left><Tab>
\left(ab\right)c :: <Left><Left><Shift-Left><Up>
\left(ab\right)c :: <Left><Left><Shift-Left><Home>
\left(ab\right)c :: <Left><Left><Shift-Right><Up>
\frac{ab}{cd}e :: <Left><Left><Shift-Left><Down>
\frac{ab}{cd}e :: <Left><Left><Shift-Right><Down>
\frac{ab}{cd}e :: <Left><Left><Shift-Right><Left>
\frac{ab}{cd}e :: <Left><Left><Shift-Right><Right>
\frac{ab}{cd}e :: <Left><Left><Shift-Right><Shift-Left>
\frac{ab}{cd}e :: <Left><Left><Shift-Left><Shift-Left><Shift-Left><Shift-Right>
\frac{ab}{cd}e :: <Left><Left><Shift-Left><Shift-Left><Shift-Left><Shift-Left><Shift-Right><Shift-Right>
\frac{ab}{cd}e :: <Left><Left><Shift-Right><Home>
\frac{ab}{cd}e :: <Left><Left><Shift-Right><Shift-Home>
\frac{ab}{cd}e :: <Left><Left><Shift-Right><Shift-End>
\frac{ab}{cd}e :: <Left><Left><Shift-Right><Backspace>
\frac{}{}a :: <Home><Delete>
\sqrt{}a :: <Home><Delete>
\sum_{}^{}a :: <Home><Delete>
\int_{}^{3}a :: <Home><Delete>
\binom{}{}a :: <Home><Delete>
\sqrt[]{}a :: <Home><Delete>
\sqrt[3]{b}a :: <Home><Delete>
x_{}^{}a :: <Home><Right><Delete>
x_{}^{2}a :: <Home><Right><Delete>
x_{1}a :: <Home><Right><Delete>
x_{1}^{}a :: <Home><Right><Delete>
\frac{}{b}a :: <Home><Delete>
\frac{a}{}a :: <Home><Delete>
\hat{}a :: <Home><Delete>
\hat{b}a :: <Home><Delete>
\hat{b}a :: <Left><Backspace><Backspace><Backspace>
\frac{}{}a :: <Left><Backspace>
\sqrt{}a :: <Left><Backspace>
\sum_{}^{}a :: <Left><Backspace>
\binom{}{}a :: <Left><Backspace>
\sqrt[]{}a :: <Left><Backspace>
x_{}^{}a :: <Left><Backspace><Backspace>
x_{1}^{}a :: <Left><Backspace><Backspace>
x_{}a :: <Left><Backspace><Backspace>
x^{}a :: <Left><Backspace><Backspace>
x^{2}a :: <Left><Left><Left>1
x^{2}a :: <Left><Left><Left>_1
x_{1}a :: <Left><Left>2
x_{1}a :: <Left><Left>^2
~~~
~~=
a~~~
=~
->>
<==
>==
=>
=<
<>
!==
|->
x---
(a+b :: <Home><Delete>
(a+b<Home><Delete>
(a+b<Home><Left><Delete>
a(b<Left><Left><Delete><Delete>
a+b)<Backspace><Backspace>
a+b)<Home><Delete>
a+b)<Home><Backspace>
a+b)c<Home><Backspace>
a+b)<Left><Backspace>
a+b)<Left><Delete>
a+b)c<Left><Delete>
x^(a+b)<Backspace>
a)b)/
(a/
(a)+b)/c
ab)^2
ab)+c)<Shift-Home>/
ab)+c)<Shift-Home>^
ab)+c)<Shift-Home>(
ab)+c<Shift-Home>)
ab)+c<Shift-Home>|
(ab<Right>/
(ab<Right><Left>)
(ab<Right><Left>c
(ab<Right>)
(ab<Right>^
(ab<Right><Backspace>
((ab<Right>)
((ab<Right>c
((ab<Right><Right>c
x^2+3<Left><Left><Left><Shift-Left>+
x^2<Shift-Left>+
x^2<Shift-Left>-1
x_12<Shift-Left>*
sum1<Up>3<Right>_
sum1<Up>3<Right>^
sum1<Up>3<Right>2
int1<Up>3<Right>_2
\sum_{n=1}^{3}{}_{2} :: <Left><Left>a
\frac{\frac{ab}{cd}}{efghi} :: <Left><Right><Down><Up>
\frac{\frac{ab}{cd}}{efghi} :: <Left><Down><Up>
\frac{\frac{ab}{cd}+\frac{ef}{gh}}{efghijk} :: <Left><Down><Left><Up>
\frac{\frac{ab}{cd}+\frac{ef}{gh}}{efghijk} :: <Left><Down><Left><Left><Left><Up>
\frac{\frac{ab}{cd}+\frac{ef}{gh}}{efghijk} :: <Left><Down><Left><Left><Left><Left><Up>
\frac{\frac{ab}{cd}+\frac{ef}{gh}}{efghijk} :: <Left><Down><Left><Left><Left><Left><Left><Up>
\frac{\frac{ab}{cd}+\frac{ef}{gh}}{efghijk} :: <Left><Down><Left><Left><Left><Left><Left><Left><Up>
\frac{x^{2}+y_{3}}{efghijk} :: <Left><Down><Left><Up>
\frac{x^{2}+y_{3}}{efghijk} :: <Left><Down><Left><Left><Up>
\frac{x^{2}+y_{3}}{efghijk} :: <Left><Down><Left><Left><Left><Up>
\frac{x^{2}+y_{3}}{efghijk} :: <Left><Down><Left><Left><Left><Left><Up>
\frac{x^{2}+y_{3}}{efghijk} :: <Left><Down><Left><Left><Left><Left><Left><Up>
\frac{x^{2}+y_{3}}{efghijk} :: <Left><Down><Left><Left><Left><Left><Left><Left><Up>
\frac{x^{2}+y_{3}}{efghijk} :: <Left><Down><Left><Left><Left><Left><Left><Left><Left><Up>
\frac{\left(ab\right)}{efghijk} :: <Left><Down><Left><Left><Up>
\frac{\left(ab\right)}{efghijk} :: <Left><Down><Left><Left><Left><Left><Left><Up>
\frac{\left(ab\right)}{efghijk} :: <Left><Down><Left><Left><Left><Left><Up>
\frac{\sqrt{ab}c}{efghijk} :: <Left><Down><Left><Left><Left><Left><Left><Up>
\frac{\sqrt{ab}c}{efghijk} :: <Left><Down><Left><Left><Left><Up>
matrix1<Right>2<Down>4<Left>3<Up>
matrix1<Right>2<Right>3<Right>4<Right>+
matrix1<Tab>2<Tab><Tab><Tab>
matrix<Backspace>
matrix1<Right><Backspace>
matrix1<Right>2<Right>3<Backspace><Backspace><Backspace><Backspace>
matrix1<Down>3<Right>4<Backspace><Backspace>
matrix1<Right>2<Right>3<Right>4<Right><Backspace>
matrix1<Right>2<Right>3<Right>4<Home><Home>
matrix1<Right>2<Shift-Left><Shift-Left>
matrix1<Right>2<Home><Delete><Delete>
matrix1<Down><Down>
matrix1<Up>
2matrix<Left><Left>
matrix12<Down>345<Left><Up>
matrix1<Right>2,3
matrix1<Right>2;3
matrix<Home><Left><Delete>
matrix<Shift-Right>
matrix<Enter>
matrix<Shift-Enter>
matrix1<Shift-Down>
abc<Shift-Left><Down>
abc<Shift-Left><Up>
abc<Shift-Left><Left><Shift-Left><Up>
abc<Left><Shift-Left><Up>
abc<Left><Shift-Left><Shift-Left><Down>
abc<Home><Shift-Right><Down>
abc<Home><Shift-Right><Shift-Right><Shift-Right><Down>
abc<Ctrl-A><Down>
abc<Ctrl-A><Up>
a+(bc<Left><Left><Shift-Left><Down>
\left(ab\right) :: <Left><Shift-Right><Up>
\left(ab\right)c :: <Left><Left><Left><Left><Shift-Left><Up>
c\left(ab\right) :: <Left><Left><Left><Shift-Left><Up>
c\left(ab\right) :: <Left><Left><Left><Shift-Left><Shift-Left><Up>
\frac{ab}{cd} :: <Left><Left><Shift-Left><Up>
\frac{ab}{cd} :: <Left><Left><Shift-Left><Shift-Left><Up>
\frac{ab}{cd} :: <Left><Left><Shift-Left><Shift-Left><Down>
\frac{ab}{cd}e :: <Home><Shift-Right><Down>
\frac{ab}{cd}e :: <Shift-Left><Down>
\frac{ab}{cd}e :: <Left><Shift-Left><Down>
x^{ab}c :: <Left><Left><Shift-Left><Shift-Left><Down>
x^{ab}c :: <Left><Left><Shift-Left><Down>
x_{12}c :: <Left><Down><Shift-Left><Shift-Left><Up>
x_{12}c :: <Left><Down><Shift-Left><Shift-Left><Shift-Left><Up>
ab)<Home>(
ab)<Home>[
ab)<Left><Left><Left><Backspace>
ab)<Left><Left><Left><Delete>
c+ab)<Left><Left><Left>(
ab)<Home>c
ab)<Home>^
ab)<Home>/
a|b<Home>|
|ab<Right>|
|ab<Right>)
|ab<Home>|
[ab<Right>)
[ab<Right>(
(ab<Right>(
(ab<Right>c<Left><Backspace>
(ab<Right>+(c
~=
~~~~
x_{12}a :: <Left><Left><Delete><Delete><Delete>
x_{ab}^{cd}a :: <Left><Left><Left><Left><Delete><Delete><Delete><Delete>
x^{}a :: <Left><Left><Left><Delete>
x^{2}a :: <Home><Right>1
x^{2}a :: <Home><Right>_1
x^{2}a :: <Home><Right>^1
x^{2}a :: <Home><Right>+
x^{2}a :: <Home><Right>/
x^{2}a :: <Home><Right>(
x^{2}a :: <Home>_
x_{}a :: <Home><Right>1
x_{}^{}a :: <Home><Right>1
x_{12}^{3}a :: <Home><Right>1
x_{12}^{3}a :: <Home><Right><Shift-Right>/
matrix1<Right>2<Down>3<Left>4<Left><Left><Left>
matrix1<Right>2<Down>3<Home><Left><Backspace>
matrix1<Right>2<Down><Backspace>
matrix1<Down>3<Home><Backspace>
matrix1<Down><Backspace>
matrix1<Down>3<Right><Left>
matrix<Right><Left>
matrix<Right>2<Left><Left>
matrix<Right>2<Left><Left><Backspace>
matrix<Right>2<Left><Left><Delete>
matrix<Right>2<Left><Left>a<Delete>
matrix<Tab>2<Tab>3<Tab>4<Right><Left>
matrix<Tab>2<Tab>3<Tab>4<Right><Left><Left><Left><Left><Left><Left><Left><Left>
matrix<Tab>2<Tab>3<Tab>4<Right><Backspace><Backspace>
matrix<Tab>2<Tab>3<Tab>4<Right><Up>
matrix<Tab>2<Tab>3<Tab>4<Right><Down>
matrix<Tab>2<Tab>3<Tab>4<Home><Left><Up>
matrix<Tab>2<Tab>3<Tab>4<Home><Up><Left><Down>
matrix<Tab>2<Tab>3<Tab>4<Right><Home><Down>
matrix<Tab>2<Tab>3<Tab>4<Right><Home><Right>
matrix<Tab>2<Tab>3<Tab>4<Right><Home><Right>5
matrix<Tab>2<Tab>3<Tab>4<Right><Home><Delete><Delete><Delete>
matrix<Tab>2<Tab>3<Tab>4<Home><Backspace>
matrix<Tab>2<Tab>3<Tab>4<Home><Delete><Delete>
matrix1<Tab>2<Tab>3<Tab>4<Up><Up>
matrix12<Tab>21<Tab>33<Tab>43<Up>
matrix1<Tab>2<Tab>3<Shift-Tab>
matrix1<Tab>2<Tab>3<Tab>4<Left><Shift-Left><Down>
matrix1<Tab>2<Tab>3<Tab>4<Left>/<Down>5<Down>
matrix1<Down>3<Delete>
matrix1<Down><Delete>
matrix1<Tab>2<Tab><Delete>
matrix1<Tab>2<Tab>3<Left><Right>
matrix/
matrix)
matrix1<Right>(2)^2
matrixab<Home><Right><Down>c<Up>
matrixmatrix1<Right>2<Right>3<Right>
matrix1<Shift-Up>
matrix1<Down>3<Shift-Home><Shift-Home>
matrix1<Down>3<Shift-Right><Shift-Left>
matrix1<Down>3<Shift-Right><Backspace>
matrix1<Ctrl-A>(
ln_sin
log_sin
sin_pi
max_pi
mean_pi
log_pi
exp_pi
min_pi
for_pi
with_pi
polygon_pi
total_pi
log_(pi
max_(pi
x_(pi
log_x_pi
log_x_sin
x_log_pi
x_{\left(b\right)}a :: <Left><Backspace>
x_{\frac{1}{2}}a :: <Left><Backspace>
x_{\sqrt{ab}}a :: <Left><Backspace>
x_{b^{2}}a :: <Left><Backspace>
x_{b_{2}}a :: <Left><Backspace>
x_{b_{23}}a :: <Left><Backspace>
x_{\frac{}{}}a :: <Left><Backspace>
x_{\left(b\right)}a :: <Home><Right><Delete>
x_{\frac{1}{2}}a :: <Home><Right><Delete>
x_{\sqrt{ab}}a :: <Home><Right><Delete>
x_{\left(b\right)}^{2}a :: <Left><Backspace>
y(x))<Left><Backspace>
y(x)+2)<Left><Left><Left><Backspace>
y(x]<Left><Backspace>
y[x])<Left><Backspace>
y|x|)<Left><Backspace>
(y(x)<Home><Right><Right><Delete>
(y(x)z<Home><Right><Right><Delete>
((x)z<Home><Right><Delete>
([x)z<Home><Right><Delete>
x^ab<Left><Down>
x^abc<Left><Down>
x^abc<Left><Left><Down>
x^abcd<Left><Left><Down>
x^mi<Left><Down>
x^im<Left><Down>
x^(ab<Down>
x^(ab<Left><Down>
x^(ab<Left><Left><Down>
x^(ab<Left><Left><Left><Down>
x^sqrtabc<Left><Left><Down>
x^sqrtabc<Left><Left><Left><Down>
x_ab<Up>
x_(ab<Up>
''
'''a
'
"
"ab
a"
a''
x_1<Right><Left>_
x_{2}_{1}^{2} :: <Left>^
x_{2}{}_{1}^{2} :: <Left>_
x_{2}{}_{1} :: <Left>^
x_{2}^{3}{}_{1}^{4} :: <Left>^
x_{1}a :: <Left><Left>2^3
x_{1}a :: <Left><Left>2_3
x_{1}a :: <Left><Left>2<Shift-Left>
x_{1}a :: <Left><Left>2<Right><Backspace>
x_{1}^{2}a :: <Home><Right>3^
x_{1}^{2}a :: <Home><Right>3_
x_{1}^{2}a :: <Home><Right>3+
x_{1}^{2}a :: <Home><Right>3<Up>
x_{1}^{2}a :: <Home><Right>3<Down>
x_{1}^{2}a :: <Home><Right>3a
tan<Left><Left><Left>the
an<Home>thet
xin<Home>ps
xum<Left><Left>as
at<Left>sqr
x_{1}a :: <Left><Left>2<Left>
x_{1}a :: <Left><Left>2<Home>
x_{1}a :: <Left><Left>2<Up>
x_{1}a :: <Left><Left>2<Down>
x_{1}a :: <Left><Left>2<Backspace>
x_{1}a :: <Left><Left>2<Delete>
x_{1}a :: <Left><Left>2/
x_{1}a :: <Left><Left>2(
x_{12}^{3}y :: <Home><Right>4<Right><Right>
`.trim().split('\n');

// and by chance, always the same ones
let seed = 4321;
const dice = n => { seed = (seed * 1103515245 + 12345) % 2147483648; return Math.floor(seed / 65536) % n; };
const pick = l => l[dice(l.length)];
const starts = ['', '', 'x^{2}+1', '\\frac{ab}{cd}', '\\left(a,b\\right)', '\\sqrt{x}y', 'x_{1}^{2}', '\\sum_{n=1}^{3}n', '\\sin\\left(x\\right)', '\\left[1...5\\right]', '\\int_{0}^{1}xdx', '\\left\\{x>0:1\\right\\}', '\\frac{1}{x^{2}}+\\frac{\\frac{a}{b}}{c}', '\\sqrt[3]{ab}', 'm_{ab}n', 'ab+cd\\cdot e', '\\left|x\\right|+a'];
const move = ['<Left>', '<Left>', '<Left>', '<Right>', '<Right>', '<Up>', '<Down>', '<Home>', '<End>', '<Backspace>', '<Backspace>', '<Backspace>', '<Delete>', '<Shift-Left>', '<Shift-Left>', '<Shift-Right>', '<Tab>'];
const sign = ['a', 'b', 'x', 'y', 'n', 'i', '1', '2', '0', '.', '+', '-', '*', '/', '/', '^', '^', '_', '(', ')', '(', ')', '[', ']', '{', '}', '|', ',', '=', '<', '>', ' ', '!', "'", ':', '~', '%'];
const word = ['sin', 'sqrt', 'pi', 'sum', 'int', 'mean', 'for', 'log', 'theta', 'max', 'nthroot', 'frac', 'cos', 'prod', 'alpha', 'length'];
const chance = many => { let k = ''; for (let n = 0; n < many; n++) { const d = dice(20); k += d < 9 ? pick(sign) : d < 17 ? pick(move) : pick(word); } return pick(starts) + ' :: ' + k; };

const own = process.argv[2]?.startsWith('@') ? fs.readFileSync(process.argv[2].slice(1), 'utf8').split('\n').filter(Boolean) : process.argv.slice(2);
const count = Number(process.env.CHANCE ?? 400);
if (process.env.SEED) seed = Number(process.env.SEED);
const list = own.length ? own : [...(process.env.SEED ? [] : some), ...Array.from({ length: count }, () => chance(12))];
const split = s => [...s.matchAll(/<([A-Z][A-Za-z-]+)>|«([^»]*)»|([\s\S])/gu)].map(m => m[1] ? '<' + m[1] + '>' : m[2] !== undefined ? '«' + m[2] + '»' : m[3]);

const d = await start({ width: 1280, height: 800, options: { keypad: true, expressions: true, settingsMenu: true, zoomButtons: true } });
await d.page.evaluate(helpers);
await d.page.evaluate(() => {
  window.after = () => {
    const at = document.activeElement?.closest('[expr-id]')?.getAttribute('expr-id'), m = field();
    const inside = !!document.activeElement?.closest('.dcg-mq-editable-field');
    if (at === '2' && inside && m) return [m.latex(), canon(m)];
    return [m ? m.latex() : null, at === '1' ? 'above' : at === '3' ? 'below' : at === '2' ? 'beside' : at ? 'new' : 'none'];
  };
  window.paste = text => {
    const data = new DataTransfer();
    data.setData('text/plain', text);
    document.activeElement.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
  };
});
const names = { Left: 'ArrowLeft', Right: 'ArrowRight', Up: 'ArrowUp', Down: 'ArrowDown', Ctrl: 'Control', Del: 'Delete', Esc: 'Escape' };
const seen = [];
for (const line of list) {
  const [latex, keys] = line.includes(' :: ') ? line.split(' :: ') : ['', line];
  let first, out = [];
  while (!(first = await d.page.evaluate(l => begin(l), latex)));
  for (const k of split(keys)) {
    if (k[0] === '«' && k.length > 1) await d.page.evaluate(t => paste(t), k.slice(1, -1));
    else if (k.length > 1) await d.page.keyboard.press(k.slice(1, -1).split('-').map(n => names[n] || n).join('+'));
    else await d.page.keyboard.type(k);
    out.push([k, ...await d.page.evaluate(() => after())]);
    if (!/▌/.test(out.at(-1)[2])) break;
  }
  seen.push({ latex, first, keys: out });
}
await d.close();
if (own.length) for (const s of seen) console.log(`## ${s.latex}   ${s.first}\n` + s.keys.map(k => `   ${k[0]}   ${k[2]}   ${k[1]}`).join('\n'));
else {
  const file = process.env.OUT ?? new URL('../tests/keys.json', import.meta.url);
  fs.writeFileSync(file, '[\n' + seen.map(s => JSON.stringify(s)).join(',\n') + '\n]\n');
  console.log(seen.length, 'lines,', seen.reduce((n, s) => n + s.keys.length, 0), 'keys');
}
