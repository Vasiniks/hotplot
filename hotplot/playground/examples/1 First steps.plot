# Change something: the graph on the right follows as you type.

folder "Try these"
    # Options stand underneath, one a line. The word in front says what a name is: Tidy up writes it for you.
    number size = 3
        slider: 0.5 to 6
        step: 0.1

    number waves = 4
        slider: 1 to 12
        step: 1

folder "Picture"
    # A formula: always up to date.
    number wide = size * 1.5

    # A curve is always seen, a point only with `show: yes`.
    y = sin(waves * x) + size
        color: blue

    point middle = (0, 0)
        show: yes
        color: red
        label: "the middle"

    "flower": [(r * cos(t), r * sin(t)) with r = size * cos(waves * t / 2) for t in [0, 0.02...6.28]]
        color: purple
