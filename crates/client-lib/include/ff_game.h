/* The library that an engine loads holds the running game (ff_client.h), the menus (ff_menus.h)
 * and what stands here: the factories of the running game, ready to draw.
 *
 * The rules of ff_client.h hold for every function that takes an FfClient.
 */
#ifndef FF_GAME_H
#define FF_GAME_H

#include "ff_client.h"
#include "ff_draw.h"
#include "ff_menus.h"
#include "ff_weather.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Builds something around the player before the first picture, to film or to test. Only without a
 * server, right after ff_open. `text` is JSON; everything outside of "yard" is ignored:
 *   {"yard": {"ahead": 45, "steps": [
 *     {"build": "chest", "as": "ore", "east": -3, "north": 1, "up": 0, "turn": 0},
 *     {"build": "hearth", "as": "hearth", "east": -3, "north": 8},
 *     {"line": "belt_1", "from": "ore.1", "to": "hearth.0"},
 *     {"recipe": "iron_bar", "in": "hearth"},
 *     {"put": "iron_ore", "in": "ore", "amount": 300},
 *     {"go": true, "east": 6, "north": 0},
 *     {"stand": "village", "east": 0, "north": -9},
 *     {"outline": "chest", "east": 2, "north": 2, "turn": 0, "fitted": {"plank": 8}},
 *     {"logs": "oak_log", "amount": 8, "seconds": 60, "from": {"east": 0, "north": 5}, "to": {"east": 90, "north": 5}}]}}
 * Metres from the player's feet, and `up` from the ground; `turn` in quarters. "ore.1" is an opening:
 * its place in the content's list, from 0. "go" walks straight there, because a wish is refused from too far away;
 * "stand" puts the player beside the first such place of the map ("map": its middle), and later steps count from there.
 * "outline" shows something half raised by hand, "logs" a load that floats down a river; both are only for the eye.
 * Every step is an ordinary wish and can be refused as such;
 * what has been built before that stays. In the end the game runs `ahead` seconds.
 * ff_draw shows what was built, but it isn't told in FfFrame.built.
 * FF_OK, or FF_BAD_CALL, and then `why` (may be NULL) says for a person what is wrong. */
int32_t ff_prepare(FfClient *client, const char *text, char *why, size_t why_size);

/* ff_draw and its two companions are there. */
#define FF_CLIENT_DRAWS 1

/* Once, before the first ff_draw: the marks of all models, as crates/drawing/src/marks.rs explains.
 * The name of a model is the text id of what it shows, such as "hearth"; "belt_leg" stands under
 * belts. What has no model isn't drawn, see ff_draw_missing. Called again, everything comes anew.
 * FF_OK, or FF_BAD_CALL when the text can't be read. */
int32_t ff_draw_models(FfClient *client, const char *marks);

/* What there is to draw now. Call it after every ff_update, once: batches come only when they have
 * changed. What is near comes at once, far squares spread over several pictures. Goods are drawn
 * within 80 m of the player. NULL before ff_draw_models.
 * Valid until the next ff_draw, ff_draw_models or ff_close. */
const FfDraw *ff_draw(FfClient *client);

/* Holds a machine this many metres above its place while it is put down or taken away. 0: it
 * stands. Less than 0: it is hidden. */
int32_t ff_draw_raise(FfClient *client, uint32_t entity, float metres);

/* For the log: the text id of something that was built and has no model, each once. NULL: no more.
 * Valid until the next call. */
const char *ff_draw_missing(FfClient *client);

/* The menus of ff_menus.h on the running game: what they show is asked from `client`, what is
 * clicked is sent to it, and why something was refused they show by themselves. Everything else
 * goes as ff_menus.h says. Close them before the client, and use both from the same thread.
 * NULL when `version` is not FFM_VERSION. */
FfmMenus *ffm_open_game(uint32_t version, FfClient *client);

