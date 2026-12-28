quote "Catch the star: click it before it moves away. The order of the files is the order things are drawn in."
include "game.plot"
include "drawing.plot"

quote
    "This runs again and again; dt is the milliseconds since the last run.
    moveStar writes the clock too, and nothing may be written twice in one go: so either one or the other."
ticker
    if clock > stayTime
        moveStar
    else
        clock -> clock + dt
