/* Uses the menus as an engine would, on the sample game: finds a building, takes it in hand,
 * looks into a machine. The argument is the folder of the repository.
 * Exit code 0 when all went well. */
#include "../../include/ff_menus.h"
#include <stdio.h>
#include <string.h>

#define CHECK(what)                                            \
    do {                                                       \
        if (!(what)) {                                         \
            fprintf(stderr, "line %d: %s\n", __LINE__, #what); \
            return 1;                                          \
        }                                                      \
    } while (0)

#define MOST 64
static double now;
static struct { uint64_t id; uint32_t width, height; } known[MOST];
static size_t known_count;
static uint8_t seen; /* keeps the reading of every byte from being left out */

static int find(uint64_t id) {
    for (size_t i = 0; i < known_count; i++)
        if (known[i].id == id) return (int)i;
    return -1;
}

/* One frame of 1280 x 720. NULL when something in it doesn't fit together. */
static const FfmPicture *frame(FfmMenus *m) {
    now += 1.0 / 60.0;
    const FfmPicture *p = ffm_frame(m, 1280, 720, now);
    if (p == NULL) return NULL;
    for (size_t i = 0; i < p->patch_count; i++) {
        const FfmPatch *a = &p->patches[i];
        int at = find(a->texture);
        if (a->whole) {
            if (at < 0) at = (int)known_count++;
            if (at >= MOST) return NULL;
            known[at].id = a->texture;
            known[at].width = a->width;
            known[at].height = a->height;
        }
        if (at < 0 || a->x + a->width > known[at].width || a->y + a->height > known[at].height) return NULL;
        for (size_t b = 0; b < (size_t)a->width * a->height * 4; b++) seen ^= a->pixels[b];
    }
    for (size_t i = 0; i < p->part_count; i++) {
        const FfmPart *a = &p->parts[i];
        if (find(a->texture) < 0 || a->index_count % 3 != 0 || a->right < a->left || a->bottom < a->top) return NULL;
        for (size_t k = 0; k < a->index_count; k++)
            if (a->indices[k] >= a->vertex_count) return NULL;
        for (size_t k = 0; k < a->vertex_count; k++)
            if (a->vertices[k].x < -2000 || a->vertices[k].x > 4000 || a->vertices[k].a < a->vertices[k].r / 2) seen ^= 1;
    }
    return p;
}

static const FfmPicture *rest(FfmMenus *m) {
    const FfmPicture *p = NULL;
    for (int i = 0; i < 6; i++) p = frame(m);
    return p;
}

static void click(FfmMenus *m, float x, float y) {
    ffm_mouse(m, x, y);
    frame(m);
    ffm_button(m, FFM_LEFT, 1);
    frame(m);
    ffm_button(m, FFM_LEFT, 0);
}

/* A door of our own that knows nothing. */
static int asked;
static const char *nothing(void *with, const char *json) {
    asked += json[0] == '{' && with == &asked;
    return asked % 2 ? NULL : "no json";
}

int main(int argc, char **argv) {
    CHECK(argc == 2);
    CHECK(ffm_version() == FFM_VERSION);
    CHECK(ffm_open_sample(FFM_VERSION + 1, argv[1]) == NULL);
    CHECK(ffm_open_sample(FFM_VERSION, "/nowhere") == NULL);
    CHECK(ffm_open(FFM_VERSION, NULL) == NULL);
    CHECK(ffm_frame(NULL, 1280, 720, 0) == NULL);

    FfmMenus *m = ffm_open_sample(FFM_VERSION, argv[1]);
    CHECK(m != NULL);
    FfmHold slots[2] = {{"machine", "hearth"}, {"machine", "shaping_bench"}};
    FfmPlay play = {slots, 2, {"machine", "hearth"}, "Click to place", 0, 0.5f};
    ffm_play(m, &play);
    const FfmPicture *p = rest(m);
    CHECK(p != NULL && p->part_count > 0 && p->open == 0);

    CHECK(ffm_show(m, "no_such_screen", 0) == 0);
    CHECK(ffm_show(m, "build_menu", 0) == 1);
    p = rest(m);
    CHECK(p != NULL && p->open == 1);
    click(m, 1010, 72); /* the search */
    ffm_text(m, "farmstead");
    CHECK(rest(m) != NULL);
    ffm_key(m, FFM_ENTER, 1, 0);
    p = frame(m);
    CHECK(p != NULL && p->hold_count == 1);
    CHECK(strcmp(p->holds[0].kind, "machine") == 0 && strcmp(p->holds[0].id, "farmstead") == 0);
    CHECK(p->open == 0);

    CHECK(ffm_show(m, "machine", 106) == 1);
    ffm_wheel(m, -1);
    p = rest(m);
    CHECK(p != NULL && p->open == 1);
    ffm_key(m, FFM_ESCAPE, 1, 0);
    p = rest(m);
    CHECK(p != NULL && p->open == 0);
    CHECK(ffm_settings(m, "no json") == 0 && ffm_settings(m, NULL) == 0);
    CHECK(ffm_settings(m, "{\"values\": {\"upside_down\": false}, \"keys\": {\"bag\": \"I\"}}") == 1);
    const char *news;
    while (ffm_news(m) != NULL) {
    }
    CHECK(ffm_show(m, "settings", 0) == 1 && rest(m) != NULL);
    CHECK((news = ffm_news(m)) != NULL && strcmp(news, "{\"sound\":\"Screen.Settings\"}") == 0 && ffm_news(m) == NULL);
    click(m, 172, 160); /* the only box to tick */
    CHECK(rest(m) != NULL);
    news = ffm_news(m); /* the press is heard */
    CHECK(news != NULL && strcmp(news, "{\"sound\":\"menu_press\"}") == 0);
    news = ffm_news(m);
    CHECK(news != NULL && strstr(news, "\"set\":\"upside_down\"") != NULL && strstr(news, "true") != NULL);
    CHECK(ffm_news(m) == NULL);
    CHECK(ffm_settings(m, "{\"values\": {}, \"keys\": {\"bag\": \"I\"}, \"names\": {\"bag\": \"Tab\"}}") == 1);
    ffm_play(m, &play); /* leaves the keys as they are */
    click(m, 1100, 163); /* the only action, in the third column */
    CHECK(rest(m) != NULL);
    CHECK((news = ffm_news(m)) != NULL && strstr(news, "menu_press") != NULL && ffm_news(m) == NULL);
    CHECK(ffm_pressed(m, "Escape") == 0 && ffm_pressed(m, NULL) == 0);
    CHECK(ffm_pressed(m, "LeftShift") == 1 && ffm_pressed(m, "LeftShift") == 0);
    ffm_pad(m, 1);
    ffm_pad(m, 0);
    CHECK(ffm_change_key(m, "bag") == 1 && ffm_change_key(m, "jump") == 0);
    CHECK(rest(m) != NULL);
    news = ffm_news(m);
    CHECK(news != NULL && strcmp(news, "{\"keys\":{\"bag\":\"LeftShift\"}}") == 0);
    ffm_hide(m);
    ffm_refuse(m, "no_room");
    ffm_mouse_gone(m);
    CHECK(rest(m) != NULL);
    ffm_close(m);

    /* Without answers the display stays empty, and nothing breaks. */
    known_count = 0;
    FfmDoor door = {&asked, nothing, nothing};
    m = ffm_open(FFM_VERSION, &door);
    CHECK(m != NULL && asked > 0);
    CHECK(rest(m) != NULL);
    CHECK(ffm_show(m, "build_menu", 0) == 1 && rest(m) != NULL);
    CHECK(ffm_show(m, "machine", 5) == 1 && rest(m) != NULL);
    ffm_close(m);
    ffm_close(NULL);
    return 0;
}
