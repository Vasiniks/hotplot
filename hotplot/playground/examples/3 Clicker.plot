folder "Shop"
    number coins = 0
    number helpers = 0

    number price = round(10 * 1.3^helpers)
    number wholeCoins = floor(coins)
    number canBuy = coins >= price

    action earn =
        coins -> coins + 1

    action hire =
        if canBuy
            coins -> coins - price
            helpers -> helpers + 1

folder "Drawing"
    "coin": polygon([(3 * cos(t) - 4, 3 * sin(t)) for t in [0, 0.1...6.3]])
        color: orange
        fillOpacity: 0.8
        click: earn

    "helper button": polygon((1, -1), (8, -1), (8, 1), (1, 1))
        color: green
        fillOpacity: if canBuy then 0.8 else 0.2
        click: hire

    # ${name} puts a value into a label.
    point coinText = (-4, 0)
        label: "${wholeCoins} coins"
        color: black
        labelSize: 2

    point buyText = (4.5, 0)
        label: "Helper: ${price} coins"
        color: black
        labelSize: 1.5

    point helperText = (4.5, 2)
        label: "${helpers} helpers"
        color: black
        labelSize: 1.5

# Each helper earns one coin a second.
ticker
    coins -> coins + helpers * dt / 1000
