quote "A part is written once and used often. A sequence happens step by step."

var money = 4
var popup = 0
var lamp = 1

part button(text, place, does, paint = blue)
    point spot = place
        show: yes
        label: text
        color: paint
        pointSize: 14
        click: does

button("Pay me", (-4, -3), pay)
button("Buy (3)", (0, -3), if money >= 3 then money -> money - 3)
part light = button("Lights", place: (4, -3), does: blink, paint: orange)

quote "with its name, a use can be asked for what stands in it"
"above the button": polygon(light.spot + (-0.5, 1), light.spot + (0.5, 1), light.spot + (0, 2))
    color: if blink.running then orange else black
    fillOpacity: lamp

"Things that take time"
    sequence pay
        popup -> 1
        money -> money + 1
        wait 300 ms
        popup -> 2
        money -> money + 2
        wait 600 ms
        popup -> 0

    sequence blink
        repeat: money > 3
        lamp -> 0.2
        wait 0.3 s
        lamp -> 1
        wait 0.3 s

point purse = (0, 2)
    label: "money ${money}"

point plus =
    if popup > 0
        then (0, 3 + popup / 4)
    label: "+${popup}"
    color: orange
