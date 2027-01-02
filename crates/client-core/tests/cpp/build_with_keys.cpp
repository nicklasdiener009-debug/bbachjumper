// Builds and takes away with keys alone, as the engine does.
#include "../../include/ff_client.h"

#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <initializer_list>

#define CHECK(what) do { if (!(what)) { std::printf("line %d: %s\n", __LINE__, #what); std::exit(1); } } while (0)

FfClient *client;
uint32_t before = 0, built = 0, gone = 0;
FfPoint eye, down = {0, -1, 0.05};

// One frame with these keys down.
const FfHands *frame(uint32_t held, uint32_t away = 0, int32_t raise = 0) {
    ff_update(client, 16667);
    const FfFrame *f = ff_frame(client);
    if (f->built_count) built = f->built[0].entity;
    gone += (uint32_t)f->gone_count;
    FfFingers fingers = {};
    fingers.size = sizeof fingers;
    fingers.held = held;
    fingers.pressed = held & ~before;
    fingers.seconds = 1.0 / 60.0;
    fingers.away = away;
    fingers.raise = raise;
    before = held;
    const FfHands *hands = ff_hands(client, &eye, &down, &fingers);
    CHECK(hands && hands->size == sizeof(FfHands) && hands->look && hands->look->size == sizeof(FfLook));
    return hands;
}

bool felt(const FfHands *hands, uint32_t what) {
    for (size_t i = 0; i < hands->felt_count; i++)
        if (hands->felt[i].what == what) return true;
    return false;
}

