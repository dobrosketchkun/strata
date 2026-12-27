"""Particle IDs are independent of the toolbar order."""

WATER, SAND, OIL, FIRE, SMOKE, STEAM, GAS, LAVA, SNOW, BURNING = range(10)
COLORS = [
    "#45bafa",
    "#f4c05d",
    "#bc94ed",
    "#ff873c",
    "#98a4b7",
    "#c5effa",
    "#96d562",
    "#fa4930",
    "#e9f5ff",
    "#ffbf38",
]
LIFETIMES = {
    FIRE: (1.6, 2.8),
    SMOKE: (24.0, 38.0),
    STEAM: (9.0, 15.0),
    BURNING: (3.0, 5.0),
}
