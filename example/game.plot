folder "Settings"
    open: yes
    ## A note: people see it in Desmos. A line that starts with one # is only for readers of this file.

    # `var` marks what can change. A slider needs its ends; step is optional.
    var starSize = 1
        slider: 0.5 to 2
        step: 0.1
    var startTime = 1500
        slider: 500 to 3000

folder "Game"
    var score = 0
    var clock = 0
    var star = (0, 0)
    var caught = []

    # Without `var` it is a formula: always up to date, never written.
    # The star stays shorter the better you play, but at least 400 ms.
    number stayTime = max(400, startTime * 0.93^score)
    number best = if caught.length > 0 then max(caught) else 0

    # A function. `place` is only known in here.
    fcn inField(place) = (min(max(place.x, -8), 8), min(max(place.y, -5), 5))

    # All lines of an action happen at the same moment, with the values from before it.
    action moveStar
        clock -> 0
        star -> inField((random() * 18 - 9, random() * 12 - 6))

    action catchStar
        score -> score + 1
        caught -> join(caught, round(stayTime - clock))
        moveStar

    action startAgain
        score -> 0
        if caught.length > 0
            caught -> []
        else
            starSize -> 1
