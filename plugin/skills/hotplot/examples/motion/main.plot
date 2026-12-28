quote "Balls that bounce. Each list has one value a ball, so one formula moves them all."

num count1 = 5
    slider: 1 to 9
    step: 1

num gravity = 20
    slider: 0 to 40

Balls
    var places = [(k - 5, 4) for k = [1...9]]
    var speeds = [(k / 3, 0) for k = [1...9]]
    var playing = yes

    quote "At a wall the speed turns round. `abs` makes sure that it points inwards, also when the ball is already outside."
    fcn bounced(place, speed, seconds) =
        sideways =
            if abs(place.x) > 9
                then -sign(place.x) * abs(speed.x)
            else
                speed.x
        upwards =
            if place.y < -5
                then 0.9 * abs(speed.y)
            else
                speed.y - gravity * seconds
        (sideways, upwards)

    action move(seconds) =
        next = places + seconds * speeds
        places -> next
        speeds -> [bounced(next[k], speeds[k], seconds) for k = [1...9]]

quote
    "Nothing is written while it stands still, so Desmos has nothing to do.
    `dt` is only known here. At most 50 ms at once, or a ball could jump through a wall."
ticker
    if playing
        move(min(dt, 50) / 1000)

Drawing
    "floor": polygon((-9.5, -5.5), (9.5, -5.5), (9.5, -6), (-9.5, -6))
        color: black
        fillOpacity: 1
        click: playing -> not playing

    "balls": places[1...count1]
        color: [hsv(40 * k, 0.8, 0.9) for k = [1...count1]]
        pointSize: 24
        dragMode: "NONE"

    point hint = (0, -7)
        label: "Click the floor to stop and start"
        color: black
