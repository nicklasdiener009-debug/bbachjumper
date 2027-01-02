/* Day, night and weather of the running game, the same for every player at the same moment.
 * The Rust side is crates/client-lib/src/weather.rs; keep both alike. */
#ifndef FF_WEATHER_H
#define FF_WEATHER_H

#include <stdint.h>

/* FfWeather.kind: what the weather is becoming */
enum { FF_FAIR = 0, FF_CLOUDY = 1, FF_MIST = 2, FF_RAIN = 3, FF_STORM = 4 };

/* Shares go from 0 to 1. Angles are degrees, directions clockwise from north. */
typedef struct FfWeather {
    uint32_t size;
    uint32_t kind;
    uint32_t day; /* since the world began */
    float hour;   /* 0 to 24 */
    float sun_height, sun_from; /* above the horizon, and where it stands */
    float moon_height, moon_from;
    float night; /* 0 by day, in between while it dawns */
    float cloud, rain, fog, wind;
    float wind_to; /* where it blows to */
    float wet;     /* the ground: wet in a minute, dry in about six */
    float dry, turned, snow; /* the season on the land: dried grass, turned leaves, lying snow */
    float river;             /* how high the rivers run: -1 low, 0 as usual, 1 high */
} FfWeather;

#endif
