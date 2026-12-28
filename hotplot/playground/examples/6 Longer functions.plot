quote "A function may have steps. Each step names a part, the last line is the value."

num size = 4
    slider: 1 to 8
    step: 0.1

var spin = 0

fcn star(points, turn) =
    corner = [0...2 * points]
    angle1 = turn + corner * pi / points
    far =
        if mod(corner, 2) == 0
            then size
        else
            size / 2
    polygon((far * cos(angle1), far * sin(angle1)))

"star": star(5, spin)
    color: orange
    fillOpacity: 0.7

quote "A text may go on in the next line, one step further in."
point words = (0, 8)
    label: "A star with five points,
        size ${size}"
    color: black

ticker
    spin -> spin + dt / 1000
