Drawing
    quote
        "What comes later lies on top, but a picture lies under all drawings.
        With `foreground: yes` it takes its place among them: the star lies over the field, which comes before it."
    "field": polygon((-9, -6), (9, -6), (9, 6), (-9, 6))
        color: rgb(24, 32, 58)
        fillOpacity: 1
        lines: no

    quote "One bar for every star caught. Picking from a list is safe when there are none; [1...0] would be [1, 0]."
    list barPlaces = [-9, -8.5...8.5][[1...36] <= caught.length]

    "bars": [polygon((left, -6), (left + 0.4, -6), (left + 0.4, -5.7),
        (left, -5.7)) for left = barPlaces]
        color: green
        fillOpacity: 0.6

    image "Star"
        picture: "pictures/star.png"
        center: star
        width: 1.5 * starSize
        height: 1.5 * starSize
        angle: 0.3 * sin(clock / 100)
        opacity: if clock < stayTime then 1 else 0
        foreground: yes
        click: catchStar

    quote "A label without `show:` is only text."
    point scorePlace = (-8.8, 5.4)
        label: "Score ${score}, best ${best} ms"
        labelOrientation: "right"
        labelSize: 1.5
        color: orange
        suppressTextOutline: yes

    "start again": polygon((6, 4.6), (8.6, 4.6), (8.6, 5.6), (6, 5.6))
        color: red
        fillOpacity: 0.8
        click: startAgain

    point againText = (7.3, 5.1)
        label: "Again"
        labelOrientation: "center"
        color: "#ffffff"
        suppressTextOutline: yes