/* What comes before the game: the player's worlds, the way into one, and the server of a world of
 * their own, which runs inside this library. All from one thread. In this order:
 *   start = ff_start_open(...); menus = ffm_open_start(..., start);
 *   once a picture: ff_start_update. When it gives a game, close the menus and play: open new ones
 *   with ffm_open_game. When those tell {"home": true}: close them, then ff_close the game,
 *   then ff_start_leave, and open the menus of the start again.
 * In the end the same, with ff_start_close instead of ff_start_leave. */
typedef struct FfStart FfStart;

typedef struct FfStartHow {
    uint32_t size;
    const char *folder; /* of the player: their worlds, and the secrets that prove who they are */
    const uint8_t *map; /* as in FfOpen */
    size_t map_size;
    const uint8_t *round_map; /* as in FfOpen */
    size_t round_map_size;
    const FfRoundMap *round_maps; /* additional packs, in gate order */
    size_t round_map_count;
} FfStartHow;

/* `version` is FF_CLIENT_VERSION. NULL, and then `why` (may be NULL) says for a person what is wrong. */
FfStart *ff_start_open(uint32_t version, const FfStartHow *how, char *why, size_t why_size);

/* The menus of the start. `version` is FFM_VERSION. */
FfmMenus *ffm_open_start(uint32_t version, FfStart *start);

/* Goes straight in, without the menus, for a run by itself: into the player's own world that was played last,
 * or a new one. FF_OK, or FF_BAD_CALL. ff_start_update gives the game, as after a click. */
int32_t ff_start_first(FfStart *start);
/* Lets time pass. Once the player is in a world: its game, which the caller closes. Else NULL.
 * What stands around the player is told as FfFrame.built of the first ff_update, as always.
 * Go on calling it during the game: it does nothing then. */
FfClient *ff_start_update(FfStart *start, uint64_t microseconds);

/* Joins the world of an invitation, as the menus of the start do with a line that was pasted. For a
 * friend's invitation through the store. Only before a game, or after ff_start_leave: a running one
 * is left and closed first. ff_start_update gives the game. FF_OK, or FF_BAD_CALL: not an invitation. */
int32_t ff_start_join(FfStart *start, const char *invitation);

/* Friends through a store's network (Steam), which carries datagrams by the players' numbers. All
 * ff_tunnel_open when the store is there, with our own number
 * (0: gone). Every picture: give what came from a friend to ff_tunnel_arrived, and send what
 * ff_tunnel_take gives, until it returns 0. These two may also come from a thread of their own. `into` should hold 2048 bytes; the number returned is how
 * many were put there, for `friend`. Send them unreliable and at once. */
void ff_tunnel_open(uint64_t me);
void ff_tunnel_arrived(uint64_t from, const uint8_t *bytes, size_t size);
size_t ff_tunnel_take(uint64_t *to, uint8_t *into, size_t room);

/* The line that lets a friend into the world we are in, as the menus copy it, for the store's
 * invitation. 1 and `into` holds it; 0 when there is none to give. */
int32_t ff_invite_line(FfClient *client, char *into, size_t room);

/* During the game: 1 when the player's own world has stopped by itself, and then `why` says for a
 * person what happened; only once. Else 0, or FF_BAD_CALL. After the game the menus say it. */
int32_t ff_start_problem(FfStart *start, char *why, size_t why_size);

/* The next thing that went wrong inside the library, for the engine's log: 1 when `why` holds one,
 * else 0. It is noted in errors.txt in the player's folder too. */
int32_t ff_error_take(char *why, size_t why_size);

/* Out of the world. The player's own is saved and stops in the background. Only ff_start_close waits
 * for that, which can take a few seconds. */
void ff_start_leave(FfStart *start);
void ff_start_close(FfStart *start);

/* Sound. Two handles, because two threads need them: FfSound belongs to the thread of the game,
 * FfSpeaker to the one that fills the sound card. Neither waits for the other.
 * All sounds are made when it opens, which takes about a second: open it beside loading. */
