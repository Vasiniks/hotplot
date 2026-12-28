quote "A shop: a table of things, one `part` for all buttons, and money that is paid out step by step."

table snack
    name      price  gain  color
    "Apple"   2      1     (red)
    "Cake"    5      3     (orange)
    "Pizza"   9      6     (green)

Game
    var money = 6
    var bought = []
    var paid = 0

    num income = 1 + total(snack.gain[bought])

    action buy(kind) =
        if money >= snack.price[kind]
            then money -> money - snack.price[kind],
            bought -> join(bought, kind)

    sequence work
        paid -> income
        money -> money + income
        wait 500 ms
        paid -> 0

quote "A button is grey, and does nothing, when it can't be used."
part button(text, place, does, usable = 1, paint = blue)
    "box": polygon(place + (-2, -0.5), place + (2, -0.5), place + (2, 0.5), place + (-2, 0.5))
        color: if usable == 1 then paint else "#999999"
        fillOpacity: 1
        click: if usable == 1 then does

    point words = place
        label: text
        labelOrientation: "center"
        color: "#ffffff"
        suppressTextOutline: yes

Drawing
    button("Apple, 2", (-5, 0), buy(snack."Apple"), usable: money >= 2, paint: red)
    button("Cake, 5", (0, 0), buy(snack."Cake"), usable: money >= 5, paint: orange)
    button("Pizza, 9", (5, 0), buy(snack."Pizza"), usable: money >= 9, paint: green)
    button("Work", (0, -3), work, usable: not work.running)

    quote "One definition draws all that was bought, in rows of ten."
    list places = [0...49][[1...50] <= bought.length]

    list plate = (mod(places, 10) - 4.5, 2 + floor(places / 10))
        show: yes
        color: snack.color[bought]
        pointSize: 18
        dragMode: "NONE"

    point moneyText = (0, 7)
        label: "Money ${money}"
        labelSize: 2
        color: black

    quote "No value, so nothing is seen, unless something was just paid."
    point paidText =
        if paid > 0
            then (0, -1.5 - work.clock / 500)
        label: "+${paid}"
        color: green
