/* Uses the client core as an engine would: walks, builds a line, reads the results.
 * Without arguments on the made-up land; with an address, a name and a token on a server.
 * Exit code 0 when all went well. */
#include "../../include/ff_client.h"
#include <stdio.h>
#include <string.h>

#define CHECK(what)                                                 \
    do {                                                            \
        if (!(what)) {                                              \
            fprintf(stderr, "line %d: %s\n", __LINE__, #what);      \
            return 1;                                               \
        }                                                           \
    } while (0)

static void nap(void);

/* One frame. Remembers the newest thing built, and the answer to `number`. */
static uint32_t newest;
static uint32_t newest_list;
static uint32_t door;
static int door_shut;
static int answered;
static int32_t why;
static void frame(FfClient *c, uint32_t number) {
    nap();
    ff_update(c, 16667);
    const FfFrame *f = ff_frame(c);
    for (size_t i = 0; i < f->built_count; i++) {
        newest = f->built[i].entity;
        newest_list = f->built[i].list;
    }
    for (size_t i = 0; i < f->door_count; i++) {
        door = f->doors[i].entity;
        door_shut = (int)f->doors[i].shut;
    }
    for (size_t i = 0; i < f->note_count; i++) {
        if (number != 0 && f->notes[i].number == number && (f->notes[i].what == FF_DONE || f->notes[i].what == FF_REFUSED)) {
            answered = 1;
            why = f->notes[i].why;
        }
    }
}

/* Sends a wish and waits until it is answered and, if `see`, until the new thing shows. */
static int wish(FfClient *c, const FfWish *w, int see) {
    answered = 0;
    newest = 0;
    uint32_t number = ff_send(c, w);
    if (number == 0) return 0;
    for (int i = 0; i < 600 && !(answered && (why != 0 || !see || newest != 0)); i++) frame(c, number);
    if (why != 0) fprintf(stderr, "refused: %d\n", why);
    return answered && why == 0;
}

int main(int argc, char **argv) {
    char text[200] = "";
    FfOpen how = {0};
    how.size = sizeof how;
    CHECK(ff_version() == FF_CLIENT_VERSION);
    CHECK(ff_open(FF_CLIENT_VERSION + 1, &how, text, sizeof text) == NULL && strlen(text) > 0);
    if (argc > 3) {
        how.address = argv[1];
        how.name = argv[2];
        how.token = argv[3];
    }
    FfClient *c = ff_open(FF_CLIENT_VERSION, &how, text, sizeof text);
    if (c == NULL) {
        fprintf(stderr, "%s\n", text);
        return 1;
    }
    for (int i = 0; i < 600 && ff_frame(c)->state == FF_CONNECTING; i++) frame(c, 0);
    const FfFrame *f = ff_frame(c);
    if (f->ended != NULL) fprintf(stderr, "ended: %s\n", f->ended);
    CHECK(f->size == sizeof(FfFrame) && f->state == FF_PLAYING && f->me.player >= 0);

    /* What stands on the land: first its length, then as much as there is room for. */
    uint8_t stands[8] = {0};
    CHECK(ff_buildings(c, NULL, 0) > 6 && ff_buildings(c, stands, 4) == ff_buildings(c, NULL, 0));
    CHECK(memcmp(stands, "FFBL\0", 5) == 0 && ff_buildings(NULL, stands, 8) == 0);
    CHECK(ff_land_buildings(c, NULL, 0) > 6 && ff_land_buildings(c, NULL, 0) <= ff_buildings(c, NULL, 0));

    int32_t chest = ff_find(c, FF_MACHINE, "chest"), belt = ff_find(c, FF_TRANSPORT, "belt_1");
    CHECK(chest >= 0 && belt >= 0 && ff_find(c, FF_MACHINE, "no such thing") == -1);
    CHECK(ff_name(c, FF_MACHINE, chest, text, 4) == 5 && strcmp(text, "che") == 0);

    /* Two chests to the north, and a belt between them. */
    FfWish w = {0};
    w.size = sizeof w;
    uint32_t ends[2];
    FfPos second = {0};
    for (int i = 0; i < 2; i++) {
        w.what = FF_PLACE;
        w.list = FF_MACHINE;
        w.id = chest;
        w.pos = ff_frame(c)->me.pos;
        w.pos.z += 4000 + 8000 * i;
        w.pos.y = ff_height(c, w.pos.x, w.pos.z);
        FfStack cost[8];
        size_t parts = 0;
        CHECK(ff_can(c, &w, cost, 8, &parts) == FF_OK);
        CHECK(wish(c, &w, 1) && newest_list == FF_MACHINE);
        ends[i] = newest;
        second = w.pos;
    }
    w.what = FF_PLACE_LINE;
    w.id = belt;
    w.from.entity = ends[0];
    w.from.port = 1;
    w.to.entity = ends[1];
    w.to.port = 0;
    CHECK(wish(c, &w, 1));
    uint32_t line = newest;
    CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_PORT_TAKEN);

    /* Everybody sees that something was built, for a second, and where the player looks. */
    for (int i = 0; i < 60 && ff_frame(c)->me.at != line; i++) frame(c, 0);
    f = ff_frame(c);
    CHECK(f->me.doing == FF_BUILDING && f->me.at == line && f->me.doing_since <= f->tick);
    CHECK(f->me.in_hand == -1 && f->me.worn[0] == -1 && f->me.worn[6] == -1);
    for (int i = 0; i < 120; i++) frame(c, 0);
    f = ff_frame(c);
    CHECK(f->me.doing == FF_IDLE && f->me.at == 0 && f->me.doing_since <= f->tick);
    volatile float none = 0.0f;
    CHECK(ff_look_up(c, 31.0f) == 1 && ff_look_up(c, none / none) == 0 && ff_look_up(c, 1.0f / none) == 0);
    frame(c, 0);
    CHECK(ff_frame(c)->me.look_up == 30.0f && ff_look_up(NULL, 0.0f) == 0);

    /* Walk east for a second. */
    double before = ff_frame(c)->me.feet.x;
    w.what = FF_MOVE;
    w.right = 127;
    CHECK(ff_send(c, &w) == 0);
    for (int i = 0; i < 60; i++) frame(c, 0);
    CHECK(ff_frame(c)->me.feet.x > before + 3);
    w.right = 0;
    ff_send(c, &w);

    FfMachine machine;
    FfStack inside[8];
    size_t count = 0;
    for (int i = 0; i < 300 && ff_machine(c, ends[0], &machine, inside, 8, &count) != FF_OK; i++) frame(c, 0);
    CHECK(ff_machine(c, ends[0], &machine, inside, 8, &count) == FF_OK && machine.recipe == -1);

    /* Something from the bag rides along the belt, if there is something in it. */
    int32_t item = -1;
    f = ff_frame(c);
    for (size_t i = 0; i < f->slot_count && item < 0; i++) item = f->slots[i].item;
    if (item >= 0) {
        w.what = FF_PUT;
        w.entity = ends[0];
        w.id = item;
        w.amount = 1;
        CHECK(wish(c, &w, 0));
        FfOnBelt on[4];
        size_t seen = 0;
        for (int i = 0; i < 300 && seen == 0; i++) {
            frame(c, 0);
            seen = ff_belt(c, line, on, 4);
        }
        CHECK(seen == 1 && on[0].item == item && on[0].along >= 0 && on[0].along <= 1);
    }

    /* On the made-up land everything can be built: a sorter whose first exit lets one item through,
     * and the second what is too much for the others. */
    if (how.address == NULL) {
        w.what = FF_PLACE;
        w.list = FF_TRANSPORT;
        w.id = ff_find(c, FF_TRANSPORT, "sorter");
        w.pos = ff_frame(c)->me.pos;
        w.pos.z += 4000;
        w.pos.y = ff_height(c, w.pos.x, w.pos.z);
        CHECK(wish(c, &w, 1));
        uint32_t sorter = newest;
        const FfSettings *set = ff_settings(c, sorter);
        CHECK(set != NULL && set->size == sizeof(FfSettings) && set->fastest == 0 && set->most_items == 1);
        CHECK(set->exit_count == 3 && set->exits[2].port == 3 && set->exits[2].lets == FF_LETS_ANYTHING);
        int32_t names[2] = {ff_find(c, FF_ITEM, "plank"), ff_find(c, FF_ITEM, "clay")};
        w.what = FF_SET_FILTER;
        w.from.entity = sorter;
        w.from.port = set->exits[0].port;
        w.id = FF_LETS_ITEMS;
        w.items = names;
        w.item_count = 1;
        CHECK(wish(c, &w, 0));
        w.from.port = 2;
        w.id = FF_LETS_OVERFLOW;
        CHECK(wish(c, &w, 0));
        set = ff_settings(c, sorter);
        CHECK(set->exits[0].lets == FF_LETS_ITEMS && set->exits[0].item_count == 1);
        CHECK(set->exits[0].items[0] == names[0]);
        CHECK(set->exits[1].lets == FF_LETS_OVERFLOW && set->exits[1].item_count == 0);
        w.id = FF_LETS_ITEMS;
        w.items = NULL;
        CHECK(ff_send(c, &w) == 0);
        w.id = 7;
        CHECK(ff_send(c, &w) == 0);
        /* A wish from before there were filters is shorter. */
        w.what = FF_SET_SWITCH;
        w.entity = ends[0];
        w.size = offsetof(FfWish, items);
        CHECK(ff_send(c, &w) != 0);
        w.size = sizeof w;
        /* A machine gets better: first the tier, then its key part. */
        w.what = FF_PLACE;
        w.list = FF_MACHINE;
        w.id = ff_find(c, FF_MACHINE, "hearth");
        w.pos = ff_frame(c)->me.pos;
        w.pos.x += 5000;
        w.pos.y = ff_height(c, w.pos.x, w.pos.z);
        CHECK(wish(c, &w, 1));
        w.entity = newest;
        uint32_t hearth = newest;
        set = ff_settings(c, w.entity);
        CHECK(set->tier == 0 && set->tiers > 1 && set->key_part == -1 && set->part_missing == 0);
        uint32_t plain = set->watts;
        w.what = FF_UPGRADE;
        FfStack price[8];
        size_t count = 0;
        CHECK(ff_can(c, &w, price, 8, &count) == FF_OK && count > 0 && price[0].amount > 0);
        CHECK(wish(c, &w, 0));
        CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_NOT_ENOUGH_ITEMS); /* the part first */
        set = ff_settings(c, w.entity);
        CHECK(set->tier == 1 && set->key_part >= 0 && set->part_missing == 1 && set->watts == plain);
        w.what = FF_PLACE_PART;
        w.id = set->key_part;
        CHECK(ff_can(c, &w, price, 8, &count) == FF_OK && count == 1 && price[0].item == w.id);
        CHECK(wish(c, &w, 0));
        CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_NOT_POSSIBLE_HERE);
        set = ff_settings(c, w.entity);
        CHECK(set->part_missing == 0 && set->watts > plain);
        /* Its window says why it stands still, and the numbers of its power network. */
        CHECK(set->about == -1 && set->worked == -1 && set->supply == 0 && set->demand == 0 && set->most == 0);
        w.what = FF_SET_RECIPE;
        w.id = ff_find(c, FF_RECIPE, "iron_bar");
        CHECK(wish(c, &w, 0));
        frame(c, 0);
        CHECK(ff_machine(c, hearth, &machine, NULL, 0, NULL) == FF_OK && machine.state == FF_NOT_CONNECTED);
        CHECK(ff_settings(c, hearth)->about == -1);
        w.what = FF_PLACE;
        w.list = FF_MACHINE;
        w.id = ff_find(c, FF_MACHINE, "windmill"); /* a water wheel would need a brook */
        w.pos = ff_frame(c)->me.pos;
        w.pos.x += 16000;
        w.pos.y = ff_height(c, w.pos.x, w.pos.z);
        CHECK(wish(c, &w, 1));
        uint32_t wheel = newest;
        w.what = FF_PLACE_LINE;
        w.id = ff_find(c, FF_TRANSPORT, "shaft_1");
        w.from.entity = wheel;
        w.from.port = 0;
        w.to.entity = hearth;
        w.to.port = 3;
        CHECK(wish(c, &w, 1));
        for (int i = 0; i < 90; i++) frame(c, 0);
        CHECK(ff_machine(c, hearth, &machine, NULL, 0, NULL) == FF_OK && machine.state == FF_WAITS_FOR_INPUT);
        set = ff_settings(c, hearth);
        CHECK(set->about == ff_find(c, FF_ITEM, "iron_ore") && set->worked == 0);
        CHECK(set->supply >= 20000 && set->supply <= 100000 && set->demand == 0 && set->most == set->watts);
        w.what = FF_PUT;
        w.entity = hearth;
        w.id = set->about;
        w.amount = 30;
        CHECK(wish(c, &w, 0));
        for (int i = 0; i < 90; i++) frame(c, 0);
        set = ff_settings(c, wheel);
        CHECK(set->supply >= 20000 && set->supply <= 100000 && set->demand == set->most && set->most > 0 && set->worked == -1);
        set = ff_settings(c, hearth);
        CHECK(set->about == -1 && set->worked > 0 && set->worked < 100);
        /* A chest has no speed, and nothing there can be broken. */
        CHECK(ff_settings(c, ends[0])->exit_count == 0 && ff_settings(c, 9999) == NULL);
        w.what = FF_SET_SPEED;
        w.amount = 50;
        CHECK(ff_send(c, &w) != 0);
        w.what = FF_RESET_PIN;
        CHECK(ff_send(c, &w) != 0);
    }
    /* Two chests go at once, or none. */
    {
        int32_t both[2];
        for (int i = 0; i < 2; i++) {
            w.what = FF_PLACE;
            w.list = FF_MACHINE;
            w.id = ff_find(c, FF_MACHINE, "chest");
            w.pos = ff_frame(c)->me.pos;
            w.pos.x -= 4000 + 3000 * i;
            w.pos.y = ff_height(c, w.pos.x, w.pos.z);
            CHECK(wish(c, &w, 1));
            both[i] = (int32_t)newest;
        }
        w.what = FF_REMOVE_MANY;
        w.items = both;
        w.item_count = 51;
        CHECK(ff_send(c, &w) == 0);
        w.item_count = 2;
        CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_OK && wish(c, &w, 0));
        CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_NO_SUCH_THING);
        w.items = NULL;
        w.item_count = 0;
        CHECK(ff_send(c, &w) == 0);
    }
    /* A door is built open, and shuts. */
    w.what = FF_PLACE;
    w.list = FF_STRUCTURE;
    w.id = ff_find(c, FF_STRUCTURE, "timber_door");
    w.pos = ff_frame(c)->me.pos;
    w.pos.z -= 3000;
    w.pos.y = ff_height(c, w.pos.x, w.pos.z) + 500;
    CHECK(wish(c, &w, 1) && newest_list == FF_STRUCTURE);
    w.what = FF_SET_DOOR;
    w.entity = newest;
    w.on = 1;
    uint32_t mine = newest;
    door_shut = -1;
    CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_OK && wish(c, &w, 0));
    for (int i = 0; i < 60 && door_shut < 0; i++) frame(c, 0);
    CHECK(door == mine && door_shut == 1);

    /* A hand cart, when the bag has what it takes (on the made-up land). */
    w.what = FF_PLACE;
    w.list = FF_TRANSPORT;
    w.id = ff_find(c, FF_TRANSPORT, "cargo_rope");
    w.turn = 0;
    w.pos = ff_frame(c)->me.pos;
    w.pos.x += 2000;
    w.pos.y += 300;
    if (ff_can(c, &w, NULL, 0, NULL) == FF_OK) {
        CHECK(wish(c, &w, 0) && ff_frame(c)->vehicle_count == 1);
        FfVehicle cart = ff_frame(c)->vehicles[0];
        CHECK(cart.id == w.id && cart.rider == -1 && cart.health == 100);
        w.what = FF_PUT;
        w.entity = cart.entity;
        w.id = item;
        w.amount = 3;
        CHECK(wish(c, &w, 0));
        CHECK(ff_machine(c, cart.entity, &machine, inside, 8, &count) == FF_OK && count == 1 && inside[0].amount == 3);
        w.what = FF_RIDE;
        CHECK(wish(c, &w, 0) && ff_frame(c)->riding == cart.entity);
        w.what = FF_DISMOUNT;
        CHECK(wish(c, &w, 0) && ff_frame(c)->riding == 0);
        puts("the hand cart works");
    }

    /* A horse cart of the team, when the server has one, and its route the other way round. */
    if (ff_frame(c)->cart_count > 0) {
        FfCart cart = ff_frame(c)->carts[0];
        CHECK(ff_frame(c)->route_count == 1 && cart.route == ff_frame(c)->routes[0].entity);
        CHECK(cart.id == ff_find(c, FF_TRANSPORT, "cart") && cart.stop < 2);
        CHECK(ff_machine(c, cart.entity, &machine, inside, 8, &count) == FF_OK && count == 0);
        FfStop stops[2] = {ff_frame(c)->routes[0].stops[1], ff_frame(c)->routes[0].stops[0]};
        CHECK(stops[0].load == 0 && stops[1].load == 1 && stops[0].only == -1);
        /* One of the yards must be within reach: they are to the west. */
        before = ff_frame(c)->me.feet.x;
        w.what = FF_MOVE;
        w.right = -127;
        ff_send(c, &w);
        for (int i = 0; i < 600 && ff_frame(c)->me.feet.x > before - 22; i++) frame(c, 0);
        w.right = 0;
        ff_send(c, &w);
        w.what = FF_SET_ROUTE;
        w.entity = 0;
        w.stops = stops;
        w.stop_count = 2;
        /* A point that the player chose stays: none through the second chest. Without points the
         * way around it is found. */
        stops[0].via = &second;
        stops[0].via_count = 1;
        CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_BLOCKED);
        stops[0].via_count = 0;
        CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_OK);
        FfPos round = ff_frame(c)->me.pos;
        round.x += 20000;
        round.z += 26000;
        for (int i = 0; i < 2; i++) {
            stops[i].via = &round;
            stops[i].via_count = 1;
        }
        CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_OK && wish(c, &w, 0));
        for (int i = 0; i < 300 && ff_frame(c)->route_count < 2; i++) frame(c, 0);
        CHECK(ff_frame(c)->route_count == 2 && ff_frame(c)->routes[1].stops[1].yard == stops[1].yard);
        CHECK(ff_frame(c)->routes[1].stops[0].via_count == 1 && ff_frame(c)->routes[1].stops[0].via[0].x == round.x);
        w.stop_count = 1000;
        CHECK(ff_send(c, &w) == 0);
        w.stops = NULL;
        w.stop_count = 0;
        puts("the horse cart works");
    }
    w.what = FF_STOP_CRAFTING;
    CHECK(ff_can(c, &w, NULL, 0, NULL) == FF_OK && wish(c, &w, 0));

    /* Mistakes of the caller are answered, never a crash. */
    CHECK(ff_send(c, NULL) == 0 && ff_can(NULL, &w, NULL, 0, NULL) == FF_BAD_CALL && ff_frame(NULL) == NULL);
    w.size = 1;
    CHECK(ff_send(c, &w) == 0);
    ff_close(c);
    ff_close(NULL);
    puts("the C interface works");
    return 0;
}

/* Only a server needs real time to pass. */
#ifdef _WIN32
#include <windows.h>
static void nap(void) { Sleep(4); }
#else
#include <time.h>
static void nap(void) {
    struct timespec t = {0, 16667000};
    nanosleep(&t, NULL);
}
#endif