typedef struct FfSound FfSound;
typedef struct FfSpeaker FfSpeaker;

typedef struct FfHears {
    uint32_t size;
    float seconds; /* since the last call */
    FfPoint eye;   /* metres, as everywhere */
    float turn;    /* where it looks, radians clockwise from north */
    float wind, night; /* 0 to 1 each. Below 0, here and for rain: as the sky of the world has it */
    float all, people, factory, around, menus; /* volumes, 0 to 1 each */
    float rain;                                /* 0 to 1 */
    float music;                               /* volume, 0 to 1 */
    uint32_t scene;                            /* 1: the main menu is shown; else 0 */
    float voices;                              /* volume of what other players say. 0: the server sends none */
    uint32_t others;                           /* 1: people of other teams nearby are heard, and hear this player */
} FfHears;

/* NULL when it can't be made. Close both. */
FfSound *ff_sound_open(FfSpeaker **speaker);

/* Once a picture, after ff_update and ff_draw. It plays what the frame tells, such as refusals, crafting,
 * unlocks and doors, so the engine plays no sound for those. FF_OK or FF_BAD_CALL. */
int32_t ff_sound_hear(FfSound *sound, FfClient *client, const FfHears *now);

/* What the microphone gave since the last call: `count` numbers, all channels of a moment after another,
 * `rate` moments a second. Call it once a picture while `talking`, and once with 0 when the player lets go of
 * the key. 2 instead of 1: the microphone test, the player hears themselves and nothing is sent. Without a call
 * nothing is ever sent. FF_OK, FF_NO_SUCH_THING when there was only silence for a
 * second (the microphone is off or not allowed), or FF_BAD_CALL. */
int32_t ff_sound_speak(FfSound *sound, FfClient *client, const float *samples, size_t count, uint32_t channels,
                       uint32_t rate, uint32_t talking);

/* Something that only the engine knows of, such as "menu_press" or "swing_axe"; the names are in
 * crates/sound/data/sounds.json, or "Screen.Map" and the like as in events.json. `at` NULL: not at a place. `strength` 1 is usual.
 * FF_OK, FF_NO_SUCH_THING or FF_BAD_CALL. */
int32_t ff_sound_play(FfSound *sound, const char *name, const FfPoint *at, float strength);

/* The next samples at 48,000 a second, left and right in turn: 2 * frames numbers. Never waits. */
void ff_speaker_fill(FfSpeaker *speaker, float *samples, uint32_t frames);

void ff_sound_close(FfSound *sound);
/* Only when the sound card has stopped asking. */
void ff_speaker_close(FfSpeaker *speaker);

/* The sky at the moment that is drawn. It comes from the tick alone, so every player has the same.
 * Set `out->size` first. `held` is NULL in the game. For films it holds something still, or lets days pass faster:
 * "hour=18.5,rain=0.6" or "from=5,speed=60"; it knows hour, from, speed, cloud, rain, fog,
 * wind, wind_to and wet. FF_OK or FF_BAD_CALL. */
int32_t ff_weather(FfClient *client, const char *held, FfWeather *out);

/* Which chests of the big map stand empty near the player: puts where each stands into `at`,
 * at most `room`, and returns how many it put there. */
size_t ff_empty_chests(FfClient *client, FfPos *at, size_t room);

/* A tree that was felled or a rock that was broken: the place of its foot, as in FfThing, and where it fell to in
 * parts of a turn, 0 north, 0.25 east. */
typedef struct FfFallen {
    FfPos at;
    float turn;
} FfFallen;

/* Those near the player, at most 600 m off, in rising order of x, then y, then z: puts at most `room` into `list` and
 * returns how many there are. One that is near when it comes in falls just now; one that is no longer there stands
 * again. */
size_t ff_fallen(FfClient *client, FfFallen *list, size_t room);

