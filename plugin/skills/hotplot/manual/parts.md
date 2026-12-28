# Parts: written once, used often

```
var money = 9

part button(text, place, does, usable = yes, paint = blue)
    "box": polygon(place + (-1, 0), place + (1, 0), place + (1, 0.8), place + (-1, 0.8))
        color: if usable == 1 then paint else "#999999"
        fillOpacity: 1
        click: if usable == 1 then does

    point words = place + (0, 0.4)
        label: text
        labelOrientation: "center"
        color: "#ffffff"
        suppressTextOutline: yes

button("Buy", (-2, -3), money -> money - 3, usable: money >= 3)
part sell = button("Sell", place: (2, -3), does: money -> money + 2)

point arrow = sell.words + (0, 1)
    show: yes
    color: red
```

Every use puts the lines of the part there, with its own names filled in.

- **It can be given** a value, an action (`money -> money - 3`, or a name), a text for a label or title, a color, and the name of a variable it writes to, of a function, a table or a record.
- **In order, or by name** with a colon, first those in order. A value with `= ...` may be left out; it may use those before it: `far = gap * 2`.
- **With a name** (`part sell = ...`) what stands in it can be reached: `sell.words`. In the graph that is called `sellWords`; without a name, `button1Words`.
- **It can hold** everything but `ticker`, `include` and `raw`: its own variables, a folder, a `when`, a `sequence`, other parts (`pair.left.spot`).
- Names never mix: a `k` in the part and a `k` in a given value stay two things.

A function is for one value; a part for several things that belong together. For many equal things, one definition with a list is faster than many uses of a part.
