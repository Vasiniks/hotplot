folder "Settings"
    number gravity = 25
        slider: 0 to 60

    number bounce = 0.85
        slider: 0 to 1
        step: 0.01

folder "Ball"
    point place = (-8, 6)
    point speed = (4, 0)
    number ground = -5

    # All lines of an action happen at the same moment, with the values from before it.
    action move(seconds) =
        if place.y <= ground and speed.y < 0
            speed -> (speed.x, -bounce * speed.y)
        else
            speed -> speed - (0, gravity * seconds)
        place -> (if place.x > 9 then -9 else place.x + speed.x * seconds,
            max(ground, place.y + speed.y * seconds))

    action throw =
        speed -> (random() * 12 - 6, 18)

folder "Drawing"
    "grass": polygon((-10, -10), (10, -10), (10, ground - 0.4), (-10, ground - 0.4))
        color: green
        fillOpacity: 0.5

    # Click the ball to throw it up.
    point ball = place
        show: yes
        color: orange
        pointSize: 40
        click: throw

ticker
    move(min(dt, 50) / 1000)
