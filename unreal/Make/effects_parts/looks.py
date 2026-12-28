"""The numbers of every effect: how many pieces its mesh has, how large it gets, and its colours.

Lengths are centimetres, times seconds. Used by Make/effects.py and by preview.py.
"""
PERIOD = 4096.0
# Metres a second, of a storm. The meshes are made as large as smoke gets in it.
STRONG_WIND = 5.0

# seconds: how long a puff lives. mouth: the opening it comes from. dense: how much it hides at most.
PUFFS = {
    # Coal and charcoal smoke from a chimney: dark and brownish, few large puffs.
    "smoke": {"count": 10, "seconds": 7.5, "mouth": 16.0, "rise": 760.0, "small": 48.0, "large": 215.0, "dense": 0.80,
              "tint": (0.185, 0.165, 0.15), "fire": (0.0, 0.0, 0.0)},
    # Quenching, boiling, tanning: white, and soon gone.
    "steam": {"count": 8, "seconds": 3.2, "mouth": 20.0, "rise": 300.0, "small": 32.0, "large": 105.0, "dense": 0.42,
              "tint": (0.92, 0.94, 0.96), "fire": (0.0, 0.0, 0.0)},
    # Crushers, mills and saws: low and brown, so that goods stay in sight.
    "dust": {"count": 6, "seconds": 2.6, "mouth": 34.0, "rise": 60.0, "small": 26.0, "large": 85.0, "dense": 0.26,
             "tint": (0.60, 0.50, 0.38), "fire": (0.0, 0.0, 0.0)},
}
FLAMES = {
    "fire": {"flames": 3, "embers": 5, "wide": 30.0, "high": 95.0, "rim": (3.2, 0.62, 0.07), "core": (7.5, 3.6, 1.05)},
}
SPARKS = {
    "sparks": {"count": 22, "fast": 330.0, "spread": 0.05, "rim": (2.4, 0.42, 0.04), "core": (14.0, 7.5, 2.6)},
}
# The clouds of burst flasks, by CloudSeen's look (crates/world/src/kit/brews.rs). One copy is one whole cloud that
# reaches `mouth`; AFFEffects makes it larger or smaller. once: it goes up and is gone, instead of staying.
CLOUDS = {
    # Smoke that hides: thick and grey.
    "cloud_smoke": {"count": 22, "seconds": 3.6, "mouth": 260.0, "rise": 110.0, "small": 110.0, "large": 190.0,
                    "once": 0.0, "dense": 0.92, "tint": (0.17, 0.175, 0.185), "fire": (0.0, 0.0, 0.0)},
    # Glue and tar: dark, heavy, hugging the ground.
    "cloud_tar": {"count": 22, "seconds": 4.4, "mouth": 270.0, "rise": 10.0, "small": 60.0, "large": 105.0,
                  "once": 0.0, "dense": 0.95, "tint": (0.030, 0.020, 0.008), "fire": (0.0, 0.0, 0.0)},
    # Cold: white-blue and low.
    "cloud_frost": {"count": 20, "seconds": 3.0, "mouth": 270.0, "rise": 45.0, "small": 70.0, "large": 140.0,
                    "once": 0.0, "dense": 0.62, "tint": (0.22, 0.52, 1.0), "fire": (0.0, 0.03, 0.09)},
    # Powder: a flash, and dirt thrown up.
    "cloud_blast": {"count": 22, "seconds": 2.2, "mouth": 210.0, "rise": 230.0, "small": 80.0, "large": 210.0,
                    "once": 1.0, "dense": 0.90, "tint": (0.34, 0.27, 0.19), "fire": (9.0, 3.6, 0.7)},
    # The noise decoy: a thin golden haze.
    "cloud_chime": {"count": 14, "seconds": 2.4, "mouth": 220.0, "rise": 170.0, "small": 30.0, "large": 80.0,
                    "once": 0.0, "dense": 0.42, "tint": (0.75, 0.48, 0.10), "fire": (0.5, 0.32, 0.06)},
    # What rises off burning ground.
    "cloud_reek": {"count": 16, "seconds": 3.6, "mouth": 220.0, "rise": 330.0, "small": 70.0, "large": 200.0,
                   "once": 0.0, "dense": 0.55, "tint": (0.09, 0.08, 0.072), "fire": (0.8, 0.22, 0.03)},
}
BLAZES = {
    "cloud_fire": {"flames": 14, "embers": 8, "mouth": 250.0, "wide": 100.0, "high": 210.0,
                   "rim": (3.2, 0.62, 0.07), "core": (7.5, 3.6, 1.05)},
}
# Around the eye. box: how far they reach in all, half to each side.
AIR = {
    "rain": {"streaks": 1900, "rings": 300, "box": 1500.0},
    "leaves": {"leaves": 240, "specks": 160, "box": 1900.0},
}

# Rings on the water around who swims. AFFPeople puts them there. reach: metres to each side, of the widest.
WATER = {
    "ripple": {"seconds": 2.6, "reach": 3.2},
}


def lives(seconds):
    """How often a puff is born before the clock starts anew: a whole number, or all of them would jump then."""
    return float(round(PERIOD / seconds))


def copies(count, level):
    """Which pieces a level still has, as (own number, how much wider): half as many each time, and larger."""
    step = 2 ** level
    kept = range(0, count, step)
    return [(n / count, 1.0 + 0.22 * level) for n in kept]
