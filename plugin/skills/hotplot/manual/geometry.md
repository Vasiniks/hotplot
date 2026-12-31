# Desmos Geometry

A program for https://www.desmos.com/geometry says so in `graph.settings`:

```text
product: "geometry-calculator"
showGrid: no
showXAxis: no
showYAxis: no
degreeMode: yes
measureAnglesInDegrees: yes
```

The objects of the drawing stand under `construction`, one on each line and each with a name; Desmos's own tools change them like any other. A program has one construction:

```geometry
construction
    point A = (0, 0)
    point B = (4, 0)
    point C = (1, 3)
    shape side = segment(A, B)
    shape around = polygon(A, B, C)
    num corner = angle(B, A, C)
    point middle = midpoint(side)
    shape upright = perpendicular(side, middle)
    fcn mirrored(object) = reflect(object, side)

    shape below = mirrored(around)
        color: orange

    point hint = (2, 2)
        show: no

num size = area(around)
```

- Everything in it is seen; `show: no` hides something. Without `color` an object has the color Desmos gives its kind.
- A point `(1, 2)` can be dragged. A point on something is `glider(object, 0.5)`, one where two things meet `intersection(a, b)`.
- An angle is a number that is drawn, too: `corner + 1` works. `degreeMode` says in what it is measured.
- The rest of the program stand outside of the construction, as in any graph: there `show: yes` is needed.
- Moved things: `translate(object, vector)` or `translate(object, P, Q)`, `rotate(object, center, angle)`, `dilate(object, center, factor)`, `reflect(object, line)`.

| Object | Written |
|---|---|
| lines | `segment(A, B)`, `line(A, B)`, `ray(A, B)`, `vector(A, B)`, `parallel(line, P)`, `perpendicular(line, P)`, `anglebisector(angle)` |
| round | `circle(center, P)`, `circle(center, 2)`, `arc(A, B, C)` |
| angles | `angle(A, corner, B)`, `directedangle(A, corner, B)`, `supplement`, `coterminal` |
| parts | `side.length`, `ring.radius`, `ring.center`, `around.vertices`, `around.segments`, `around.angles`, `around.perimeter`, `way.start`, `way.end`, `area(around)` |
