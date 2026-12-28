quote "Change something: the graph on the right follows as you type."

folder "Try these"
    quote "Options stand underneath, one a line. The word in front says what a name is: Tidy up writes it for you."
    num size = 3
        slider: 0.5 to 6
        step: 0.1

    num waves = 4
        slider: 1 to 12
        step: 1

folder "Picture"
    quote "A formula: always up to date."
    num wide = size * 1.5

    quote "A curve is always seen, a point only with `show: yes`."
    y = sin(waves * x) + size
        color: blue

    point middle = (0, 0)
        show: yes
        color: red
        label: "the middle"

    "flower": [(r * cos(t), r * sin(t)) with r = size * cos(waves * t / 2) for t = [0, 0.02...6.28]]
        color: purple