/* A square of grass, 8 m wide, that burns or is burnt: its middle on the land, how high the flames are from 0 to 1, and
 * how black the ground is from 0 to 1. */
typedef struct FfBurnt {
    FfPos at;
    float heat, black;
} FfBurnt;

/* Those near the player at the moment that is drawn, at most 400 m off, in rising order of x, then z: puts at most
 * `room` into `list` and returns how many there are. */
size_t ff_burnt(FfClient *client, FfBurnt *list, size_t room);

/* A rock of a rockfall, at the moment that is drawn: its middle, which way it rolls in parts of a turn, 0 north and
 * 0.25 east, how far it has turned over that way in parts of a turn, how large it is across in metres, and how fast it
 * goes in metres a second: 0 when it lies. */
typedef struct FfRock {
    FfPos at;
    float heading, roll, size, speed;
} FfRock;

/* All that roll or lie near the player: puts at most `room` into `list` and returns how many there are. A rock can
 * change its place in the list from one picture to the next. */
size_t ff_rocks(FfClient *client, FfRock *list, size_t room);

/* The halls of an expedition that fill with water at the moment that is drawn: puts two opposite corners of each into
 * `at`, both as high as the water stands there now, and returns how many halls it put there. `room` counts corners. */
size_t ff_floods(FfClient *client, FfPos *at, size_t room);

/* The rich ore deep down that the own team has found, which is not in FfLand.ores: puts at most `room` into `list` and
 * returns how many there are. `number` stays the same for each and is none of those of FfLand.ores. */
size_t ff_lodes(FfClient *client, FfOre *list, size_t room);

/* What keeps the rain off around a place: `cells` by `cells` squares of `cell` millimetres, at most 128, from the
 * south-west corner on. `heights` gets the highest roof or land in the middle of each, in metres above nought: first
 * the southernmost row, each from west to east. For the eye only; the game's rules don't know it. */
typedef struct FfCover {
    uint32_t size;
    int32_t east, north; /* the south-west corner in millimetres */
    int32_t cell;
    uint32_t cells;
    float trees; /* comes back: the share of it that is forest */
} FfCover;

/* Fill in everything but `trees` first. Buildings count from the first ff_draw on. FF_OK or FF_BAD_CALL. */
int32_t ff_cover(FfClient *client, FfCover *about, float *heights);

/* The light that no sun ray brings: how much of the sky each place around the eye sees, and how much sunlight comes
 * back to it from what stands there. FF_SHADE_LEVELS boxes of cells lie in each other, with cells of 1, 4 and 16
 * metres, each FF_SHADE_WIDE cells to the east and to the north and FF_SHADE_HIGH up. */
enum { FF_SHADE_LEVELS = 3, FF_SHADE_WIDE = 96, FF_SHADE_HIGH = 40 };

typedef struct FfShade {
    uint32_t size;
    uint32_t level;  /* comes back: 0 has the smallest cells */
    FfPoint eye;     /* fill in, in metres */
    float sun[3];    /* fill in: the direction to sun or moon, east, up and north, of length 1 */
    float cell;      /* comes back, as all below: metres */
    FfPoint corner;  /* the south-western corner, below */
    /* Four bytes for each cell, first from west to east, then north, then up: where the light comes from (east, up
     * and north, 128 for nowhere), and how much there is. Valid until the next ff_shade, ff_draw_models or ff_close. */
    const uint8_t *sky;  /* 255: as much as under the open sky */
    const uint8_t *back; /* 255: all around lies in full sun */
} FfShade;

/* Once a frame, after ff_draw_models. It is worked out beside the game, one box at a time, when the eye has gone on, the
 * sun has turned or something was built. 1 when a box is new, 0 when nothing is, FF_BAD_CALL. */
int32_t ff_shade(FfClient *client, FfShade *shade);

#ifdef __cplusplus
}
#endif
#endif
