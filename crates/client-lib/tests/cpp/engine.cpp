// What an engine does with the one library: loads it while running, opens a game, plays a
// moment, and draws a menu and a chest. Arguments: the library, and a folder for the player.
#include "ff_game.h"
#include "ff_menus.h"
#include <atomic>
#include <chrono>
#include <cstdio>
#include <dlfcn.h>
#include <thread>
#include <vector>

#define CHECK(what)                                                     \
    do {                                                                \
        if (!(what)) {                                                  \
            std::fprintf(stderr, "line %d: %s\n", __LINE__, #what);     \
            return 1;                                                   \
        }                                                               \
    } while (0)

#define FETCH(name)                                                     \
    auto name = reinterpret_cast<decltype(&::name)>(dlsym(library, #name)); \
    CHECK(name != nullptr)

int main(int argc, char **argv) {
    CHECK(argc == 3);
    void *library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (library == nullptr) std::fprintf(stderr, "%s\n", dlerror());
    CHECK(library != nullptr);
    FETCH(ff_version);
    FETCH(ff_open);
    FETCH(ff_update);
    FETCH(ff_frame);
    FETCH(ff_find);
    FETCH(ff_height);
    FETCH(ff_send);
    FETCH(ff_prepare);
    FETCH(ff_draw_models);
    FETCH(ff_draw);
    FETCH(ff_draw_raise);
    FETCH(ff_draw_missing);
    FETCH(ff_weather);
    FETCH(ff_cover);
    FETCH(ff_shade);
    FETCH(ff_sound_open);
    FETCH(ff_sound_hear);
    FETCH(ff_sound_play);
    FETCH(ff_sound_speak);
    FETCH(ff_speaker_fill);
    FETCH(ff_sound_close);
    FETCH(ff_speaker_close);
    FETCH(ff_close);
    FETCH(ff_start_open);
    FETCH(ff_start_update);
    FETCH(ff_start_problem);
    FETCH(ff_start_first);
    FETCH(ff_start_leave);
    FETCH(ff_start_close);
    FETCH(ffm_open_start);
    FETCH(ffm_version);
    FETCH(ffm_open_game);
    FETCH(ffm_show);
    FETCH(ffm_frame);
    FETCH(ffm_close);
    CHECK(ff_version() == FF_CLIENT_VERSION && ffm_version() == FFM_VERSION);

    char why[200] = "";
    FfOpen how{};
    how.size = sizeof how;
    FfClient *game = ff_open(FF_CLIENT_VERSION, &how, why, sizeof why);
    if (game == nullptr) std::fprintf(stderr, "%s\n", why);
    CHECK(game != nullptr);
    CHECK(ffm_open_game(FFM_VERSION + 1, game) == nullptr && ffm_open_game(FFM_VERSION, nullptr) == nullptr);
    FfmMenus *menus = ffm_open_game(FFM_VERSION, game);
    CHECK(menus != nullptr);

    CHECK(ff_prepare(nullptr, "{}", nullptr, 0) == FF_BAD_CALL);
    CHECK(ff_prepare(game, "{}", why, sizeof why) == FF_BAD_CALL && why[0] != 0);

    CHECK(ff_draw(game) == nullptr && ff_draw_models(game, "what") == FF_BAD_CALL);
    CHECK(ff_draw_models(game, "model belt_1\nmodel chest\n") == FF_OK);

    // Both in the same frames, as in the game.
    FfWish walk{};
    walk.size = sizeof walk;
    walk.what = FF_MOVE;
    walk.forward = 127;
    CHECK(ffm_show(menus, "build_menu", 0) == 1);
    double start = 0.0, end = 0.0;
    std::size_t triangles = 0, textures = 0;
    for (int i = 0; i < 300; i++) {
        std::this_thread::sleep_for(std::chrono::milliseconds(1));
        ff_update(game, 16667);
        const FfFrame *f = ff_frame(game);
        CHECK(f != nullptr && f->state != FF_ENDED);
        if (f->state == FF_PLAYING) {
            if (start == 0.0) start = f->me.feet.z;
            end = f->me.feet.z;
            ff_send(game, &walk);
        }
        const FfmPicture *p = ffm_frame(menus, 1280, 720, i / 60.0);
        CHECK(p != nullptr && p->open == 1);
        textures += p->patch_count;
        triangles = 0;
        for (std::size_t n = 0; n < p->part_count; n++) triangles += p->parts[n].index_count / 3;
    }
    const FfDraw *drawn = ff_draw(game);
    CHECK(drawn != nullptr && drawn->size == sizeof *drawn && drawn->clock > 0.0f && drawn->batch_count == 0);
    CHECK(ff_draw_raise(game, 1, 0.5f) == FF_NO_SUCH_THING);

    FfWish place{};
    place.size = sizeof place;
    place.what = FF_PLACE;
    place.list = FF_MACHINE;
    place.id = ff_find(game, FF_MACHINE, "chest");
    place.pos = ff_frame(game)->me.pos;
    place.pos.x += 4000;
    place.pos.y = ff_height(game, place.pos.x, place.pos.z);
    ff_send(game, &place);
    ff_update(game, 16667);
    const FfFrame *f = ff_frame(game);
    CHECK(f->built_count == 1);
    drawn = ff_draw(game);
    CHECK(drawn->batch_count == 1 && drawn->batches[0].model == 1 && drawn->batches[0].count == 1);
    CHECK(ff_draw_raise(game, f->built[0].entity, 0.5f) == FF_OK);
    CHECK(ff_draw(game)->batch_count == 1 && ff_draw_missing(game) == nullptr);
    std::printf("walked %.1f m, menu of %zu triangles\n", end - start, triangles);
    CHECK(end > start + 1.0 && triangles > 1000 && textures > 0);
    FfWeather sky{};
    CHECK(ff_weather(game, nullptr, &sky) == FF_BAD_CALL);
    sky.size = sizeof sky;
    CHECK(ff_weather(game, nullptr, &sky) == FF_OK && sky.hour >= 8.0f && sky.hour < 8.1f && sky.sun_height > 20.0f);
    CHECK(ff_weather(game, "hour=0,rain=0.5", &sky) == FF_OK && sky.night == 1.0f && sky.rain == 0.5f);
    CHECK(ff_weather(game, "hail=1", &sky) == FF_BAD_CALL && ff_weather(nullptr, nullptr, &sky) == FF_BAD_CALL);
    // The chest stands above the land around it, and nothing else does.
    FfCover roofs{};
    std::vector<float> heights(32 * 32);
    CHECK(ff_cover(game, &roofs, heights.data()) == FF_BAD_CALL);
    roofs.size = sizeof roofs;
    roofs.east = place.pos.x - 4000;
    roofs.north = place.pos.z - 4000;
    roofs.cell = 250;
    roofs.cells = 32;
    CHECK(ff_cover(game, &roofs, nullptr) == FF_BAD_CALL && ff_cover(game, &roofs, heights.data()) == FF_OK);
    CHECK(heights[16 * 32 + 16] > float(place.pos.y) / 1000 + 0.5f && heights[0] < heights[16 * 32 + 16] - 0.3f);
    // The light around the eye comes from beside the game, all three boxes one after the other.
    FfShade shade{};
    CHECK(ff_shade(game, &shade) == FF_BAD_CALL);
    shade.size = sizeof shade;
    shade.eye = ff_frame(game)->me.feet;
    shade.sun[1] = 1.0f;
    unsigned boxes = 0;
    for (int i = 0; i < 6000 && boxes != 7; i++) {
        const int32_t found = ff_shade(game, &shade);
        CHECK(found == 0 || found == 1);
        if (found == 1) {
            boxes |= 1u << shade.level;
            // High above the middle of the land the sky is open.
            const std::size_t top = (std::size_t(FF_SHADE_HIGH - 1) * FF_SHADE_WIDE + 48) * FF_SHADE_WIDE + 48;
            CHECK(shade.sky[4 * top + 3] == 255 && shade.corner.x < shade.eye.x && shade.cell >= 1.0f);
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(5));
    }
    CHECK(boxes == 7 && ff_shade(game, &shade) == 0);
    // The sound card asks from a thread of its own.
    FfSpeaker *speaker = nullptr;
    FfSound *sound = ff_sound_open(&speaker);
    CHECK(sound != nullptr && speaker != nullptr);
    std::atomic<bool> on{true};
    std::atomic<int> loud{0};
    std::thread card([&] {
        std::vector<float> samples(960);
        while (on) {
            ff_speaker_fill(speaker, samples.data(), 480);
            for (float s : samples) loud += s > 0.001f || s < -0.001f;
            std::this_thread::sleep_for(std::chrono::microseconds(500));
        }
    });
    FfHears hears{};
    hears.size = sizeof hears;
    hears.seconds = 0.016667f;
    hears.wind = 0.5f;
    hears.rain = 0.2f;
    hears.music = 1.0f;
    hears.voices = 1.0f;
    std::vector<float> hum(1600, 0.1f);
    hears.all = hears.people = hears.factory = hears.around = hears.menus = 1.0f;
    int wrong = ff_sound_play(sound, "menu_press", nullptr, 1.0f) != FF_OK;
    wrong += ff_sound_play(sound, "nothing", nullptr, 1.0f) != FF_NO_SUCH_THING;
    for (int i = 0; i < 100; i++) {
        ff_update(game, 16667);
        ff_draw(game);
        hears.eye = ff_frame(game)->me.feet;
        wrong += ff_sound_hear(sound, game, &hears) != FF_OK;
        wrong += ff_sound_speak(sound, game, hum.data(), hum.size(), 2, 48000, i < 90) != FF_OK;
        std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
    on = false;
    card.join();
    CHECK(wrong == 0 && loud > 100);
    ff_sound_close(sound);
    ff_speaker_close(speaker);

    ffm_close(menus);
    ff_close(game);

    // The start of the game, as the header says: its menus, a way in that is given up, and the end.
    why[0] = 0;
    FfStartHow before{};
    before.size = sizeof before;
    CHECK(ff_start_open(FF_CLIENT_VERSION, &before, why, sizeof why) == nullptr && why[0] != 0);
    before.folder = argv[2];
    FfStart *start_of_game = ff_start_open(FF_CLIENT_VERSION, &before, why, sizeof why);
    CHECK(start_of_game != nullptr);
    menus = ffm_open_start(FFM_VERSION, start_of_game);
    CHECK(menus != nullptr);
    CHECK(ff_start_update(start_of_game, 16667) == nullptr);
    CHECK(ff_start_problem(start_of_game, why, sizeof why) == 0);
    ffm_close(menus);
    ff_start_leave(start_of_game);
    ff_start_close(start_of_game);
    return dlclose(library);
}
