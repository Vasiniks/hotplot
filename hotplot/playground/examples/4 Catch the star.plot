quote "Catch the star: click it before it moves away."

folder "Settings"
    open: yes
    quote "A text of its own, for people who read this: here, and in the list of Desmos."

    quote "`var` marks what can change. A slider needs its ends; step is optional."
    var starSize = 1
        slider: 0.5 to 2
        step: 0.1

    num startTime = 1500
        slider: 500 to 3000

folder "Game"
    var score = 0
    var clock = 0
    var star = (0, 0)
    var caught = []

    quote
        "A formula: always up to date, never written.
        The star stays shorter the better you play, but at least 400 ms."
    num stayTime = max(400, startTime * 0.93^score)

    num best =
        if caught.length > 0
            then max(caught)
        else
            0

    quote "A function. `place` is only known in here."
    fcn inField(place) = (min(max(place.x, -8), 8), min(max(place.y, -5), 5))

    quote "All lines of an action happen at the same moment, with the values from before it."
    action moveStar =
        clock -> 0
        star -> inField((random() * 18 - 9, random() * 12 - 6))

    action catchStar =
        score -> score + 1
        caught -> join(caught, round(stayTime - clock))
        moveStar

    action startAgain =
        score -> 0
        if caught.length > 0
            caught -> []
        else
            starSize -> 1

folder "Drawing"
    quote
        "Only what says `show: yes`, has a title in quotes or is a picture is seen. What comes later lies on top, but a picture lies under all drawings.
        With `foreground: yes` it takes its place among them: the star lies over the field, which comes before it."
    "field": polygon((-9, -6), (9, -6), (9, 6), (-9, 6))
        color: rgb(24, 32, 58)
        fillOpacity: 1
        lines: no

    quote "One bar for every star caught: a list in a loop draws many things at once."
    "bars": [polygon((left, -6), (left + 0.4, -6), (left + 0.4, -5.7),
        (left, -5.7)) for left = barPlaces]
        color: green
        fillOpacity: 0.6

    list barPlaces = [-9, -8.5...8.5][[1...36] <= caught.length]

    image "Star"
        picture: "pictures/star.png"
        center: star
        width: 1.5 * starSize
        height: 1.5 * starSize
        angle: 0.3 * sin(clock / 100)
        opacity: if clock < stayTime then 1 else 0
        foreground: yes
        click: catchStar

    quote "A label at a hidden point. ${name} puts a value into it."
    point scorePlace = (-8.8, 5.4)
        label: "Score ${score}, best ${best} ms"
        labelOrientation: "right"
        labelSize: 2
        color: orange

    "start again": polygon((6, 4.6), (8.6, 4.6), (8.6, 5.6), (6, 5.6))
        color: red
        fillOpacity: 0.8
        click:
            startAgain
            clock -> 0

    quote "A curve or an area is an equation or an inequality."
    y = 0.2 * sin(3 * x) - 6.2
        color: blue

quote
    "The ticker: this runs again and again. dt is the time since the last run, in milliseconds.
    moveStar writes the clock too, and nothing may be written twice in one go: so either one or the other."
ticker
    if clock > stayTime
        moveStar
    else
        clock -> clock + dt
