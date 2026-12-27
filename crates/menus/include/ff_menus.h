/* The menus for engines that don't speak Rust.
 *
 * Once a frame: tell what the player did (ffm_mouse, ffm_button, ffm_wheel, ffm_key, ffm_text),
 * call ffm_frame, take its patches, paint its parts in order.
 *
 * Painting: colours are premultiplied with their alpha and mixed as they are, without turning
 * them into linear light: new = part + old * (1 - alpha), part = texture * vertex colour.
 * Textures are read smoothly and stop at their edge.
 *
 * Rules:
 * - A handle is used by one thread at a time.
 * - What you pass in is only read during the call.
 * - What ffm_frame gives is valid until the next call with that handle.
 * - Handles may be NULL: then nothing happens and the answer is 0 or NULL.
 * - Places are in pixels from the top left of the window. Texts are UTF-8 and end with a zero.
 */
#ifndef FF_MENUS_H
#define FF_MENUS_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define FFM_VERSION 1

typedef struct FfmMenus FfmMenus;

/* Who answers the menus: the questions and wishes of crates/screens/README.md, as JSON.
 * An answer must stay valid until the next call; NULL counts as "nothing known". */
typedef struct FfmDoor {
    void *with; /* handed back in each call */
    const char *(*ask)(void *with, const char *question);
    const char *(*send)(void *with, const char *wish);
} FfmDoor;

typedef struct FfmVertex {
    float x, y;
    float u, v;
    uint8_t r, g, b, a;
} FfmVertex;

/* Triangles with one texture, cut off outside of the rectangle. */
typedef struct FfmPart {
    uint64_t texture;
    int32_t left, top, right, bottom;
    const FfmVertex *vertices;
    size_t vertex_count;
    const uint32_t *indices;
    size_t index_count;
} FfmPart;

/* A new texture (whole = 1) or a piece of one that changed. 4 bytes a pixel: blue, green, red, alpha. */
typedef struct FfmPatch {
    uint64_t texture;
    uint32_t whole;
    uint32_t x, y, width, height;
    uint32_t reserved;
    const uint8_t *pixels;
} FfmPatch;

/* Something to build that the player takes in hand: kind and id as in `Want::Hold`. */
typedef struct FfmHold {
    const char *kind;
    const char *id;
} FfmHold;

typedef struct FfmPicture {
    const FfmPatch *patches; /* before painting */
    size_t patch_count;
    const FfmPart *parts;
    size_t part_count;
    const uint64_t *gone; /* textures to forget, after painting */
    size_t gone_count;
    const FfmHold *holds;
    size_t hold_count;
    uint32_t open; /* 1 while a screen is open: it wants mouse and keys, and the body stands still */
    uint32_t reserved;
} FfmPicture;

/* What the display during play shows. Any text may be NULL. */
typedef struct FfmPlay {
    const FfmHold *slots; /* what the number keys take in hand, in their order */
    size_t slot_count;
    FfmHold held;
    const char *hint; /* one line of help */
    uint32_t hint_is_bad;
    float taking; /* how far taking away is, 0 to 1 */
} FfmPlay;

enum { FFM_LEFT = 0, FFM_RIGHT = 1, FFM_MIDDLE = 2 };

/* Letters are their capital in ASCII: 'A' to 'Z', and digits '0' to '9'. */
enum {
    FFM_ENTER = 1, FFM_ESCAPE, FFM_TAB, FFM_BACKSPACE, FFM_DELETE, FFM_ARROW_LEFT, FFM_ARROW_RIGHT,
    FFM_ARROW_UP, FFM_ARROW_DOWN, FFM_HOME, FFM_END, FFM_PAGE_UP, FFM_PAGE_DOWN, FFM_SPACE
};
/* A sum of these. FFM_COMMAND is Cmd on a Mac and Ctrl elsewhere. */
enum { FFM_SHIFT = 1, FFM_COMMAND = 2, FFM_ALT = 4 };

uint32_t ffm_version(void);

/* `door` is copied. NULL when `version` is not FFM_VERSION or a function is missing. */
FfmMenus *ffm_open(uint32_t version, const FfmDoor *door);
/* The menus on a made-up game, to look at them: `root` is the folder of the repository. */
FfmMenus *ffm_open_sample(uint32_t version, const char *root);
void ffm_close(FfmMenus *menus);

