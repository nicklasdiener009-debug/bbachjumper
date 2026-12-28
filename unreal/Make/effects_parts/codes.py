"""The pieces of shader code of fire, smoke and weather, with what goes into and comes out of each.

They use only words that HLSL and GLSL share after a few names are exchanged, so that preview.py shows them
without Unreal: no numbers without a point, no vector made from one number, no texture inside.
"""
from pathlib import Path

HERE = Path(__file__).resolve().parent
EYE = {"Right": "float3", "Up": "float3"}
AROUND = {"Time": "float", "Eye": "float3", "Box": "float", "Wind": "float2"}

NODES = {
    "puff": {"in": {"Corner": "float2", "Own": "float", "Wide": "float", "I": "float4", "Time": "float", **EYE,
                    "Wind": "float2", "Lives": "float", "Mouth": "float", "Rise": "float", "Small": "float", "Large": "float"},
             "out": {"Old": "float", "Fade": "float", "Side": "float"}},
    "puff_place": {"in": {"Corner": "float2", "Old": "float", "Side": "float"},
                   "out": {"NextX": "float", "NextY": "float", "Between": "float"}},
    "puff_light": {"in": {"Picture": "float4", "Old": "float", "Fade": "float", "Side": "float", **EYE, "Ahead": "float3",
                          "ToSun": "float3", "Sun": "float3", "Sky": "float3", "Tint": "float3", "Fire": "float3",
                          "Dense": "float", "Near": "float"},
                   "out": {"Cover": "float"}},
    "flame": {"in": {"Corner": "float2", "Own": "float", "Ember": "float", "I": "float4", "Time": "float", **EYE,
                     "Wind": "float2", "Wide": "float", "High": "float"},
              "out": {"Moment": "float", "Shine": "float", "Side": "float"}},
    "flame_place": {"in": {"Corner": "float2", "Moment": "float", "Side": "float"},
                    "out": {"NextX": "float", "NextY": "float", "Between": "float"}},
    "flame_light": {"in": {"Heat": "float", "Corner": "float2", "Ember": "float", "Shine": "float", "Rim": "float3",
                           "Core": "float3", "Near": "float"},
                    "out": {"Cover": "float"}},
    "cloud": {"in": {"Corner": "float2", "Own": "float", "Wide": "float", "I": "float4", "Time": "float", **EYE,
                     "Wind": "float2", "Lives": "float", "Mouth": "float", "Rise": "float", "Small": "float", "Large": "float",
                     "Once": "float"},
              "out": {"Old": "float", "Fade": "float", "Side": "float"}},
    "blaze": {"in": {"Corner": "float2", "Own": "float", "Ember": "float", "I": "float4", "Time": "float", **EYE,
                     "Wind": "float2", "Wide": "float", "High": "float", "Mouth": "float"},
              "out": {"Moment": "float", "Shine": "float", "Side": "float"}},
    "spark": {"in": {"Corner": "float2", "Own": "float", "I": "float4", "Time": "float", "Ahead": "float3",
                     "Fast": "float", "Spread": "float"},
              "out": {"Heat": "float"}},
    "spark_light": {"in": {"Corner": "float2", "Heat": "float", "Rim": "float3", "Core": "float3"}, "out": {}},
    "rain_spot": {"in": {"Own": "float", "Ring": "float", **AROUND, "Snow": "float"}, "out": {}},
    "rain": {"in": {"Corner": "float2", "Own": "float", "Ring": "float", **AROUND, "Snow": "float", **EYE, "Much": "float",
                    "Spot": "float3", "Top": "float"},
             "out": {"Seen": "float", "Age": "float", "Flake": "float"}},
    "rain_light": {"in": {"Corner": "float2", "Ring": "float", "Seen": "float", "Flake": "float", "Sun": "float3", "Sky": "float3"},
                   "out": {"Cover": "float"}},
    "leaf_spot": {"in": {"Own": "float", "Kind": "float", **AROUND}, "out": {}},
    "leaf": {"in": {"Corner": "float2", "Own": "float", "Kind": "float", "Time": "float", "Eye": "float3", "Box": "float", **EYE,
                    "Much": "float", "Spot": "float3", "Top": "float"},
             "out": {"Seen": "float", "Shade": "float"}},
    "leaf_light": {"in": {"Corner": "float2", "Kind": "float", "Seen": "float", "Shade": "float", "Turned": "float",
                          "Sun": "float3", "Sky": "float3"},
                   "out": {"Cover": "float"}},
    "ripple": {"in": {"Corner": "float2", "I": "float4", "Time": "float", "Lasts": "float"},
               "out": {"Old": "float", "Strong": "float", "Own": "float"}},
    "ripple_light": {"in": {"Corner": "float2", "Old": "float", "Strong": "float", "Own": "float", "Sun": "float3", "Sky": "float3"},
                     "out": {"Cover": "float"}},
}


def code(name):
    return (HERE / f"{name}.hlsl").read_text("utf-8")


def function(name):
    """As Unreal makes it out of a Custom node: the inputs as arguments, every further output as one too."""
    node = NODES[name]
    words = [f"{kind} {pin}" for pin, kind in node["in"].items()] + [f"inout {kind} {pin}" for pin, kind in node["out"].items()]
    return f"float3 fx_{name}({', '.join(words)})\n{{\n{code(name)}\n}}\n"
