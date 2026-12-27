# A small neural network that learns to move the green point P onto the red target T.
# Blue lines and squares are values below zero, yellow ones above; watch them change while it learns.

ticker
    UAll

folder "Setup/Actions"
    "Target and position"
    point T = (0.8148, -0.7468)
        show: yes
        color: "#c74440"
        pointSize: 15
        dragMode: "NONE"

    point P = (0.789, -0.7369)
        show: yes
        color: "#388c46"
        pointSize: 15
        dragMode: "NONE"

    "If T and P are less than 0.1 apart, reset the system, else go on as usual"
    action Cycle =
        if abs(T - P) < 0.1
            then RSys
        else
            UT,
            P -> P + Scale * (n2[1], n2[2])

    action UAll = Uwall, Cycle

    "A new target, position and trace"
    action RSys =
        RT,
        T -> 2 * (random(), random()) - (1, 1),
        P -> 2 * (random(), random()) - (1, 1)

    "All weights anew (the biases are among them)"
    action Rw =
        w1 -> 2 * random(ArchInit(1)) - 1,
        w2 -> 2 * random(ArchInit(2)) - 1

    action RAll = RSys, Rw

folder "Training"
    "Learning rate"
    number η = 1.57
        slider: 0.001 to 3

    number Scale = 0.2
        slider: 0 to 2

    numbers State = [T.x, T.y, P.x, P.y]

    numbers Error = Scale * φ(n2) + [P.x, P.y] - [T.x, T.y]

    "Activation function"
    fcn φ(x) = tanh(x)

    "Architecture: how many neurons each layer has"
    numbers Arch = [length(State), 5, 2]

    "How many weights a layer needs: (inputs + 1 for the bias) * neurons"
    fcn ArchInit(l) = (Arch[l] + 1) * Arch[l + 1]

folder "Weights & Neurons"
    "One list of weights a layer, as many as ArchInit says"
    numbers w1 = [-0.0125, -0.0519, -1.4245, -0.0289, 0.5752, 0.0128, 0.0428, -1.0177, 0.0283,
        1.5601, 0.2173, -1.2792, 0.0165, 1.2853, -0.0099, 0.0249, 0.0015, 1.179, 0.0086, -1.1182,
        0.609, 1.1962, 0.0061, -1.0912, 0.0143]

    numbers w2 = [0.0009, -0.5424, -0.7879, -4.2816, -1.2772, 1.6699, -0.0059, -1.9318, -3.0109,
        0.0263, 1.2052, 0.0174]

    "The neurons of layer l + 1: each is the sum of (weight * neuron before it).\nThe bias is an input that is always 1, hence join(1, s)."
    fcn n(l, s, w) =
        sum
            lower: k = 1
            upper: Arch[l] + 1
            of: w[(Arch[l] + 1) * (a - 1) + k] * join(1, s)[k]
        for a = [1...Arch[l + 1]]

    numbers n1 = n(1, State, w1)
    numbers n2 = n(2, φ(n1), w2)

folder "Gradients"
    "How much each neuron of layer l is to blame for the error behind it"
    fcn Δ(l, w, δ, n) =
        back = sum
            lower: k = 1
            upper: Arch[l + 1]
            of: δ[k] * w[(k - 1) * (Arch[l] + 1) + a + 1]  # + 1: the first weight of each neuron is its bias
        for a = [1...Arch[l]]
        φ'(n) * back

    fcn O(n, δ) =
        n[i] * δ[j]
        for
            i = [1...length(n)],
            j = [1...length(δ)]

    numbers δ2 = Scale * Error * φ'(n2)
    numbers δ1 = Δ(2, w2, δ2, n1)  # w2: the weights between layer 2 and the error

    action Uwall =
        w1 -> w1 - η * O(join(1, State), δ1),
        w2 -> w2 - η * O(join(1, φ(n1)), δ2)

folder "Trace"
    "Where P has been: the last ten places"
    points Trace = [(0.9786, 0.5581), (0.9786, 0.5581), (0.9786, 0.5581), (0.9786, 0.5581),
        (0.9786, 0.5581), (0.9786, 0.5581), (0.9786, 0.5581), (-0.9668, 0.3311), (0.1819, -0.7186),
        (0.93, -0.752)]
        show: yes
        color: "#388c46"
        points: no
        lines: yes
        lineOpacity: TS / 15
        lineWidth: 2.5
        lineStyle: "DOTTED"

    numbers TS = [1...15]
    action RT = Trace -> P + 0 * ([1...10], 1)
    action UT = Trace -> join(Trace, P)[2...]

folder "Visualization"
    "0: many colours, 1 and 2: yellow and blue"
    number VMode = 2
        slider: 0 to 2
        step: 1

    point VCenter = (4, 0)
        show: yes
        color: "#2d70b3"

    numbers Spacing = [1.2, 2.4]
    number Size = 0.3

    "The places of the neurons of layer l"
    fcn VL(l) = VCenter + ((l - 1) * Spacing[2],
        Spacing[1] * [1...Arch[l]] - Spacing[1] * (Arch[l] + 1) / 2)

    fcn Sqr(c, s) = polygon(c + (s, s), c + (s, -s), c + (-s, -s), c + (-s, s))

    "The lines from layer l to the next: t runs from 0 to 1 along each"
    fcn VW(l) =
        VL(l)[a] * t + (1 - t) * VL(l + 1)[b]
        for
            b = [1...Arch[l + 1]],
            a = [1...Arch[l]]

    "weights": join(VW(1), VW(2))
        color: CW
        lineWidth: 9

    colors CW =
        cw = join(w1[1...Arch[1] * Arch[2]], w2[1...Arch[2] * Arch[3]])
        hue =
            if VMode == 0
                then 30 * cw + 112
            else
                100 * sign(cw)
        light =
            if VMode == 2
                then 1
            else
                2 * abs(cw)
        okhsv(hue, 0.8, light)

    shapes VN = join(Sqr(VL(1), Size), Sqr(VL(2), Size), Sqr(VL(3), Size))
        show: yes
        color: CN
        fillOpacity: 1

    colors CN =
        cn = join(State, φ(n1), φ(n2))
        hue =
            if VMode == 0
                then 30 * cn + 112
            else
                100 * sign(cn)
        light =
            if VMode == 2
                then 1
            else
                2 * abs(cn)
        okhsv(hue, 0.8, light)