/* "build_menu", "bag", "stage", "health", "notebook", "overview", "map", "planner", "settings", "raid",
 * "raid_report", "start" (the main menu before any world), or about an entity "machine", "chest" (tanks too) or "wall_store".
 * "slot" with a number from 0 is no screen: its key was pressed during play. Goods ("item") come into the hand, and a
 * drawn weapon goes away for what is built, which the engine takes in hand itself. Gives 0 when there is no such screen. */
uint32_t ffm_show(FfmMenus *menus, const char *screen, uint64_t about);
/* Back to the display during play. */
void ffm_hide(FfmMenus *menus);
/* Shows for a moment why something was refused, by its word in crates/api such as "no_room". */
void ffm_refuse(FfmMenus *menus, const char *why);
void ffm_play(FfmMenus *menus, const FfmPlay *play);
/* What the player can set and which key does what, as JSON. Gives 0 when it isn't of this form:
 *   {"values": {"view": 94, "mouse": 100, "camera": 100, "upside_down": false},
 *    "keys": {"move_forward": "W", "bag": "I", ...},
 *    "names": {"move_forward": "W", "bag": "I", ...}, "taken": ["One", "Up", ...]}
 * view: degrees from left to right, 70 to 120. mouse: percent, 20 to 400. camera: percent of the
 * movement while walking. sound, machines: how loud everything and the factory are, percent.
 * text: size of the menus, 80 to 115 percent, carried out here. keys: what is
 * written on them. names: your own names for the same keys, as you give them to ffm_pressed; an
 * action that isn't in it keeps its key, and so does the one on "Escape". taken: keys that no
 * action can get. The actions are the settings.key.* of text/settings.json. Leave out what
 * doesn't work yet: the page shows only what is given. */
uint32_t ffm_settings(FfmMenus *menus, const char *settings);
/* What else happened in the last frames, oldest first and each once, as JSON; NULL when that was all:
 *   {"slot": 0, "kind": "item", "id": "stone_axe"}  this quick slot, from 0, holds that from now on: "item" or a
 *                                kind of FfmHold; empty: nothing. Keep it, and tell it with ffm_play
 *   {"set": "view", "to": 100}   the player changed a setting; carry it out and keep it
 *   {"keys": {"bag": "K", ...}}  these actions got another key, by its name; keep it, and tell what
 *                                is written on it with ffm_settings
 *   {"usual_keys": true}         every action gets its first key and button back; tell them with ffm_settings
 *   {"pad": {"jump": "Gamepad_FaceButton_Left", ...}}  these actions got another button, "Hold+" before it
 *                                when the right face button is held with it; keep it, tell it as "pad"
 *   {"leave": true}              the player leaves the game
 *   {"home": true}               back to the main menu, the screen "start"
 *   {"paste": true}              pass the text of the clipboard to ffm_paste
 *   {"copy": "text"}             put this into the clipboard
 * Valid until the next call of ffm_news. */
const char *ffm_news(FfmMenus *menus);

/* What {"paste": true} asked for. */
void ffm_paste(FfmMenus *menus, const char *text);

/* A key or mouse button went down, by your name for it. 1: the settings waited for it, so don't pass it
 * on. Call it before ffm_key and ffm_button, for every key, while a screen is open. */
uint32_t ffm_pressed(FfmMenus *menus, const char *key);
/* The settings wait for a key for this action, as after a click on it. 0 when it can't change, or when
 * the settings aren't open. */
/* 1 when a controller was used last, 0 for keyboard and mouse: the screens write the buttons of the one
 * that is in use, and with a controller show what its buttons do and letters to point at. Buttons that the
 * menus handle themselves go to ffm_pressed with Unreal's names, such as "Gamepad_LeftShoulder". */
void ffm_pad(FfmMenus *menus, uint32_t pad);
uint32_t ffm_change_key(FfmMenus *menus, const char *action);

void ffm_mouse(FfmMenus *menus, float x, float y);
void ffm_mouse_gone(FfmMenus *menus);
void ffm_button(FfmMenus *menus, uint32_t button, uint32_t down);
/* In notches, up is positive. */
void ffm_wheel(FfmMenus *menus, float notches);
void ffm_key(FfmMenus *menus, uint32_t key, uint32_t down, uint32_t with);
void ffm_text(FfmMenus *menus, const char *text);

/* `seconds` since the start. */
const FfmPicture *ffm_frame(FfmMenus *menus, uint32_t width, uint32_t height, double seconds);

#ifdef __cplusplus
}
#endif
#endif
