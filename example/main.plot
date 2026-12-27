# Catch the star: click it before it moves away. Every part of a Hotplot project is used here once.
# Build it from the hotplot folder with `python -m hotplot build example`, then paste graph.txt into Desmos:
# in the browser's console, Calc.setState(...).

include "game.plot"
include "drawing.plot"

# The ticker: this runs again and again. dt is the time since the last run, in milliseconds.
# moveStar writes the clock too, and nothing may be written twice in one go: so either one or the other.
ticker
    if clock > stayTime
        moveStar
    else
        clock -> clock + dt
