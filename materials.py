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

# Fictional reagents and their products. Keep the granular range contiguous.
ORE, GOLD, SPORE, FROST, FLOAT, SPARK, ELIXIR, GEL, ETCH = range(10, 19)
COLORS.extend(
    [
        "#ed789a",
        "#ffea42",
        "#a2dc45",
        "#97e5ff",
        "#c697ff",
        "#ff624b",
        "#ff4db4",
        "#24ce85",
        "#d7f345",
    ]
)
