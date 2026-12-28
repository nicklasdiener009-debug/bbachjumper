"""Where the pictures of the piece by the brook are taken, in Blender and in Unreal alike."""

# Eye and target: north, east, metres above the ground of the map (114); then the lens in mm.
VIEWS = {
    "brook": ((2036.2, 1775.6, 1.65), (2049.0, 1788.4, 1.7), 24),
    "bank": ((2043.2, 1777.2, 1.1), (2047.0, 1784.6, .2), 30),
    "oak": ((2042.0, 1784.0, 1.65), (2047.6, 1786.7, 2.6), 24),
}

# Anywhere in the land, for valley.py: eye and target north, east, metres above the ground there; the lens.
LANDS = {
    "bank": ((2040, 1792, 1.7), (2012, 1800, .4), 24),
    "wood": ((1958, 1668, 1.7), (1985, 1705, 2), 24),
    # Stones, roots, dead wood and an ant hill on the floor of the wood.
    "wildlife": ((1933.0, 1670.0, 1.7), (1938.0, 1676.0, .1), 24),
    "moor": ((1771, 1907, 1.7), (1797, 1938, 3), 24),
    "crags": ((2035, 1601, 1.7), (2049, 1639, 2.5), 24),
    "mountain": ((2035, 1601, 6), (2075, 1620, 14), 40),
    # The mountains as a team sees them from its first yard.
    "peaks": ((1925, 1730, 26), (2700, 2560, 190), 22),
    "wall": ((2262, 1890, 4), (2300, 1998, 50), 22),
    # What stands before the first yard of the Iron Hills.
    "iron_peak": ((2150, 0, 2.5), (2950, -190, 120), 30),
    "iron_range": ((2150, 2, 2.5), (2750, 900, 110), 30),
    "above": ((2110, 1912, 1.8), (2030, 1765, 0), 28),
    "iron_hills": ((2561, -240, 1.7), (2587, -209, 2), 24),
    "stonevale": ((1415, 1899, 1.7), (1429, 1936, 2), 24),
    "dyers_meadow": ((-1076, 1865, 1.7), (-1042, 1885, 2), 24),
    "tar_marsh": ((-1956.8, -1091.7, 1.9), (-1932.0, -1067.0, .8), 24),
    "gold": ((2007.0, 1679.0, 1.75), (1998.5, 1691.5, -.4), 26),
    "iron": ((2355.0, -10.5, 1.75), (2363.5, 1.0, -.4), 26),
    "coal": ((1366.5, -468.5, 1.75), (1373.5, -459, -.4), 26),
    "copper": ((2163.5, -253.5, 1.75), (2171.5, -243, -.4), 26),
    "greatwood": ((493, -2262, 1.7), (469, -2270, 4), 20),
    # Ordinary land, with as many trees about as is usual there: what one sees on most walks.
    "meadow": ((2413, -137, 1.7), (2395, -110, 1.7), 20),
    "heath": ((1726, 731, 1.7), (1750, 750, 1.7), 20),
    "forest": ((2176.8, -278.3, 1.7), (2157.8, -256.3, 1.7), 20),
    # Over the wide land to the mountains at its end.
    "far": ((740, 2100, 1.8), (552, 2168, 9), 24),
    # Water: a wide river, the shore of the lake, a brook, and where a brook falls.
    "river": ((875.4, -1862.3, 1.7), (900, -1835, -.5), 22),
    "lake": ((769, -377.8, 1.7), (830, -372, -1), 22),
    "brook": ((1788.4, 1877.7, 1.7), (1772, 1884, -.8), 24),
    "rim": ((-905, -470, 6), (-840, -440, -2), 22),
    "rush": ((1934, 1884, 1.7), (1922, 1877, -1), 24),
    # A young oak at arm's length, others behind it.
    "young": ((2043.5, 1768.6, 1.7), (2039.7, 1766.5, 1.2), 30),
    "start": ((2024, 1778, 1.7), (1990, 1800, 2.5), 20),
    "edge": ((2169, -304.1, 1.7), (2141, -271.1, 1.7), 20),
    # Fields, pastures and a spring.
    "barley": ((1961, 253, 1.7), (1961, 269, .3), 24),
    "flax": ((1874, -176, 1.7), (1874, -160, .3), 24),
    "herbs": ((1448, -426, 1.7), (1448, -411, .2), 24),
    "poppies": ((1575, -340, 1.7), (1575, -355, .2), 24),
    "wool": ((2278, 1728, 1.7), (2278, 1734, 0), 24),
    "hides": ((1392, -409, 1.7), (1392, -398, 0), 24),
    "silk": ((-800, -2746, 1.7), (-800, -2731, .5), 24),
    "spring": ((1719, -393, 1.7), (1719, -379, 0), 24),
    # The first cave: its hill from the south, the great chamber, and the way in seen from inside.
    "cave_outside": ((1962, 2590, 2.2), (1996, 2602, 2.5), 22),
    "cave_inside": ((1996, 2603.2, 1.7), (2000, 2596, 1.6), 14),
    "cave_door": ((1975, 2599, 1.7), (1988, 2602, 1.8), 22),
    # The yard valley, where a team starts.
    "yard_south": ((2046, 1770, 1.7), (2000, 1775, .8), 22),
    "yard_north": ((2030, 1770, 1.7), (2080, 1755, 1.0), 22),
    "yard_air": ((1968, 1700, 34), (2040, 1775, 0), 26),
    "yard_west": ((2022, 1751, 2.6), (2036, 1732, 1.0), 24),
    # The Sunken Abbey, after make_files.py with its map: over the green to the church, inside it, and from the air.
    "abbey_green": ((112, 14, 1.7), (76, 0, 5), 20),
    "abbey_church": ((62, 0, 1.7), (20, 0, 4), 18),
    "abbey_above": ((190, 150, 60), (10, 0, 0), 24),
}