int main() {
    char why[200] = "";
    FfOpen how = {};
    how.size = sizeof how;
    client = ff_open(FF_CLIENT_VERSION, &how, why, sizeof why);
    CHECK(client);
    ff_update(client, 100000);
    const FfPoint feet = ff_frame(client)->me.feet;
    eye = {feet.x, feet.y + 6.0, feet.z + 6.0};

    const FfEyes *eyes = ff_eyes(client, 1.0 / 60.0, 1.0, 0);
    CHECK(eyes->size == sizeof(FfEyes) && std::fabs(eyes->place.y - feet.y - 1.66) < 0.05);

    /* Third person: behind the eyes, which keep the aim. */
    const FfCamera *behind = ff_camera(client, 1.0, 0, 0.0, 2.5, 0.5);
    CHECK(behind->size == sizeof(FfCamera) && behind->aim.z > feet.z && behind->place.z <= eyes->place.z);

    const int32_t chest = ff_find(client, FF_MACHINE, "chest");
    CHECK(ff_swap(client, FF_MACHINE, chest) == 1 && frame(0)->id == chest);
    CHECK(ff_swap(client, FF_MACHINE, chest) == 1 && frame(0)->list == FF_NOTHING);
    CHECK(ff_swap(client, FF_MACHINE, 60000) == 0 && ff_hold(client, FF_MACHINE, chest) == 1);

    // Held over the land it shows its feet, and sunk into it where and why that won't do.
    const FfLook *over = frame(0, 0, 2)->look;
    CHECK(over->why == FF_OK && over->foot_count > 0 && over->steep_mm == 0);
    for (size_t i = 0; i < over->foot_count; i++)
        CHECK(over->feet[i].pos.y + over->feet[i].high_mm == over->pos.y && over->feet[i].high_mm > 0);
    const FfLook *sunk = frame(0, 0, -6)->look;
    CHECK(sunk->why == FF_TOO_STEEP && sunk->foot_count == 0 && sunk->steep_mm > sunk->steep_most_mm);
    CHECK(sunk->steep_most_mm == 500 && sunk->steep.y - sunk->steep_mm == sunk->pos.y);
    CHECK(ff_swap(client, FF_MACHINE, chest) == 1 && ff_hold(client, FF_MACHINE, chest) == 1);
    frame(0, 0, 4);

    // A click that belongs to a screen builds nothing, the next one does.
    CHECK(frame(FF_KEY_PLACE, 1)->look->ghost == FF_NO_GHOST);
    frame(FF_KEY_PLACE);
    frame(0);
    frame(0);
    CHECK(built == 0);
    CHECK(frame(FF_KEY_TURN)->look->turn == 1);
    // It may become a row until the button is let go.
    CHECK(!felt(frame(FF_KEY_PLACE), FF_FELT_STRIKES));
    CHECK(felt(frame(0), FF_FELT_STRIKES));
    for (int i = 0; i < 30; i++) frame(0);
    CHECK(built != 0);

    CHECK(felt(frame(FF_KEY_BACK), FF_FELT_HOLDS));
    const FfHands *hands = frame(FF_KEY_USE);
    CHECK(hands->felt_count == 1 && hands->felt[0].what == FF_FELT_USES && hands->felt[0].entity == built);
    CHECK(frame(FF_KEY_SAME)->id == chest);

    // Away with it, by holding the key.
    float most = 0;
    for (int i = 0; i < 40; i++) {
        hands = frame(FF_KEY_REMOVE);
        if (hands->removing > most) most = hands->removing;
    }
    CHECK(most > 0.9f && gone == 1);
    frame(0);
    CHECK(frame(0)->list == FF_NOTHING);

    // It comes back, goes again, and comes back once more.
    for (uint32_t key : {FF_KEY_UNDO, FF_KEY_REDO, FF_KEY_UNDO}) {
        const uint32_t was_gone = gone;
        built = 0;
        CHECK(felt(frame(key), key == FF_KEY_REDO ? FF_FELT_REDONE : FF_FELT_UNDONE));
        for (int i = 0; i < 10; i++) frame(0);
        CHECK(key == FF_KEY_REDO ? gone == was_gone + 1 : built != 0);
    }

    // Copied with a click, turned, and pasted beside it.
    frame(FF_KEY_COPY);
    CHECK(frame(0)->list == FF_COPIER);
    hands = frame(FF_KEY_PLACE);
    CHECK(hands->look->ghost == FF_GHOST_MARK && hands->look->marked_count == 1);
    hands = frame(0);
    CHECK(felt(hands, FF_FELT_COPIED) && hands->list == FF_SECTION);
    eye.x += 5.0;
    const FfLook *plan = frame(FF_KEY_TURN)->look;
    CHECK(plan->ghost == FF_GHOST_SECTION && plan->piece_count == 1 && plan->why == FF_OK && plan->ready);
    CHECK(plan->pieces[0].list == FF_MACHINE && plan->pieces[0].id == chest && plan->pieces[0].extent.y > 0);
    char text[1000];
    const size_t length = ff_blueprint(client, text, sizeof text);
    CHECK(length > 30 && length < sizeof text && ff_hold(client, FF_NOTHING, 0) && ff_blueprint(client, nullptr, 0) == 0);
    uint32_t line = 9;
    CHECK(ff_hold_blueprint(client, "factory fighter blueprint 1\nmachine chest 0", &line) == 0 && line == 2);
    CHECK(ff_hold_blueprint(client, "factory fighter blueprint 3", nullptr) == -1 && ff_hold_blueprint(client, nullptr, nullptr) == 0);
    CHECK(ff_hold_blueprint(client, text, &line) == 1 && line == 0);
    const uint32_t first = built;
    // Like a single thing it may become a row until the button is let go.
    CHECK(!felt(frame(FF_KEY_PLACE), FF_FELT_STRIKES));
    hands = frame(0);
    CHECK(hands->left_count == 1 && hands->left_why == FF_OK);
    for (int i = 0; i < 10; i++) hands = frame(0);
    CHECK(built != first && hands->left_count == 0);
    eye.x -= 5.0;
    for (int i = 0; i < 60; i++) frame(FF_KEY_REMOVE);
    frame(0);

    // The key that opens screens moves a door, and nothing else hears of it.
    built = 0;
    CHECK(ff_hold(client, FF_STRUCTURE, ff_find(client, FF_STRUCTURE, "timber_door")) == 1);
    frame(0);
    frame(FF_KEY_PLACE);
    for (int i = 0; i < 30; i++) frame(0);
    CHECK(built != 0);
    frame(FF_KEY_BACK);
    for (uint32_t shut = 1; shut < 2; shut--) {
        frame(0);
        hands = frame(FF_KEY_USE);
        CHECK(!felt(hands, FF_FELT_USES));
        ff_update(client, 16667);
        const FfFrame *f = ff_frame(client);
        CHECK(f->door_count == 1 && f->doors[0].entity == built && f->doors[0].shut == shut);
    }

    CHECK(ff_hands(client, &eye, &down, nullptr) == nullptr && ff_hands(nullptr, &eye, &down, nullptr) == nullptr);
    CHECK(ff_camera(nullptr, 0, 0, 0, 0, 0) == nullptr);
    CHECK(ff_eyes(nullptr, 0, 0, 0) == nullptr && ff_swap(nullptr, 0, 0) == 0);
    ff_close(client);
    std::printf("good\n");
}
