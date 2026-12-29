# Matrices

`,` stands between the cells of a row, `;` between the rows. Over several lines: one row a line.

```
matrix A = [1, 2; 3, 4]

matrix camera = [
    1, 0, 2;
    0, 1, -3;
    0, 0, 1]

var board = [0, 0; 0, 0]

num corner = A[1; 2]
matrix firstRow = A[1;]
matrix lastColumn = camera[; 3]
matrix part1 = camera[1...2; 1...2]

matrix row = [1, 2, 3;]
matrix column = [1; 2; 3]
matrix timesTable = [i * j for i = [1...3]; j = [1...4]]
matrix one = [(if i == j then 1 else 0) for i = [1...3]; j = [1...3]]
```

One that actions change is a `var`, as everything is.
The row comes first: `A[row; column]`; with a list or a range in it, it is a smaller matrix. `[1, 2, 3]` without `;` is a list. A cell holds a number, or a whole matrix: `[A, [5; 6];]` puts a column beside A.

## Calculating

```
matrix A = [2, 1; 1, 3]
matrix right = [5; 10]

quote "A * v = right, solved for v"
matrix v = A^(-1) * right
num first1 = v[1; 1]

num size = det(A)
matrix squared = A^2
matrix turned = transpose(A)
matrix half = (A + turned) / 2
num rowCount = rows(A).length
```

- `A * B` needs as many columns in A as B has rows. There is no `matrix + 1`: the sizes must be equal.
- `det` `trace` `rank` give a number, `rref` and `transpose` a matrix, `rows` and `columns` a list of matrices. `A^T` is `transpose(A)`, as long as nothing is called `T`.
- What is for lists takes no matrix: `total(A)`, `max(A)`. A list of its cells, row by row: `[A[i; j] for j = [1...2], i = [1...2]]` (with `,` between the loops). The sum of each row: `A * [1; 1]`.
- `A^(-1)` of a matrix with `det(A) == 0` has no value.

## Moving points

A matrix with two rows and two columns times a point is a point, times a list of points a list, times a polygon a polygon.

```
var angle1 = 0.5

fcn turn(a) = [cos(a), -sin(a); sin(a), cos(a)]

list corners = [(0, 0), (3, 0), (3, 1)]

"turned": polygon(turn(angle1) * corners)
    color: blue

point tip = turn(angle1) * (3, 1)
    show: yes
```

The matrix stands in front. Such a one leaves (0, 0) where it is: turn around another point with `turn(a) * (P - middle) + middle`.

## In Desmos

An action writes a whole matrix, not one cell: `board -> [(if i == row and j == column then 1 else board[i; j]) for i = [1...3]; j = [1...3]]`.
By hand nobody can make one larger than 9 by 9 there; from a program up to 32 by 32 work.
