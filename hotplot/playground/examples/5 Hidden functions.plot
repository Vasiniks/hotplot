quote "Desmos can calculate with these functions, but you can't type them there. Here you can."

folder "Try these"
    num angle1 = 0.6
        slider: 0 to 6.28
        step: 0.01

    num along = 0.5
        slider: 0 to 3
        step: 0.01

    list numbers = [5, 1, 4, 2, 3]

folder "A turned shape"
    shape triangle1 = polygon((2, 1), (6, 1), (2, 4))

    turned = transformPolygon(rotation((0, 0), angle1), triangle1)

    "before": triangle1
        color: blue
        fillOpacity: 0.2

    "after": turned
        color: red
        fillOpacity: 0.4

    quote "A point that walks along the edge."
    walker = polygonGlider(turned, along)
        show: yes
        color: black
        label: "${along}"

folder "Lists"
    quote "The positions in sorted order, counted from 0, and the values there."
    order = sortPerm(numbers)

    sorted = elementsAt(numbers, order)

    "bars": [polygon((k - 9, -8), (k - 8.2, -8), (k - 8.2, sorted[k] - 8),
        (k - 9, sorted[k] - 8)) for k = [1...5]]
        color: green

    largest = argmax(numbers)

    point largestText = (-6, -1)
        label: "The largest number is number ${largest} in the list"
        color: black

folder "Numbers"
    distanceAway = hypot(3, 4)

    point distanceText = (-6, 8)
        label: "hypot(3, 4) = ${distanceAway}"
        color: black
