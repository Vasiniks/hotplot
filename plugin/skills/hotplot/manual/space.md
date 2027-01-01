# Desmos 3D

A program for https://www.desmos.com/3d says so in `graph.settings`, where the view has three parts:

```text
product: "graphing-3d"
viewport: x -5 to 5, y -5 to 5, z -5 to 5
```

Points have three parts, and `z = ...` is a surface:

```space
var tall = 2
    slider: 0 to 5

z = tall * sin(x) * cos(y)
    color: blue

list spots = [(cos(k), sin(k), k / 5) for k = [0...20]]
    show: yes

(cos(t), sin(t), t)
    parametricDomain: 0 to 2 * pi
    color: red

(u, v, u * v)
    parametricDomain3Du: -1 to 1
    parametricDomain3Dv: -1 to 1

x^2 + y^2 + z^2 = 9

fcn hill(x, y) = 4 - x^2 - y^2
    show: yes

shape ball = sphere((0, 0, 1), 2)
    show: yes
```

- Letters with a meaning: `x`, `y`, `z`; `r`, `theta` and `z` around the z axis; `ρ`, `theta` and `φ` around the middle (`ρ = 2 + sin(φ)`); `t` goes along a curve, `u` and `v` over a surface. `z`, `ρ` and `φ` can't be names.
- How far the letters go is said with the options `parametricDomain` (t), `parametricDomain3Du`, `parametricDomain3Dv`, `polarDomain` (theta), `parametricDomain3Dr` and `parametricDomain3Dphi`, each like `0 to 2`.
- `P.z` is the third part of a point, `abs(P)` how far it is from the middle, `P * Q` the dot product. The cross product has no word yet: `latex "P\\times Q"`.
- A surface has a `color`, but no opacity. A formula without z, like `y = x^2`, is a flat curve; with `extendTo3D: yes` it goes up as a wall.
- Shapes: `segment(P, Q)`, `vector(P, Q)`, `triangle(P, Q, R)`, `sphere(center, radius)`. `polygon`, `circle`, `line` and what turns or moves shapes aren't there.
- How it is turned, what is seen of the axes, and the light: [all settings](projects.md#settings-of-the-graph).
