quote
    "A sunflower. Every seed turns by the same angle.
    Change the angle a little and see what happens."
num turn = 137.5
    slider: 130 to 145
    step: 0.1

num seeds = 500
    slider: 1 to 800
    step: 1

list seed = [1...seeds]
list far = 0.42 * sqrt(seed)
list turned = seed * turn * pi / 180

list flower = far * (cos(turned), sin(turned))
    show: yes
    pointSize: 4 + far
    pointOpacity: 1
    color: hsv(20 + 3.5 * far, 0.95, 0.55 + 0.045 * far)
