Settings
    open: yes
    quote "A text of its own, for people who read this: here, and in the list of Desmos."

    var starSize = 1
        slider: 0.5 to 2
        step: 0.1

    num startTime = 1500
        slider: 500 to 3000

Game
    var score = 0
    var clock = 0
    var star = (0, 0)
    var caught = []

    quote "A formula is always up to date. The star stays shorter the better you play, but at least 400 ms."
    num stayTime = max(400, startTime * 0.93^score)

    num best =
        if caught.length > 0
            then max(caught)
        else
            0

    fcn inField(place) = (clamp(place.x, -8, 8), clamp(place.y, -5, 5))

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
        caught -> []
        clock -> 0
