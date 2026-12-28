quote "Curves and data: measured points, the straight line that fits them best, and a curve to compare."

Data
    list hours = [1, 2, 3, 4, 5, 6]
    list marks = [2.1, 2.9, 4.2, 4.8, 6.1, 6.7]

    list measured = (hours, marks)
        show: yes
        color: black
        pointSize: 10
        dragMode: "NONE"

Line
    num slope = corr(hours, marks) * stdev(marks) / stdev(hours)
    num start1 = mean(marks) - slope * mean(hours)

    fcn fitted(x) = start1 + slope * x
        show: yes
        color: red

    quote "From each point straight up or down to the line: a list in one drawing."
    "errors": [polygon((hours[k], marks[k]),
        (hours[k], fitted(hours[k]))) for k = [1...hours.length]]
        color: red

Curve
    num bend = 1
        slider: 0.2 to 3

    quote "Only between 0 and 7: a condition in a curve stands in brackets."
    y = (if 0 < x and x < 7 then 3 * x^bend / 2)
        color: blue
        lineStyle: "DASHED"

    quote "The area under the line."
    y < (if 0 < x and x < 7 then fitted(x))
        color: red
        fillOpacity: 0.1
        lines: no

point says = (0.3, 8)
    label: "slope ${slopeShown}"
    labelOrientation: "right"
    color: red

num slopeShown = round(slope, 2)
