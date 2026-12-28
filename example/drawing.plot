folder "Drawing"
    # Only what says `draw` (and pictures) is seen. What comes later lies on top, but a picture lies under all drawings.
    # With `foreground: yes` it takes its place among them: the star lies over the field, which comes before it.
    draw "field": polygon((-9, -6), (9, -6), (9, 6), (-9, 6))
        color: rgb(24, 32, 58)
        fillOpacity: 1
        lines: no

    # One bar for every star caught: a list in a loop draws many things at once.
    draw "bars": [polygon((left, -6), (left + 0.4, -6), (left + 0.4, -5.7), (left, -5.7)) for left = barPlaces]
        color: green
        fillOpacity: 0.6
    numbers barPlaces = [-9, -8.5..9][1..caught.length]

    image "Star"
        picture: "pictures/star.png"
        center: star
        width: 1.5 * starSize
        height: 1.5 * starSize
        angle: 0.3 * sin(clock / 100)
        opacity: if clock < stayTime then 1 else 0
        foreground: yes
        click: catchStar

    # A label at a hidden point. ${name} puts a value into it.
    draw scorePlace = (-8.8, 5.4)
        hidden: yes
        label: "Score ${score}, best ${best} ms"
        labelOrientation: "right"
        labelSize: 2
        color: orange

    draw "start again": polygon((6, 4.6), (8.6, 4.6), (8.6, 5.6), (6, 5.6))
        color: red
        fillOpacity: 0.8
        click:
            startAgain
            clock -> 0

    # A curve or an area is an equation or an inequality.
    draw y = 0.2 * sin(3 * x) - 6.2
        color: blue
