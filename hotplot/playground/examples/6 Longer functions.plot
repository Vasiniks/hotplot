# A function may have steps. Each step names a part, the last line is the value.

number size = 4
    slider: 1 to 8
    step: 0.1

number spin = 0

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

# \ at the end of a line: it goes on in the next one. \n in a text starts a new line.
point words = (0, 8)
    label: "A star with five points,\n\
        size ${size}"
    color: black

ticker
    spin -> spin + dt / 1000
