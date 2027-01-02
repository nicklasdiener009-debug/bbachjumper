/* The client core for engines that don't speak Rust. See docs/plan/INTERFACES.md section 6.
 *
 * Once a frame: ff_send what the player wants, ff_update with the time that has passed,
 * then read ff_frame, and ff_near for the factories around the camera. ff_look and ff_click
 * build, or ff_hands does both from the keys, and ff_eyes moves the camera. ff_land, ff_tile
 * and ff_catalogue are for the start. README.md shows a frame.
 * Nothing here waits for the network, and nothing calls back.
 *
 * Rules:
 * - A handle is used by one thread at a time.
 * - What you pass in is only read during the call. You never free anything of ours, and
 *   we never keep or free anything of yours.
 * - Pointers in a frame are valid until the next ff_update or ff_close of that handle.
 *   Other functions that give tables say how long theirs are valid.
 * - Handles may be NULL: then nothing happens, and the answer is 0, NULL or FF_BAD_CALL.
 * - Places are x east, y up, z north. Turns go clockwise from north.
 * - Texts are UTF-8 and end with a zero.
 * - Structs that begin with `size` can grow at their end. In those you pass in, set it to
 *   sizeof before the call; what an older header doesn't have counts as 0.
 *   All others change only together with FF_CLIENT_VERSION.
 */
#ifndef FF_CLIENT_H
#define FF_CLIENT_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define FF_CLIENT_VERSION 8

typedef struct FfClient FfClient;

typedef struct FfRoundMap { const uint8_t *data; size_t size; } FfRoundMap;

/* How to start. Without an address it is played alone: everything is unlocked, and the bag
 * never gets empty. */
typedef struct FfOpen {
    uint32_t size;
    uint32_t team;
    const char *address; /* "host:port#fingerprint" (several "host:port" with commas are tried in turn), or NULL */
    const char *name;    /* of the player */
    const char *token;   /* a secret of at least 16 letters that proves who the player is; keep it */
    const uint8_t *map; /* the bytes of a map pack, the same as the server's; only read during
                         * ff_open. NULL for a small made-up land */
    size_t map_size;
    const char *code; /* only for a new player in a team that has members already: one of them reads
                       * out their FfTeam.join_code. Small letters, spaces and dashes don't matter.
                       * Else NULL */
    const uint8_t *round_map; /* optional first pack, for engines supplying one destination */
    size_t round_map_size;
    const FfRoundMap *round_maps; /* additional packs, in gate order */
    size_t round_map_count;
} FfOpen;

/* A place in millimetres, exactly as in the simulation: those of a builder, see FfFrame.scale. Only the land
 * itself (ff_land, ff_tile, ff_buildings) is told in its own. */
typedef struct FfPos { int32_t x, y, z; } FfPos;
/* A place to draw at, in metres. */
typedef struct FfPoint { double x, y, z; } FfPoint;
typedef struct FfPort { uint32_t entity; uint32_t port; } FfPort;
/* item is -1 for an empty slot. */
typedef struct FfStack { int32_t item; uint32_t amount; } FfStack;

/* What a number stands for. Numbers are the same for everybody with the same content. */
enum {
    FF_ITEM = 1, FF_RECIPE = 2, FF_MACHINE = 3, FF_TRANSPORT = 4, FF_STRUCTURE = 5, FF_RESOURCE = 6, FF_STAGE = 7,
    FF_UNLOCK = 8
};

/* What a player can wish. In brackets: the fields of FfWish that count. */
enum {
    FF_MOVE = 1,         /* right, forward, turn, jump, sprint, on (1: crouched); holds until the next one */
    FF_PLACE = 2,        /* list (machine, transport or structure), id, pos, turn in quarters;
                          * a horse or hand cart is a transport and appears in FfFrame.vehicles */
    FF_PLACE_LINE = 3,   /* id (transport), from, to, via, via_count */
    FF_REMOVE = 4,       /* entity */
    FF_SET_RECIPE = 5,   /* entity, id (recipe, or -1 for none) */
    FF_SET_SWITCH = 6,   /* entity, on */
    FF_TAKE = 7,         /* entity, id (item), amount */
    FF_PUT = 8,          /* entity, id (item), amount */
    FF_MINE = 9,         /* id (ore place) */
    FF_CRAFT = 10,       /* id (recipe), amount */
    FF_GIVE_FOR_UNLOCK = 11, /* id (unlock), item, amount */
    FF_GIVE_FOR_STAGE = 12,  /* id (item), amount */
    FF_SELL = 13,        /* entity (a market hall), id (item), amount */
    FF_BUY = 14,         /* entity (a market hall), id (item), amount */
    FF_SET_CREST = 54,     /* amount: the maker's mark of the team, 1 to 12 */
    FF_STOP_CRAFTING = 15, /* nothing: empties the queue of FF_CRAFT; what has begun is finished */
    FF_SET_SPEED = 16,   /* entity (a crafter or extractor), amount (percent): see ff_settings */
    FF_RESET_PIN = 17,   /* entity (a generator or gearbox that is FF_PIN_BROKEN); costs nothing */
    FF_SET_RANK = 49,   /* entity (a clutch); amount: 1 opens first, up to 3, 0 never */
    FF_SET_FILTER = 18,  /* from (an exit of a sorter or splitter), id (FF_LETS_NOTHING and so on), items, item_count */
                         /* a splitter takes only FF_LETS_ANYTHING and FF_LETS_SHARE, with amount (1 to 8) */
    FF_USE_HOMING_STONE = 19, /* nothing: raiders go home without loot; keep still, see FF_HOMING_BEGUN */
    FF_PLACE_PART = 26,  /* entity (a machine), id (item): puts in the key part of its tier */
    FF_EXIT = 28,        /* nothing: on an expedition, begins to leave at the exit one stands in */
    FF_RIDE = 30,        /* entity (a horse or hand cart); from then on FF_MOVE steers it */
    FF_DISMOUNT = 31,    /* nothing else */
    FF_SET_ROUTE = 32,   /* stops, stop_count; entity (an old route without carts) or 0 for a new one */
    FF_ASSIGN_CART = 33, /* entity (a route), id (transport); FF_REMOVE takes away carts and routes */
    FF_PULL_WEAVER = 121, /* entity (a Hedgeweaver), on (1: weave, 0: open). Only somebody small at it */
    FF_SET_DOOR = 34,    /* entity (a door or gate), on (1: shut). ff_hands does it by itself */
    FF_UPGRADE = 35,     /* entity (a machine): pays for its next tier; see ff_settings */
    FF_DRAW = 36,        /* nothing: takes the sword in the hand */
    FF_SHEATHE = 37,     /* nothing: puts it away. FF_BUSY in the middle of a strike, a guard or a blow */
    FF_FIGHT = 38,       /* right, forward, turn, yaw, pitch, reach, buttons; holds until the next one, in place
                          * of FF_MOVE. Without a sword in the hand it is walking */
    FF_REMOVE_MANY = 39  /* items (here the entities, 1 to 50, none twice), item_count: all of them or none.
                          * What the bag can't hold waits in a parcel at the player's feet (FF_TAKE).
                          * The hands send it for a thing that doesn't fit into a full bag. */,
    FF_REPLACE = 41,      /* entity (a belt or lift), id (the transport to lay there instead) */
    FF_GIVE_FOR_CLOCK = 42, /* id (guild clock), item, amount; list 0: mend it, 1 to 4: choose its bonus
                             * (the first choice is free, amount 0). Within 20 m of the clock */
    FF_KEEP_DRAWING = 43,   /* id (guild clock), item (the number of the unlock). Within 20 m */
    FF_EQUIP = 44,          /* id: the weapon; items: armour on head, body and limbs, item_count 3. FF_BUSY while a
                             * sword is drawn nearby */
    FF_REFIT = 45,        /* entity (a machine that digs), id (the machine to set there instead) */
    FF_CALL_HORSE = 77,   /* the nearest free horse of the team comes */
    FF_USE_SKILL = 86,    /* the skill that fits what the player is doing; the server chooses. Beside a machine of the own
                           * guild it lends it a hand */
    FF_STEER_SPIDER = 101, /* on 1: set a clockwork spider down, or go on with the one that waits; 0: let go of it */
    FF_TAKE_SPIDER = 102, /* entity (FfSpider.spider): stop it, take it apart, or put an own one into the bag */
    FF_FLASK = 99,        /* the chosen flask: on 0 throws it where the player looks, 1 lays it at the feet,
                           * 2 chooses the next one */
    FF_GEAR_KEY = 110,    /* a key of gear: on 0 winds the worn spring that needs it most or stops winding, 1 lets
                           * go of the gauntlet, else of the greaves, 2 is what the head of the tool arm does with what
                           * is looked at, or lets go, 3 changes the head */
    FF_LOOK = 58,         /* amount (as FfMe.look): how to look from now on */
    FF_TREAT = 60         /* id (item: a bandage and the like), amount (the part of the body: 0 head, chest, belly,
                           * left arm, right arm, left leg, 6 right leg). A step, a blow or a drawn sword ends it */,
    FF_TREAT_MATE = 92,   /* id (a wounded player of the own team close by): the server chooses the wound and the item */
    FF_GROW = 120         /* nothing: a small player returns to full size, where there is room */
};

/* What an exit of a sorter or splitter lets through. */
enum {
    FF_LETS_NOTHING = 1,
    FF_LETS_ANYTHING = 2,
    FF_LETS_ITEMS = 3,   /* the named ones: at least one, at most FfSettings.most_items */
    FF_LETS_UNNAMED = 4, /* what no exit of the sorter names */
    FF_LETS_OVERFLOW = 5, /* what no other exit has room for */
    FF_LETS_SHARE = 6     /* of a splitter: so many items in each round; the others get one */
};

/* One stop of a horse cart's round. */
typedef struct FfStop {
    uint32_t yard;    /* the entity of a cart yard */
    uint32_t load;    /* 1: load here, 0: unload */
    int32_t only;     /* only this item, or -1 for everything */
    uint32_t reserved;
    const FfPos *via; /* the road from here to the next stop; may be NULL when via_count is 0 */
    size_t via_count;
} FfStop;

typedef struct FfWish {
    uint32_t size;
    uint32_t what;
    int32_t right, forward; /* -127 to 127 */
    uint32_t turn;          /* 1/65536 of a turn for FF_MOVE, 0 to 3 for FF_PLACE */
    uint32_t jump, sprint, on; /* 0 or 1 */
    uint32_t entity;
    uint32_t list;
    int32_t id;
    uint32_t amount;
    FfPos pos;
    FfPort from, to;
    const FfPos *via; /* may be NULL when via_count is 0 */
    size_t via_count;
    int32_t item;     /* FF_GIVE_FOR_UNLOCK, FF_GIVE_FOR_CLOCK and FF_KEEP_DRAWING */
    const FfStop *stops; /* only FF_SET_ROUTE */
    size_t stop_count;
    const int32_t *items; /* only FF_LETS_ITEMS and FF_REMOVE_MANY; else NULL */
    size_t item_count;
    float yaw, pitch; /* only FF_FIGHT: where the hand points as seen from the body, in degrees, to the
                       * right and up; 0 and 50 is a blade at rest */
    int32_t reach;    /* 1 for a thrust, -1 for hands held close, else 0 */
    uint32_t buttons; /* a sum of FF_STRIKE, FF_GUARD, FF_STEP_ASIDE, FF_DUCK and FF_KICK */
} FfWish;

/* FfWish.buttons */
enum { FF_STRIKE = 1, FF_GUARD = 2, FF_STEP_ASIDE = 4, FF_DUCK = 8, FF_KICK = 16 };

/* Answers of ff_can and ff_machine, FfNote.why and FfLook.why. */
enum {
    FF_OK = 0,
    FF_NO_SUCH_THING = 1, FF_TOO_FAR = 2, FF_NOT_YOURS = 3, FF_NOT_UNLOCKED = 4, FF_NOT_ENOUGH_ITEMS = 5,
    FF_NO_ROOM = 6, FF_BLOCKED = 7, FF_PORT_TAKEN = 8, FF_WRONG_PORT = 9, FF_TOO_LONG = 10, FF_TOO_STEEP = 11,
    FF_ACROSS_SITES = 12, FF_NOT_POSSIBLE_HERE = 13, FF_BUSY = 14, FF_NOT_IN_GAME = 15, FF_INVALID = 16,
    FF_TOO_MANY_SITES = 17,
    FF_ONLY_SMALL = 18, /* building and working what is built is for small hands */
    FF_NO_WAY_OUT = 19, /* a Hedgeweaver: nobody would get out from under the skin */
    FF_NO_ROOM_TO_GROW = 20, FF_NOT_WHILE_RIDING = 21, FF_NOT_WHILE_HAULING = 22, FF_NOT_WHILE_FIGHTING = 23,
    FF_ALREADY_SMALL = 24,
    FF_TURNS_BACK = 100, /* only FfLook: the line would run back over itself */
    FF_BAD_CALL = -1 /* a NULL handle, a wrong size, or a mistake inside the library */
};

/* FF_PLAYING: body, bag and what is near have arrived. */
enum { FF_CONNECTING = 0, FF_PLAYING = 1, FF_ENDED = 2 };
/* FfFrame.end */
enum {
    FF_END_OTHER = 1, /* only FfFrame.ended says it */
    FF_END_CLOSED = 2, FF_END_SENT_AWAY = 3, FF_END_ELSEWHERE = 4, /* playing from another place now */
    FF_END_WORLD_FULL = 5, FF_END_NOT_YOU = 6, /* the name belongs to somebody else there */
    FF_END_BAD_NAME = 7, FF_END_NO_SUCH_TEAM = 8, FF_END_NEEDS_CODE = 9, FF_END_WRONG_CODE = 10,
    FF_END_TEAM_FULL = 11, FF_END_VERSION = 20, FF_END_MAP = 21,
    FF_END_STRANGER = 22 /* another computer answers at this address */
};
/* FfBody.moving is a sum of these. */
enum { FF_WALKS = 1, FF_SPRINTS = 2, FF_IN_AIR = 4, FF_CROUCHES = 8, FF_SWIMS = 16 };

/* FfBody.doing and FfMe.doing. A single act, such as building something, shows for as long as its movement takes,
 * about a second, and on while the same is done again within that time. The others last as long as they last.
 * What was refused never shows. */
enum {
    FF_IDLE = 0,
    FF_BUILDING = 1,
    FF_TAKING_AWAY = 2,
    FF_WORKING = 3,   /* set a machine */
    FF_CARRYING = 4,  /* something large, with both hands. Not before there are raids */
    FF_GATHERING = 5, /* by hand: plants, wool, water and the like */
    FF_CRAFTING = 6,  /* by hand */
    /* 7 is the drawing's own (it mends). On a ladder: `at` is the ladder. */
    FF_CLIMBING = 8,
    /* Gathering, told apart by what is nearest. */
    FF_CHOPPING = 9,  /* a tree or a grove, with an axe */
    FF_MINING = 10,   /* a vein or a rock, with a pickaxe */
    FF_OPENING = 11,  /* a door or gate */
    FF_SWITCHING = 12, /* a lever, a switch or a gate of the water */
    FF_HANDLING = 13, /* takes or puts, at a chest, machine, cart or stall */
    FF_EATING = 14,   /* what it is, is in `in_hand`, and so for the next two */
    FF_DRINKING = 15,
    /* From here on gestures. Each lasts as long as it lasts, dancing until they walk off. */
    FF_WAVES = 16,
    FF_BECKONS = 17,
    FF_CHEERS = 18,
    FF_CLAPS = 19,
    FF_NODS = 20,
    FF_SHAKES_HEAD = 21,
    FF_BOWS = 22,
    FF_DANCES = 23,
    FF_POINTS = 24,   /* ahead of them, and up or down with `look_up` */
    FF_TENDING = 25,  /* a wound, as long as it takes */
    FF_MOUNTING = 26,
    FF_DISMOUNTING = 27,
    FF_STOOPING = 28, /* picks up from the ground or lays down */
    FF_DRESSING = 29, /* puts on, or changes what is carried */
    FF_UNSHEATHING = 30,
    FF_SHEATHING = 31,
    FF_WHISTLING = 32, /* calls a horse */
    FF_SMITHING = 33,
    FF_SWINGING = 34, /* strikes at nothing: with the tool `in_hand`, or the bare fist */
    FF_LISTENING = 35, /* stands still with the dowsing rod `in_hand` held out in both hands, until it answers */
    FF_SHRINKING = 36 /* bites into the Millcap Bite `in_hand`; the body is small 0.8 s later */
};

typedef struct FfMe {
    int64_t player; /* -1 until the server has let us in */
    FfPoint feet;   /* where to draw them now */
    FfPoint speed;  /* metres per second */
    FfPos pos;      /* in the simulation, at the end of the last step */
    uint32_t turn;
    uint32_t on_ground;
    /* As others see it: see FfBody. The angle is there at once, the rest comes from the server
     * and shows at the same moment as that of the others. */
    float look_up;
    uint32_t doing;
    uint64_t doing_since;
    uint32_t at;
    int32_t in_hand;
    int32_t worn[7];
    uint32_t look;        /* as chosen, several choices in it: PLACES in crates/api/src/command.rs; 0: never chose */
    /* Gear, as in FfBody. */
    FfPos arm_at;
    int32_t arm_carries;
    uint8_t plates, arm, arm_does, arm_reserved;
    float body, body_before; /* as in FfBody */
    uint64_t body_changed;
} FfMe;

/* Somebody else. The clockwork apprentices are among them: `player` is FF_APPRENTICES and the number of the stand. */
enum { FF_APPRENTICES = 0x20000000 };
typedef struct FfBody {
    uint32_t player;
    uint32_t turn;
    uint32_t moving;
    uint32_t team;
    FfPoint feet;
    float look_up;        /* degrees, up is positive; sent in steps of 3 and evened out like `turn` */
    uint32_t doing;       /* FF_IDLE and so on */
    uint64_t doing_since; /* the tick of 50 ms in which it began, never later than FfFrame.tick */
    uint32_t at;          /* the entity it is done to, or 0: nothing, or nothing we know of. What was
                           * taken away has been in FfFrame.gone already */
    int32_t in_hand;      /* an item, or -1 */
    int32_t worn[7];      /* items, or -1: head, chest, stomach, left arm, right arm, left leg, right leg */
    uint32_t look;        /* as chosen, several choices in it: PLACES in crates/api/src/command.rs; 0: never chose */
    /* What everybody sees of their gear. */
    FfPos arm_at;         /* where the head of the tool arm is or goes, in mm; only while arm_does is not 0 */
    int32_t arm_carries;    /* the item that the claw carries, or -1 */
    uint8_t plates;       /* two bits each for head (bits 0-1), body (2-3) and limbs (4-5): 0 whole, 1 dented,
                           * 2 some plates gone, 3 most gone */
    uint8_t arm;          /* tool arm: 0 none, 1 hook, 2 claw, 3 drill */
    uint8_t arm_does;     /* 0 rests, 1 reaches out, 2 holds on or works, 3 comes back */
    uint8_t arm_reserved;
    float body;            /* how large to draw them beside the land: 1, or 1 / FfFrame.scale for a small builder, and
                            * in between for a moment while that changes */
    float body_before;     /* the same before the last change */
    uint64_t body_changed; /* the tick of 50 ms of that change; 0: never */
} FfBody;

/* A deer, boar or hare in the wild. An arrow hunts it. */
typedef struct FfAnimal {
    uint32_t id;      /* stays for as long as the animal lives */
    uint32_t kind;    /* 0 a deer, 1 a boar, 2 a hare, 3 a wolf, 4 a hound out of its kennel */
    FfPoint feet;
    uint32_t heading; /* 1/65536 of a turn */
    uint32_t fleeing; /* 1: it runs; a hound: it is on its way home */
} FfAnimal;

/* A tool that is put together from parts, in somebody's hand: each one more than its number in the content, so 0 is none.
 * The heads count for each kind of tool by itself. */
typedef struct FfTool {
    uint32_t player; /* as in FfBody */
    uint8_t head, metal, haft, binding;
} FfTool;

/* A clockwork spider, not the one that the player steers. */
typedef struct FfSpider {
    uint32_t spider; /* its number, for FF_TAKE_SPIDER */
    uint32_t team;
    uint32_t turn;   /* 1/65536 of a turn */
    uint32_t lies;   /* 1: it has stopped for good, with its legs drawn in */
    FfPoint feet;
} FfSpider;

/* A horse or a hand cart. FF_TAKE, FF_PUT, FF_REMOVE and ff_machine work with it, too. */
typedef struct FfVehicle {
    uint32_t entity;
    uint32_t team;
    int32_t id;          /* of the transport */
    uint32_t heading;    /* 1/65536 of a turn */
    float speed;         /* metres per second along the heading, below 0 when it goes back */
    uint32_t health;     /* percent */
    uint32_t down;       /* 1: it lies there. Everybody can open it, nobody can ride it. */
    uint32_t rider_away; /* 1: the rider dropped out, a teammate can take it over */
    int64_t rider;       /* the player, or -1 */
    FfPoint feet;        /* where to draw it now; its rider is drawn at the same place */
    FfPos pos;
    uint32_t young;      /* 1: a foal, drawn small */
    uint32_t hound;      /* 0: no clockwork hound; 1 it stays, 2 it follows, 3 it fetches */
    uint32_t wound;      /* what is left of its spring, in percent; at 0 it stands still */
    uint32_t growls;     /* 1: it stands and growls at whoever is before it */
    int64_t minder;      /* the player it belongs with, or -1 */
} FfVehicle;

/* A horse cart that drives a route by itself. ff_machine gives its load. */
typedef struct FfCart {
    uint32_t entity;
    uint32_t team;
    int32_t id;       /* of the transport */
    uint32_t heading; /* 1/65536 of a turn */
    float speed;      /* metres per second */
    uint32_t waits;   /* 1: it stands longer than it has to: a full yard, nothing to load, a blocked road */
    uint32_t route;   /* 0 when it isn't ours */
    uint32_t stop;    /* where it is, or to which it drives */
    FfPoint feet;     /* the middle of its floor, now */
} FfCart;

typedef struct FfRoute {
    uint32_t entity;
    uint32_t reserved;
    const FfStop *stops;
    size_t stop_count;
} FfRoute;

/* Goods on the ground that no bag could hold, of the own team and in sight. FF_TAKE with
 * `entity` empties it; with the last thing it is gone. Nobody is stopped by it. */
typedef struct FfParcel {
    uint32_t entity;
    FfPos pos;
    const FfStack *items;
    size_t item_count;
} FfParcel;

/* Something that came into sight or was just built. */
typedef struct FfBuilt {
    uint32_t entity;
    uint32_t team;
    uint32_t list; /* FF_MACHINE, FF_STRUCTURE or FF_TRANSPORT */
    int32_t id;
    uint32_t turn; /* quarters */
    FfPos pos;     /* the middle of the floor */
    FfPort from, to;     /* only lines */
    const FfPos *points; /* only lines: the whole way, both ends included; else NULL */
    size_t point_count;  /* 0 for everything that is no line */
} FfBuilt;

enum {
    FF_DONE = 1,      /* number */
    FF_REFUSED = 2,   /* number, why */
    FF_JOINED = 3,    /* player, text (the name) */
    FF_LEFT = 4,      /* player */
    FF_WAS_PLACED = 5,  /* entity, player */
    FF_WAS_REMOVED = 6, /* entity, player */
    FF_GOT_ITEMS = 7, /* item, amount */
    FF_CRAFTED = 8,   /* item, amount */
    FF_UNLOCKED = 9,  /* item (the number of the unlock) */
    FF_STAGE_REACHED = 10, /* item (the number of the stage) */
    FF_FINISHED = 11,
    FF_NOT_KNOWN = 12, /* number: nobody can say whether it was done, because the same player has
                       * played from another place meanwhile. It is not tried again */
    FF_CLOCK_CHANGED = 13, /* item (the number of the guild clock): it runs, or has another bonus */
    FF_TRIP_OVER = 70,  /* back home: amount is 1 when what was carried came along */
    FF_DANGER = 87,     /* on an expedition: amount is the danger, 1 to 3; item is 1 when guards have just set off */
    FF_HORSE_DOWN = 40, /* entity; amount is 1 when it threw its rider `player` */
    FF_HORSE_UP = 41,   /* entity */
    FF_ROUTE_SET = 42,  /* entity (the route), player */
    FF_ROUTE_GONE = 43, /* entity (the route), player */
    /* Raid news. */
    FF_SIGNED_UP = 20,      /* item (the hour); amount have agreed, number are needed */
    FF_SIGN_UP_CLOSED = 21, /* item (the hour); amount is 1 when enough agreed */
    FF_NO_RAID = 22,        /* item (the hour) */
    FF_RAID_STARTED = 23,   /* amount is 1 when raiders come here, 0 when we go there */
    FF_RAID_ENDED = 24,     /* amount is 1 when it counted */
    FF_WALL_ATTACKED = 25,  /* entity */
    FF_WALL_BROKEN = 26,    /* entity */
    FF_PART_STOLEN = 27,    /* entity (the machine), item */
    FF_PART_DROPPED = 28,
    FF_PART_BACK = 29,      /* entity */
    FF_PART_LOST = 30,      /* entity, item */
    FF_ALARM_RANG = 31,     /* entity (the tool), amount (raiders seen, or 0) */
    FF_WALL_STANDS = 44,    /* entity */
    FF_IN_SACK = 45,        /* item, amount */
    FF_TOOL_BEATEN = 59,    /* entity */
    FF_WAS_FALSE = 60,      /* entity */
    FF_WAS_REAL = 61,       /* entity */
    FF_FLOOR_TRIED = 113,   /* entity: the floor this player knocked on; amount is 1 when it was hollow */
    FF_HAND_LENT = 137,     /* player lends entity (a machine) a hand: amount percent faster for number seconds */
    FF_VEIN_FOUND = 140,    /* player put a vein with item on the map of the own team; amount is 1 when it is a lode */
    FF_GUARD_RISES = 114,   /* entity: the own post, wound up before, whose guard gets up again */
    FF_SPIDER_STOPPED = 122, /* player (FfSpider.spider); amount is 1 when it is of the own team; number says why: 1 a
                              * hand, 2 a trap or guard, 3 something came down on it, 4 water, 5 the spring has run
                              * down, 6 too far off, 7 its owner was struck; after 6 and 7 it only waits */
    FF_SPIDER_APART = 123,  /* player: who took it apart; amount is 1 when it was of the own team; item: the unlock
                             * that the others learned, or -1 */
    FF_SIGN_SEEN = 120,     /* item, amount, entity: own goods seen there by their sign; no entity: on somebody */
    FF_SIGN_BACK = 121,     /* item, amount: own goods that others had stolen are back in the own hands */
    FF_SIGN_SOLD = 124,     /* item, amount: somebody sold stolen goods of the own team at a Market Hall */
    /* A very rare find, wherever it is. item: its kind, a place among the finds of the content. */
    FF_FIND_FORETOLD = 64, /* item: it will come down soon; where: FfFrame.finds */
    FF_FIND_FELL = 65,     /* item */
    FF_FIND_OPENED = 66,   /* item; amount is 1 when the own team has it, else 0 */
    FF_FIND_GONE = 67,     /* item: nobody came for it */
    FF_HOMING_BEGUN = 74,  /* amount: seconds until the homing stone takes the player home */
    FF_HOMING_BROKEN = 75, /* the way home broke off */
    FF_CAME_HOME = 76,     /* home, beside the stone */
    /* A great fair, plague or siege. item: its kind, a place among the calls of the content. */
    FF_CALL_FORETOLD = 80, /* item: where: FfFrame.calls */
    FF_CALL_BEGAN = 81,    /* item */
    FF_CALL_ANSWERED = 82, /* item; amount is 1 when the own team won the prize, else 0 */
    FF_CALL_OVER = 83,     /* item */
    FF_TREATING = 84,       /* item, amount (the part, as for FF_TREAT); number is 0 when it was broken off */
    FF_TREATED = 85,        /* item, amount (the part): it works and is used up */
    FF_TREATING_MATE = 112  /* player (the other of the two), item, amount (the part); number is 1 when it begins,
                             * 2 when it worked, 0 when it was broken off */
};

typedef struct FfNote {
    uint32_t what;
    uint32_t number; /* what ff_send gave */
    int32_t why;
    uint32_t player;
    uint32_t entity;
    int32_t item;
    uint32_t amount;
    uint32_t reserved;
    const char *text; /* or NULL */
} FfNote;

/* What the big delivery that ends the stage asks for. */
typedef struct FfDelivery { int32_t item; uint32_t all, missing; } FfDelivery;

/* An unlock for which something was brought. For all others FfUnlock.cost is missing. */
typedef struct FfBegun {
    int32_t unlock;
    uint32_t reserved;
    const FfStack *missing;
    size_t missing_count;
} FfBegun;

/* What the market sells to the team. */
typedef struct FfOffer {
    int32_t item;
    uint32_t left;  /* pieces today */
    uint64_t price; /* coins for one piece */
} FfOffer;

/* How the own team is doing. What it has unlocked is in FfCatalogue. */
typedef struct FfTeam {
    uint32_t size;
    uint32_t team;
    int32_t stage;     /* place in FfCatalogue.stages */
    uint32_t finished; /* the last delivery of the last stage is made */
    uint64_t coins;
    const FfDelivery *delivery;
    size_t delivery_count;
    const FfBegun *begun;
    size_t begun_count;
    const FfOffer *offers;
    size_t offer_count;
    const char *join_code; /* 8 letters that let others into the team, to show and to read out; NULL
                            * without a server, and until it has let us in */
} FfTeam;

/* A door or gate that has moved. */
typedef struct FfDoor {
    uint32_t entity;
    uint32_t shut; /* 0 or 1 */
} FfDoor;

/* What somebody does with a sword. */
enum {
    FF_AT_REST = 0, FF_WINDS_UP = 1, FF_STRIKES = 2, FF_RECOVERS = 3,
    FF_REELS = 4, /* beaten back or exhausted */
    FF_GUARDS = 5, FF_STEPS_ASIDE = 6,
    FF_LIES = 7,  /* on the ground and out of the fight */
    /* knocked down, still in the fight: lies there, covers up, rolls away, gets up */
    FF_KNOCKED_DOWN = 8, FF_COVERS_UP = 9, FF_ROLLS_AWAY = 10, FF_RISES = 11,
    /* joined to the nearest other one who is the other half of it: a hold on the feet, carried back after
     * somebody ran into them, and on the ground. The first of each two is the one who has hold */
    FF_HAS_HOLD = 12, FF_IS_HELD = 13, FF_CARRIES = 14, FF_IS_CARRIED = 15, FF_PINS = 16, FF_IS_PINNED = 17,
    /* head and chest down; `spent` is 1 while they lean to the left and 2 to the right */
    FF_DUCKS = 18,
    /* a kick to the body, a low one to a leg, a shove with both hands */
    FF_KICKS = 19, FF_KICKS_LOW = 20, FF_SHOVES = 21,
    /* ducked with the guard up; `spent` as for FF_DUCKS */
    FF_DUCKS_GUARDING = 22
};

/* Somebody with a sword in the hand, at the moment that is drawn. Whoever is also in FfFrame.bodies has
 * the same number there. */
typedef struct FfSword {
    uint32_t player;
    uint32_t team;
    FfPoint feet;
    float turn;         /* where the body faces, in degrees, clockwise from north */
    float yaw, pitch;   /* where the blade points as seen from the body, in degrees, to the right and up */
    float reach, lift;  /* how much further out and higher the hands are, in metres */
    uint32_t doing;
    uint32_t stab;      /* 1: a thrust, 0: a cut */
    uint32_t spent;     /* 1: this strike has met something and does no more harm. In a hold (FF_HAS_HOLD and on): what
                         * they begin to do, 0 nothing, 1 a punch, 2 a knee, 3 a takedown, 4 getting free, 5 turning it
                         * round */
    float since;        /* seconds since `doing` began */
    float length;       /* seconds that FF_WINDS_UP takes in all */
    float side;         /* from where on the clock a strike comes or a guard covers, in degrees: 0 above,
                         * 90 right, -90 left, seen by whoever holds the sword */
    uint32_t own;       /* 1 for the player's own, which obeys at once. It is the first one */
    uint32_t weapon;    /* 0 longsword, 1 axe, 2 mace, 3 dagger, 4 fists, 5 bow, 6 sword and shield,
                         * 7 gale, 8 frost, 9 ember staff */
    uint32_t armour[3]; /* head, body, limbs: 0 work clothes, 1 padded, 2 riveted, 3 plate */
    uint32_t made[6];   /* what the weapon is put together from. The metal of its head, or of a bow its limbs: 0 steel, 1 oak,
                         * 2 iron, 3 bronze, 4 crucible steel, 5 damask, 6 sky steel, 7 copper, 8 brass, 9 lead, 10 silver,
                         * 11 gold, 12 birch, 13 pine. The handle: 0 plain, 1 shaped, 2 long, 3 short. The fitting: 0 none, 1 counterweight,
                         * 2 heavy collar, 3 broad guard. The handle's material: 0 oak, 1 carved oak, 2 iron, 3 steel,
                         * 4 brass, 5 birch, 6 pine. The wrap: 0 none, 1 leather, 2 rope, 3 linen, 4 wool, 5 silk, 6 silver wire, 7 sky
                         * wire. The fitting's metal: 0 iron, 1 lead, 2 copper, 3 bronze, 4 brass, 5 steel, 6 silver, 7 gold */
    uint32_t shell[3];  /* what the armour is of. Rings and plate: 0 steel, 1 iron, 2 bronze, 3 crucible steel, 4 damask,
                         * 5 sky steel, 6 copper, 7 brass, 8 silver, 9 gold. Padded: 0 linen, 1 wool, 2 silk, 3 leather */
    uint32_t plates;    /* two bits each for head (bits 0-1), body (2-3) and limbs (4-5): 0 whole, 1 dented,
                         * 2 some plates gone, 3 most gone */
} FfSword;

enum {
    FF_STRUCK = 1,    /* by, who, part, damage, at */
    FF_BLOCKED_BLOW = 2, FF_PARRIED = 3, /* by, who (who held the guard), at */
    FF_CLASHED = 4,   /* by, at: two blades, or a blade and a wall */
    FF_FELL = 5,      /* by, who */
    FF_GOT_UP = 6,    /* who */
    FF_NEW_BREATH = 7, /* who; damage is the life that came back, 0 for others */
    FF_CHANTING = 8,   /* by, at: a spell is being called */
    FF_SPELL_AIMED = 9, /* by, at: a mark lies; part is the spell, 0 to 2 */
    FF_SPELL_BURST = 10, /* by, at; who is how many it met, part the spell */
    FF_SPELL_BROKEN = 11, /* by, at: the call is lost */
    FF_TOUCHED = 12    /* by, who, part (-1: the guard), at: a strike of or against the player meets something on
                        * this screen, once a strike. The word on what it did, FF_STRUCK, FF_BLOCKED_BLOW or
                        * FF_PARRIED, follows a good moment later, or never if it missed after all. Only for what is
                        * felt at once: sparks, sounds, the arm that sticks */
};

typedef struct FfBlow {
    uint32_t what;
    uint32_t by;
    uint32_t who;
    int32_t part;  /* 0 head, 1 chest, 2 belly, 3 left and 4 right arm, 5 left and 6 right leg, or -1 */
    float damage;  /* in points; a whole life has 100. 0 when a blow only pushes,
                    * and for a blow between others: how badly they are hurt is not told */
    uint32_t felt; /* 1: FF_TOUCHED has shown this blow already, and as what it turned out to be */
    FfPoint at;
} FfBlow;

typedef struct FfArrow {
    uint32_t by;
    uint32_t reserved;
    FfPoint at;
    FfPoint way;  /* where it flies, in metres a second */
} FfArrow;

/* The mark of a spell that has not burst yet. */
typedef struct FfSpell {
    uint32_t by;    /* of a flask: 0 to 5 how its cloud looks (smoke, tar, fire, blast, frost, decoy), 6 it lies unbroken */
    uint32_t spell; /* 0 gale, 1 frost, 2 ember, 3 a flask that lies or has burst */
    FfPoint at;     /* the middle of the mark */
    float radius;   /* in metres */
    float left;     /* seconds until it bursts */
} FfSpell;

/* Everything about fights. */
typedef struct FfFights {
    uint32_t size;
    uint32_t armed;        /* 1: the player has a sword in the hand */
    const FfSword *swords; /* all in sight */
    size_t sword_count;
    const FfBlow *blows;   /* since the last ff_update, in order */
    size_t blow_count;
    uint32_t life;         /* of the player, in hundredths of what is whole */
    uint32_t parts[7];     /* the same for the parts of the body, in the order of FfBlow.part */
    uint32_t lies;         /* 1: the player lies on the ground */
    float gets_up_in;      /* seconds until then */
    const FfArrow *arrows; /* all in the air */
    size_t arrow_count;
    const FfSpell *spells; /* all marks that lie */
    size_t spell_count;
    float breath;          /* of the player: 1 is full */
    float strike_breath;   /* what the next strike or shot takes of it, 0 without a weapon */
    float hold_least;      /* bow or staff: seconds of holding after which it can be let go, else 0 */
    float hold_most;       /* and after which it gives the most: a steady arrow, a wider spell */
    float answer;          /* for so many seconds more the next strike is a quick one: after a parry, or a punch that landed */
    uint32_t reserved;
} FfFights;

/* A very rare find that is foretold, lies somewhere, or was opened and is not yet empty. One
 * opens it by standing by it: two teams there hold each other up. */
typedef struct FfFind {
    uint32_t number; /* never twice in a world */
    uint32_t kind;   /* a place among the finds of the content */
    FfPos pos;
    float falls_in; /* seconds until it comes down; 0 once it lies there */
    float gone_in;  /* seconds until it is gone if nobody has it; 0 once somebody has */
    uint32_t percent; /* how far whoever holds the place has come */
    uint32_t holder;  /* 0 nobody, 1 the own team, 2 another */
    uint32_t opened;  /* 0 not yet, 1 by the own team, 2 by another */
    uint32_t left;    /* for the own team: things still in it, taken by standing by it */
} FfFind;

/* A great fair, plague or siege that is foretold or on, or has something of ours waiting. One
 * takes part by going there; goods in the bags of those who stand by are handed over. */
typedef struct FfCall {
    uint32_t number; /* never twice in a world */
    uint32_t kind;   /* a place among the calls of the content */
    FfPos pos;
    float begins_in; /* seconds until it begins; 0 once it is on */
    float ends_in;   /* seconds until it is over; 0 once it is */
    uint32_t given;  /* of the wanted goods, by the own team */
    uint32_t answered; /* 1: the own team has the prize */
    uint32_t left;   /* for the own team: things still waiting there */
} FfCall;

/* What there is to draw. Grows only at its end; `size` says how much is there. */
typedef struct FfFrame {
    uint32_t size;
    int32_t state;     /* FF_CONNECTING, FF_PLAYING, FF_ENDED */
    const char *ended; /* why, for a person to read; NULL while it goes on */
    FfMe me;
    const FfBody *bodies;
    size_t body_count;
    const FfBuilt *built; /* since the last ff_update; `gone` comes before `built` */
    size_t built_count;
    const uint32_t *gone;
    size_t gone_count;
    const FfNote *notes; /* since the last ff_update, in order */
    size_t note_count;
    const FfStack *slots; /* the whole own bag */
    size_t slot_count;
    uint64_t tick;        /* of 50 ms, that is drawn of all factories */
    float tick_part;      /* 0 to 1: the way to the next one */
    uint32_t reserved;
    const FfTeam *team;   /* never NULL */
    const FfVehicle *vehicles; /* all in sight */
    size_t vehicle_count;
    uint32_t riding; /* the vehicle the player is on, or 0 */
    uint32_t moving; /* the player: a sum of FF_WALKS and so on, as in FfBody */
    const FfCart *carts; /* all of the own team, others in sight */
    size_t cart_count;
    const FfRoute *routes; /* of the own team */
    size_t route_count;
    const FfDoor *doors;  /* since the last ff_update, in order, after `built`. New ones are open */
    size_t door_count;
    uint32_t end;     /* why, once it is FF_ENDED: FF_END_OTHER and so on; else 0 */
    uint32_t came_in; /* 1: the player was let in at least once, so a broken line is one that was lost */
    float next_try;   /* seconds until the next try to connect; 0 while one runs or the line stands */
    uint32_t reserved3;
    const FfFights *fights; /* never NULL */
    const FfParcel *parcels; /* all of the own team in sight */
    size_t parcel_count;
    uint32_t land; /* counts up when the player is on other land, as after a crossing to or from
                    * an expedition: ask ff_land and ff_tile anew and drop what was built from them */
    uint32_t destination; /* 0 home, else one-based pack index, counting round_map first if present */
    const FfFind *finds; /* all there are, near or far */
    size_t find_count;
    const FfAnimal *animals; /* the game in the wild that is near */
    size_t animal_count;
    const FfCall *calls; /* all there are, near or far */
    size_t call_count;
    const FfSpider *spiders; /* in sight */
    size_t spider_count;
    uint32_t steers; /* 1: the player steers a clockwork spider. `me` is where it is, FfEyes are its lens, and the
                      * own body is among `bodies` */
    uint32_t waits_in_hand; /* what the own right hand holds while it has nothing to do: 0 nothing, 1 the hammer (there is
                             * something to build in it), otherwise 2 + the item (a tool of the bag) */
    const FfTool *tools; /* of the `bodies` whose `in_hand` is a tool that is put together from parts */
    size_t tool_count;
    FfTool own_tool; /* the same for `me.in_hand`, or for what waits in the hand */
    uint32_t scale;  /* so many times larger than what is built is the land, and 1 in most worlds. All places and
                      * lengths here count what a builder measures: divided by this they are those of the land */
} FfFrame;

/* What a machine is doing, or the first thing that keeps it from working. */
enum {
    FF_RESTS = 0, /* nothing to do by itself: chests, splitters, engines nobody needs now */
    FF_RUNS = 1, FF_WAITS_FOR_INPUT = 2, FF_OUTPUT_FULL = 3,
    FF_NO_POWER = 4, /* it hangs on shafts, but no generator there can run */
    FF_SWITCHED_OFF = 5, FF_NO_RECIPE = 6,
    FF_SLOWED = 7, /* works with `power` percent of what it needs: a warning that the pin will break */
    /* The shaft network was overloaded. All of it stands still until somebody puts its safety
     * pin back: FF_RESET_PIN at any of its generators or gearboxes, which say this too. */
    FF_PIN_BROKEN = 8,
    FF_NO_EXIT = 9, /* something has arrived at a sorter that none of its exits is for */
    FF_NOT_CONNECTED = 10, /* it needs power and no shaft leads to it */
    FF_NO_FUEL = 11 /* a generator without anything to burn */
};

/* A machine, chest, splitter, merger or gearbox. */
typedef struct FfNearMachine {
    uint32_t entity;
    uint32_t state;
    int32_t progress; /* 0 to 1000, -1 when it isn't working */
    uint32_t power;   /* percent */
    int32_t recipe;   /* -1 for none */
    uint32_t first_store, store_count; /* its part of FfNear.stores */
} FfNearMachine;

/* Goods that lie behind an opening: an ingredient, fuel or product. Several can share an
 * opening. A chest shows at each exit what leaves next, a splitter, merger or sorter what
 * waits there for room on the belt. */
typedef struct FfNearStore {
    uint32_t port; /* place in the list of ports; 255 when no belt reaches it */
    int32_t item;
    uint32_t amount;
    uint32_t most; /* that can lie there; 0 when that depends on what else is inside */
} FfNearStore;

typedef struct FfNearBelt {
    uint32_t entity;
    uint32_t first_good, good_count; /* its part of FfNear.goods, from its end to its start */
    float length; /* metres, along FfBuilt.points */
} FfNearBelt;

/* Lies along + (along_next - along) * tick_part metres behind the start of its belt. It
 * gets on at 0 and is gone in the tick in which it reaches `length`. */
typedef struct FfNearGood {
    int32_t item;
    float along, along_next;
} FfNearGood;

/* A pipe with what runs through its network: all pipes and tanks that hang together. It is
 * counted once a second. Right after loading or building nothing is known for a second. */
typedef struct FfNearPipe {
    uint32_t entity;
    uint32_t network; /* the same for all pipes that hang together; changes with building */
    int32_t liquid;   /* -1 when nothing ran through or waits in a tank */
    uint32_t litres;  /* in the last second, through the whole network */
} FfNearPipe;

/* The factories around a place, all at the same tick. The tables change only with `tick`
 * and when a player does something, so it is enough to hand them on once a tick, and to
 * move the goods in between by FfFrame.tick_part. */
typedef struct FfNear {
    uint32_t size;
    uint32_t waiting; /* so many sites stand still, because they are sent again */
    uint64_t tick;
    float tick_part;
    uint32_t reserved;
    const FfNearMachine *machines;
    size_t machine_count;
    const FfNearStore *stores;
    size_t store_count;
    const FfNearBelt *belts;
    size_t belt_count;
    const FfNearGood *goods;
    size_t good_count;
    const uint32_t *speeds; /* one for each of `machines`: the speed that is set, in percent */
    const FfNearPipe *pipes;
    size_t pipe_count;
} FfNear;

typedef struct FfMachine {
    int32_t recipe;   /* -1 for none */
    uint32_t on;
    int32_t progress; /* 0 to 1000, -1 when it isn't working */
    uint32_t power;   /* percent */
    uint32_t state;   /* FF_RUNS and so on */
} FfMachine;

/* An exit of a sorter. */
typedef struct FfExit {
    uint32_t port;  /* place in the list of openings, as for FF_SET_FILTER */
    uint32_t lets;  /* FF_LETS_NOTHING and so on */
    const int32_t *items; /* with FF_LETS_ITEMS; with FF_LETS_SHARE one number, the share */
    size_t item_count;
} FfExit;

/* For the window of a machine or junction: what a player can set and has set, how it does, and
 * its power network. Grows only at its end. */
typedef struct FfSettings {
    uint32_t size;
    uint32_t on;
    uint32_t speed;   /* percent */
    uint32_t fastest; /* the highest speed for FF_SET_SPEED; the lowest is 1. 0: it has only one speed */
    uint32_t watts;   /* what it draws while it works, at this speed */
    uint32_t most_items; /* that an exit can name with FF_LETS_ITEMS. 0: it is no sorter */
    uint32_t tier;    /* how often it was improved; 0: the plain machine */
    uint32_t tiers;   /* how often it can be */
    int32_t key_part; /* the item its tier asks for, or -1 */
    uint32_t part_missing; /* 1: that isn't in, so it works like the tier before */
    const FfExit *exits; /* of a sorter */
    size_t exit_count;
    int32_t about;    /* the item it waits for (FF_WAITS_FOR_INPUT), has no room for (FF_OUTPUT_FULL) or
                       * has no exit for (FF_NO_EXIT): the first if there are several. Else -1 */
    int32_t worked;   /* percent of the last minute that it was at work, at whatever speed. Counts anew
                       * after a new recipe and when its site is sent again. -1: nothing to say */
    /* The shaft network it hangs on, in watts; all 0 without one. */
    uint64_t supply;  /* what the generators can give now */
    uint64_t demand;  /* what the machines at work ask for; more than `supply`: all of them slow down */
    uint64_t most;    /* if all its machines worked at once, each at the speed that is set */
} FfSettings;

typedef struct FfOnBelt {
    int32_t item;
    float along; /* 0 at the start of the belt, 1 at its end */
} FfOnBelt;

/* ---- The land. It never changes. ---- */

/* It is a square of `tiles` times `tiles` tiles, each FF_TILE metres wide. */
#define FF_TILE 128
#define FF_HEIGHTS 65 /* points along a side of a tile, one every 2 m */
#define FF_WATERS 17  /* one every 8 m */
#define FF_DRY (-100000.0f)

/* FfTile.ground */
enum {
    FF_GRASS = 0, FF_FOREST = 1, FF_HEATH = 2, FF_ROCK = 3, FF_SAND = 4, FF_ROAD = 5, FF_BED = 6 /* under water */,
    FF_MARSH = 7, FF_FLOWERS = 8, FF_PALE_ROCK = 9, FF_RED_ROCK = 10, FF_SNOW = 11
};

/* A sort of tree or rock. The box that stops a body is upright and unturned. */
typedef struct FfThingKind {
    const char *id;
    float half_width, height; /* metres, of that box at scale 1 */
} FfThingKind;

/* A place where something can be dug out: by hand with FF_MINE, or by a machine on it. */
typedef struct FfOre {
    int32_t number; /* FfWish.id for FF_MINE, and FfLook.ore */
    int32_t resource;
    int32_t item;
    uint32_t purity; /* percent */
    uint32_t site;
    FfPos pos;
} FfOre;

typedef struct FfLand {
    uint32_t size;
    uint32_t tiles; /* along one side */
    double corner;  /* metres: x and also z of the south-west corner */
    const FfThingKind *thing_kinds;
    size_t thing_kind_count;
    const FfOre *ores;
    size_t ore_count;
} FfLand;

/* A tree or a rock. Its foot is on the ground. */
typedef struct FfThing {
    uint32_t kind; /* place in FfLand.thing_kinds */
    float x, y, z; /* metres, in the world */
    float turn;    /* 0 to 1 of a full turn, clockwise */
    float scale;
} FfThing;

/* Rows go from south to north, points in a row from west to east:
 * point (column, row) is at [row * FF_HEIGHTS + column]. The last column and row are the
 * first ones of the neighbour, so tiles join without a gap. At the eastern and northern
 * edge of the map they repeat the last point: nobody can go beyond it.
 *
 * Every square is two flat triangles, split from its south-west to its north-east corner.
 * Draw exactly these, or feet sink in or hover. Water is split the same way on its own
 * squares; a square with a dry corner has no water. */
typedef struct FfTile {
    uint32_t size;
    uint32_t column, row;
    uint32_t reserved;
    const float *heights;  /* FF_HEIGHTS * FF_HEIGHTS, metres */
    const uint8_t *ground; /* the same points, FF_GRASS and so on */
    const float *water;    /* FF_WATERS * FF_WATERS, metres, or FF_DRY */
    const FfThing *things;
    size_t thing_count;
} FfTile;

/* ---- The catalogue ---- */

/* What an opening is for. */
enum { FF_FOR_BELT = 1, FF_FOR_PIPE = 2, FF_FOR_SHAFT = 3 };

/* An opening, before the thing is turned. Its place in the list is FfPort.port. */
typedef struct FfOpening {
    uint32_t carries; /* FF_FOR_BELT and so on */
    uint32_t out;     /* 1: goods come out here, 2: both ways, on a pipe cross */
    FfPos pos;        /* from the middle of the floor */
    FfPos way;        /* a step of length 1 out of the thing */
} FfOpening;

typedef struct FfThingRef { uint32_t list; int32_t id; } FfThingRef;
typedef struct FfFuel { int32_t item; uint32_t milliseconds; } FfFuel;

/* FfBuildable.sort */
enum {
    FF_EXTRACTOR = 1, FF_CRAFTER = 2, FF_GENERATOR = 3, FF_STORAGE = 4, FF_POWER_STORAGE = 5, FF_SPECIAL = 6,
    FF_BELT = 11, FF_LIFT = 12, FF_SPLITTER = 13, FF_MERGER = 14, FF_SORTER = 15, FF_PIPE = 16, FF_PUMP = 17,
    FF_SHAFT = 18, FF_GEARBOX = 19, FF_CART = 20, FF_RAIL = 21, FF_BOAT = 22, FF_MOUNT = 23, FF_HAND_CART = 24,
    FF_PIPE_CROSS = 25, FF_POST = 26, FF_CLUTCH = 27, FF_SKIFF = 28, FF_HOUND = 29,
    FF_STEAM_WAGON = 30, FF_AIRSHIP = 31,
    FF_WALLS_AND_FLOORS = 32,
    FF_SIGNAL_LEVER = 41, FF_SIGNAL_SENSOR = 42, FF_SIGNAL_GATE = 43
};

/* A machine, transport or structure. What doesn't apply is 0. */
typedef struct FfBuildable {
    uint32_t list; /* FF_MACHINE, FF_TRANSPORT or FF_STRUCTURE */
    int32_t id;
    const char *key;  /* the text id */
    const char *name; /* for people */
    uint32_t sort;
    uint32_t unlocked;
    int32_t stage;
    FfPos extent; /* mm: east to west, height, south to north; 0 for lines */
    const FfOpening *ports;
    size_t port_count;
    const FfStack *cost;
    size_t cost_count;
    uint32_t cost_per_mm; /* `cost` once for every started piece of this length; 0: once */
    uint32_t max_length_mm;
    uint32_t max_slope; /* percent */
    uint32_t per_minute; /* items: carried, or dug out at 100% purity */
    uint32_t power_w, gives_w;
    uint32_t slots;
    uint32_t health;
    const int32_t *extracts; /* resources */
    size_t extract_count;
    const FfFuel *fuels;
    size_t fuel_count;
} FfBuildable;

typedef struct FfItem {
    const char *key, *name;
    uint32_t form;  /* 0 solid, 1 liquid, 2 gas */
    uint32_t stack; /* pieces in a slot */
    int32_t stage;
    uint32_t raw;
    uint32_t value; /* coins that the market pays; 0: it doesn't take this */
    uint32_t color; /* of a liquid, 0xRRGGBB; 0 for the others */
} FfItem;

typedef struct FfRecipe {
    const char *key, *name;
    int32_t stage;
    uint32_t unlocked;
    uint32_t by_hand;
    uint32_t milliseconds;
    int32_t power_w; /* -1: that of the machine */
    uint32_t reserved;
    const int32_t *machines;
    size_t machine_count;
    const FfStack *inputs;
    size_t input_count;
    const FfStack *outputs;
    size_t output_count;
} FfRecipe;

typedef struct FfResource { const char *key, *name; int32_t item; uint32_t reserved; } FfResource;

typedef struct FfStage {
    const char *key, *name;
    uint32_t order;
    uint32_t reserved;
    const FfStack *delivery; /* for a full team; FfTeam.delivery is what counts */
    size_t delivery_count;
} FfStage;

typedef struct FfUnlock {
    const char *key, *name;
    int32_t stage;
    uint32_t how; /* 0 from the start, 1 milestone, 2 research, 3 found */
    uint32_t order;
    uint32_t state; /* 0 not yet possible, 1 goods can be brought, 2 the team has it */
    const FfStack *cost;
    size_t cost_count;
    const int32_t *needs; /* other unlocks */
    size_t need_count;
    const FfThingRef *gives;
    size_t give_count;
} FfUnlock;

/* Except for `buildables`, the place in a list is the number used everywhere else. */
typedef struct FfCatalogue {
    uint32_t size;
    uint32_t reserved;
    const FfBuildable *buildables; /* machines, then transports, then structures */
    size_t buildable_count;
    const FfItem *items;
    size_t item_count;
    const FfRecipe *recipes;
    size_t recipe_count;
    const FfResource *resources;
    size_t resource_count;
    const FfStage *stages; /* not in their order: see FfStage.order */
    size_t stage_count;
    const FfUnlock *unlocks;
    size_t unlock_count;
} FfCatalogue;

/* ---- Looking and building ---- */

/* For ff_hold, instead of a list: empty hands, taking things away, and choosing what to
 * copy. FF_SECTION is a copy in hand; only FfHands and FfLook say so. */
enum { FF_NOTHING = 0, FF_REMOVER = 100, FF_COPIER = 101, FF_SECTION = 102 };
enum { FF_NO_GHOST = 0, FF_GHOST_BLOCK = 1, FF_GHOST_LINE = 2, FF_GHOST_MARK = 3, FF_GHOST_SECTION = 4 };

/* A thing or a line that is planned, to be drawn as a ghost. */
typedef struct FfPiece {
    uint32_t list;
    int32_t id;
    uint32_t turn;    /* quarters */
    uint32_t reserved;
    FfPos pos;        /* the middle of the floor; of a line its start */
    FfPos extent;     /* before turning; 0 for lines */
    const FfPos *points; /* of a line: the whole way */
    size_t point_count;
} FfPiece;

/* A foot under something that hangs over uneven land. */
typedef struct FfFoot {
    FfPos pos;        /* what it stands on */
    int32_t high_mm;  /* from there to the underside */
} FfFoot;

/* What the player looks at, and what a click would do. */
typedef struct FfLook {
    uint32_t size;
    uint32_t hit;     /* 0: only sky */
    uint32_t entity;  /* 0: none, it is the land */
    int32_t ore;      /* the ore place there, or -1 */
    FfPoint point;    /* where the look ends */
    double distance;  /* metres */
    uint32_t ghost;   /* FF_GHOST_MARK: the things in `marked` would be taken away or copied */
    uint32_t list;    /* of a block or line */
    int32_t id;
    uint32_t turn;    /* quarters */
    FfPos pos;        /* the middle of the floor; of a row that of the first */
    FfPos extent;     /* before turning, as in FfBuildable */
    const FfPos *points; /* of a line: the whole way so far. A single one is the opening where it would begin.
                          * Of a block: the places of the whole row or area, one or more.
                          * Of FF_GHOST_MARK: two corners of the area that is being copied, or none */
    size_t point_count;
    FfPort from, to;  /* the openings that a line has caught; entity 0 for none */
    uint32_t ready;   /* 1: a click sends wishes. 0: it only sets a point of a line */
    int32_t why;      /* FF_OK, or why it can't be done */
    const FfStack *cost; /* of all of it, also when it can't be done */
    size_t cost_count;
    const uint32_t *marked; /* of FF_GHOST_SECTION: what moves, where it still stands. Empty for a copy.
                             * Of a FF_GHOST_BLOCK that is FF_BLOCKED: what stands in its way */
    size_t marked_count;
    const FfPiece *pieces; /* of FF_GHOST_SECTION: where everything would stand. `pos` and `turn` are its middle */
    size_t piece_count;
    const FfFoot *feet; /* those it would get, of a block or section that can stand */
    size_t foot_count;
    FfPos steep;      /* with FF_TOO_STEEP of a block or section: the worst place of the land under it, */
    int32_t steep_mm; /* how far the land lies above the underside there, or below it when negative; 0: it is not the land */
    int32_t steep_most_mm; /* and how far it may */
    uint32_t leans;   /* a living tree or rock that a block or section meets: 1 stands in its place, and goes without
                       * giving anything if the place is allowed; 2 stands against it, and anybody may fell it: its
                       * stump then stays as dead support. 0: none */
    FfPos leans_at;   /* its foot */
    uint32_t bend;       /* with FF_TURNS_BACK: 1 when bend_at is the corner that can't be built, 2 when bend_end is */
    FfPos bend_at;       /* also the nearest place to end the line that would work */
    FfPos bend_end;
} FfLook;

/* ---- The hands and the eyes, frame by frame ---- */

/* The keys of building, for FfFingers. */
enum {
    /* Pulled with something in hand: a row or an area of it, a copy too. With a belt in hand and
     * no opening in view: every slower belt in the area becomes this one. While taking away, from
     * the bare ground: marks everything in the area, and holding the button then takes it away. */
    FF_KEY_PLACE = 1,
    FF_KEY_REMOVE = 2,     /* held: takes away what is looked at; pressed shortly: FF_KEY_PLACE does, held */
    FF_KEY_MANY = 4,       /* while taking away: adds what is looked at to what goes together. While placing: no belts
                            * or shafts come along by themselves. While drawing a belt: the same one for every
                            * pair of the row. With FF_KEY_SAME: picks up what is looked at, to move it */
    FF_KEY_TURN = 8, FF_KEY_TURN_BACK = 16, /* a quarter */
    FF_KEY_GRID = 32,      /* the fine grid, on or off */
    FF_KEY_BACK = 64,      /* one step back, at last with empty hands */
    FF_KEY_KEEP = 128,     /* the ghost stays where it is, or follows the look again */
    FF_KEY_SAME = 256,     /* takes the same in hand as what is looked at; while taking away: only that kind goes;
                            * while copying: picks up all that is chosen, to set it down elsewhere */
    FF_KEY_USE = 512,      /* with empty hands: FF_FELT_USES */
    FF_KEY_RIGHT = 1024, FF_KEY_LEFT = 2048, FF_KEY_AWAY = 4096, FF_KEY_NEAR = 8192, /* move a kept ghost */
    FF_KEY_COPY = 16384,   /* then a click copies one thing, a pull all in an area; with FF_KEY_MANY more can follow */
    FF_KEY_UNDO = 32768, FF_KEY_REDO = 65536, /* the last step of building or taking away */
    /* Held, the keys for height, turning and moving repeat by themselves. These two only repeat:
     * each notch still comes in FfFingers.raise. */
    FF_KEY_RAISE = 131072, FF_KEY_LOWER = 262144
};

/* What the fingers do in this frame. */
typedef struct FfFingers {
    uint32_t size;
    uint32_t held;    /* the sum of the keys that are down */
    uint32_t pressed; /* and of those that went down since the last frame, even if they are up again */
    int32_t raise;    /* notches higher or lower */
    double seconds;   /* since the last frame */
    uint32_t away;    /* 1 while a screen has the mouse: nothing goes on, and there is no ghost */
    uint32_t reserved;
} FfFingers;

/* FfFelt.what: for sounds, movements and lines of text. */
enum {
    FF_FELT_HOLDS = 1,   /* something else is in hand now, or nothing: see FfHands */
    FF_FELT_USES = 2,    /* entity: open it */
    FF_FELT_STRIKES = 3, /* the tool comes down on something */
    FF_FELT_TICKS = 4,   /* turned, raised, moved or kept */
    FF_FELT_REFUSES = 5, /* why */
    FF_FELT_FINE = 6,    /* on: the grid is fine now */
    FF_FELT_ONLY_SAME = 7, /* on: only one kind is taken away now */
    FF_FELT_COPIED = 8,  /* on: how many pieces are in hand now */
    FF_FELT_UNDONE = 9, FF_FELT_REDONE = 10, /* on: 0 when there was no step */
    FF_FELT_PICKED_UP = 11 /* on: how many pieces are in hand now, to be set down elsewhere */
};

typedef struct FfFelt {
    uint32_t what;
    uint32_t entity;
    int32_t why;
    uint32_t on;
} FfFelt;

enum { FF_USE_NOTHING = 0, FF_USE_OPEN = 1, FF_USE_GATHER = 2, FF_USE_GET_ON = 3, FF_USE_GET_OFF = 4,
       FF_USE_STEAL = 5, FF_USE_STRIKE = 6, FF_USE_DROP = 7, FF_USE_PICK_UP = 8,
       FF_USE_BEAT = 9, FF_USE_ROB = 10, FF_USE_REPAIR = 11, FF_USE_DECOY = 12, FF_USE_LEAVE = 13,
       FF_USE_LOOT = 14, FF_USE_TAKE = 15,
       FF_USE_FETCH = 16, /* with something in hand: take what it still needs out of this chest */
       FF_USE_CLIMB = 17, /* over another team's wall, with the hook in the bag */
       FF_USE_QUENCH = 18, /* cold water on the hot rock behind a Fire Stack */
       FF_USE_FIT = 19, /* the next goods into the outline of something that is being raised */
       FF_USE_HAMMER = 20, /* everything is in it: a blow of the hammer */
       FF_USE_FLOOD = 21, /* opens a Flood Gate: the fuller it is, the more it washes out */
       FF_USE_DRIVE = 22, /* lets the logs in the bag go down a Log Slide */
       FF_USE_HEEL = 23, /* a clockwork hound follows */
       FF_USE_STAY = 24, /* it stays */
       FF_USE_WIND = 25, /* its spring is wound up */
       FF_USE_CAGE_DOWN = 26, /* rides the cage of a mine down a level */
       FF_USE_CAGE_UP = 27, /* rides it up */
       FF_USE_KNOCK = 28, /* on another team's floor: hollow means a cellar, whose goods go into the sack */
       FF_USE_DIG = 29, /* a cellar under an own floor, while crouching */
       FF_USE_WIND_GUARD = 30, /* an own clockwork guard, with the winding key in the bag */
       FF_USE_LET_GO = 31, /* while steering a clockwork spider: it waits, and one is back in the own body */
       FF_USE_CATCH = 32, /* another team's clockwork spider that runs */
       FF_USE_TAKE_APART = 33, /* one that has stopped */
       FF_USE_PICK_UP_SPIDER = 34, /* one of the own team, into the bag */
       FF_USE_PICK_FIND = 35, /* picks up a small find, or empties a chest of the land; FF_KEY_PLACE does too */
       FF_USE_TEACH = 36, /* a clockwork apprentice watches a round of work; FF_KEY_RAISE winds it */
       FF_USE_LEARNT = 37 /* it has seen the whole round */,
       FF_USE_BANDAGE = 38, /* treats the wounded player of the own team who is looked at */
       FF_USE_HEAVE = 39, /* everything is in it and it is heavy: one heave, with nobody's help so far */
       FF_USE_HEAVE_BEAST = 40, /* a horse or hand cart pulls along */
       FF_USE_HEAVE_CRANE = 41, /* the counterweight of a Raising Crane lifts along */
       FF_USE_HEAVE_TOGETHER = 42 /* somebody of the team lifts along */,
       FF_USE_LEAD = 43, /* offers fodder to a sheep of a wild flock, which follows then */
       FF_USE_TAME = 44, /* offers fodder to a wild horse, which is the team's then */
       FF_USE_TURN_HOUR = 45, /* held for 1.5 seconds it calls an early night over the whole world, FF_KEY_RAISE a storm */
       FF_USE_HOUR_RESTS = 46, /* the great clock was turned not long ago */
       FF_USE_DRINK = 47, /* drink from the open water one stands at */
       FF_USE_GIVE = 48, /* hand over what the great event asks for that one stands at */
       FF_USE_CRANK = 49 /* the hand crank looked at turns for as long as the use key is held */ };

typedef struct FfHands {
    uint32_t size;
    uint32_t list; /* what is in hand, as for ff_hold */
    int32_t id;
    uint32_t kept; /* the ghost stays where it is */
    uint32_t fine;
    float removing; /* 0 to 1: how far taking away has come */
    const FfLook *look; /* never NULL. Its ghost is gone for a moment after placing something */
    const FfFelt *felt; /* in this frame, in order */
    size_t felt_count;
    /* Large plans are built piece by piece: what is still to come, and what is still to go.
     * It goes on by itself when the player is near enough and has the materials.
     * FF_KEY_BACK with empty hands leaves the rest. */
    const FfPiece *left;
    size_t left_count;
    const uint32_t *going;
    size_t going_count;
    int32_t left_why; /* what most of it waits for, or FF_OK */
    uint32_t use_would; /* with empty hands, what FF_KEY_USE would do: FF_USE_... */
    int32_t gathers; /* the item FF_USE_GATHER gathers, also with FF_KEY_PLACE, or -1 */
    int32_t lacks_tool; /* the item (a tool) that what is there needs and the bag lacks, or -1: then `gathers` is
                         * only what comes loose without it */
} FfHands;

/* Where the eyes are: in one flowing line over steps and slopes. */
typedef struct FfEyes {
    uint32_t size;
    float tilt;    /* the head leans to the left by this, in radians */
    float haste;   /* 0 walking, 1 in a full run: for a wider view */
    float jolt;    /* the view dips by this, in radians */
    FfPoint place; /* metres */
} FfEyes;

/* The skin of a Hedgeweaver as a field of heights, see FFSkinShape.h: rows from south to north, columns from west to
 * east. Lengths are millimetres of a small builder, `low_x` and `low_z` the south west corner of the first square. */
typedef struct FfSkin {
    uint32_t loom;   /* the entity of its loom */
    uint32_t change; /* another one whenever the shape is: only then read the arrays again */
    int32_t low_x, low_z;
    int32_t rows, columns;
    int32_t part; /* a square is there when its order is no more than this; -1: none is */
} FfSkin;

/* The camera behind the own body. Only what is seen changes: aim and reach stay with the eyes. */
typedef struct FfCamera {
    uint32_t size;
    uint32_t behind; /* 0: there is no room behind, so `place` is the eyes */
    FfPoint place;   /* metres, where to look from, in the direction of the eyes */
    FfPoint aim;     /* metres, what the eyes aim at, to mark it on the screen */
} FfCamera;

/* The FF_CLIENT_VERSION the library was built with. */
uint32_t ff_version(void);

/* `version` is FF_CLIENT_VERSION. Gives NULL when it can't start, and writes the reason
 * into `why` (may be NULL). Connecting goes on in the background, see FfFrame.state. */
FfClient *ff_open(uint32_t version, const FfOpen *how, char *why, size_t why_size);
/* Says goodbye and frees the handle. Everything it gave out is invalid afterwards. */
void ff_close(FfClient *client);

/* Queues a wish. Gives the number that FF_DONE, FF_REFUSED or FF_NOT_KNOWN will carry; 0 for
 * FF_MOVE, FF_FIGHT and for a wish that can't be read. */
uint32_t ff_send(FfClient *client, const FfWish *wish);
/* Where the player looks, in degrees above the horizon, for others to see: FfBody.look_up. Call
 * it when it changes; it holds until the next one. Beyond 90 it counts as 90. Gives 0 and changes
 * nothing when it is no number or endless, else 1. */
int32_t ff_look_up(FfClient *client, float degrees);
/* Would it succeed right now? Writes up to `room` parts of the cost and their number. For
 * something to build the cost is also there when it is refused, if it is known. */
int32_t ff_can(FfClient *client, const FfWish *wish, FfStack *cost, size_t room, size_t *count);

/* Lets time pass, once a frame. */
void ff_update(FfClient *client, uint64_t microseconds);
const FfFrame *ff_frame(FfClient *client);

/* Every machine and belt of the own team that reaches into the ball around `middle`.
 * Valid until the next ff_near, ff_update or ff_close. */
const FfNear *ff_near(FfClient *client, const FfPoint *middle, double metres);

/* Valid until ff_close. */
const FfLand *ff_land(FfClient *client);
/* Column from the west, row from the south, both from 0. NULL when there is none. Valid
 * until the next ff_tile or ff_close. */
const FfTile *ff_tile(FfClient *client, uint32_t column, uint32_t row);
/* What stands on this land from the start, such as an abbey: the boxes that stop a body there and the places of
 * its lamps, as a .ffblocks file (crates/terrain/PACK.md). Writes up to `room` bytes and gives how many there
 * are, 0 for bare land. Ask anew when FfFrame.land changes. */
size_t ff_buildings(FfClient *client, uint8_t *bytes, size_t room);
/* The same without the mines under the land: byte for byte the land's own .ffblocks file, by which its models are
 * found. Its boxes and spots are the first of those in ff_buildings, in the same order. */
/* The skin number `index`, from 0, of those near; 0 if there is none. Fills `head`, and of the arrays as far as there is
 * room: for `rows * columns` squares `kinds` (0 the land, 1 skin, 2 fringe, 3 kept free), `tops` (for skin) and
 * `orders` (0 grows first, 1000 last), and for `(rows + 1) * (columns + 1)` corners the `land` under them. Arrays
 * may be NULL with no room, to ask for the size first. */
uint32_t ff_skin(FfClient *client, size_t index, FfSkin *head, uint8_t *kinds, int32_t *tops, uint16_t *orders,
                 size_t squares, int32_t *land, size_t corners);

size_t ff_land_buildings(FfClient *client, uint8_t *bytes, size_t room);
/* Valid until ff_close; `unlocked` and FfUnlock.state change with ff_update. */
const FfCatalogue *ff_catalogue(FfClient *client);

/* Takes something in hand: a list with a number, FF_NOTHING or FF_REMOVER. A line for
 * belts, lifts, pipes and shafts, else a block. 0 when that can't be built: then the hands
 * are empty. */
int32_t ff_hold(FfClient *client, uint32_t list, int32_t id);
void ff_rotate(FfClient *client, int32_t quarters);
/* Higher or lower by steps of the grid, for building in the air. */
void ff_raise(FfClient *client, int32_t steps);
/* 1: 10 cm. 0: 50 cm. */
void ff_fine_grid(FfClient *client, uint32_t on);
/* One step back: the last point of a line, its start, what is in hand. Gives whether
 * something is still in hand. */
int32_t ff_back(FfClient *client);
/* Once a frame. The direction can have any length but 0. Valid until the next ff_look or
 * ff_close. */
const FfLook *ff_look(FfClient *client, const FfPoint *eye, const FfPoint *direction);
/* Does what the last ff_look showed, also when it said why not: then the server answers.
 * Gives the number of the first wish, as ff_send does; the others of a row follow one by
 * one. 0 when it only set a point. */
uint32_t ff_click(FfClient *client);

/* Building with the keys, once a frame: it places, makes rows, takes away and sends the wishes
 * itself. Use either this, or ff_rotate, ff_raise, ff_fine_grid, ff_back, ff_look and ff_click.
 * ff_hold goes with both. Valid until the next ff_hands, ff_look or ff_close. */
const FfHands *ff_hands(FfClient *client, const FfPoint *eye, const FfPoint *direction, const FfFingers *fingers);
/* Like ff_hold, but puts away what is in hand already: for the number keys. */
int32_t ff_swap(FfClient *client, uint32_t list, int32_t id);
/* Once a frame, after ff_update. `motion`: 0 to 1, how much of the head's movement the player
 * wants to see. `turn`: where they look, 1/65536 of a turn. Valid until the next ff_eyes or
 * ff_close. */
const FfEyes *ff_eyes(FfClient *client, double seconds, double motion, uint32_t turn);
/* For third person, once a frame after ff_eyes. `pitch` is upwards in radians; `distance` behind and
 * `shoulder` to the right (below 0: left) in metres of the own body. Nothing solid comes between,
 * and no land. NULL before the first ff_eyes. Valid until the next ff_camera or ff_close. */
const FfCamera *ff_camera(FfClient *client, double seconds, uint32_t turn, double pitch, double distance, double shoulder);

/* A machine, chest, junction, horse or cart, and up to `room` stacks of what is inside. */
int32_t ff_machine(FfClient *client, uint32_t entity, FfMachine *machine, FfStack *inside, size_t room, size_t *count);
/* NULL when there is no such thing. Valid until the next ff_settings or ff_close. */
const FfSettings *ff_settings(FfClient *client, uint32_t entity);
/* The items on a belt right now, from its end to its start. Writes up to `room` and gives
 * how many there are. */
size_t ff_belt(FfClient *client, uint32_t entity, FfOnBelt *items, size_t room);

/* Height of the land in millimetres. */
int32_t ff_height(FfClient *client, int32_t x, int32_t z);
/* A village, the town or a farmstead of the land, at its middle, in millimetres. Writes up to `room` and gives how many
 * there are. */
typedef struct FfSettlement {
    int32_t x;
    int32_t z;
    uint32_t town; /* 0 a village, 1 the town, 2 a farmstead */
} FfSettlement;
size_t ff_settlements(FfClient *client, FfSettlement *out, size_t room);
/* The corners of a way for somebody who is only drawn and walks from one place to another,
 * round what players have built: x and z of each in millimetres, both ends included, the
 * first `room` of them written to `points` (2 numbers each). Gives how many there are, 0 if
 * there is no way. */
size_t ff_way(FfClient *client, int32_t from_x, int32_t from_z, int32_t to_x, int32_t to_z, int32_t *points,
              size_t room);
/* The number behind a text id such as "belt_1", or -1. */
int32_t ff_find(FfClient *client, uint32_t list, const char *id);
/* Writes the text id behind a number, cut to `size`. Gives its full length, 0 if unknown. */
size_t ff_name(FfClient *client, uint32_t list, int32_t number, char *text, size_t size);

/* The copy in hand (FF_SECTION) as text, to keep or to share: cut to `size`. Gives its full
 * length, 0 when no copy is in hand. */
size_t ff_blueprint(FfClient *client, char *text, size_t size);
/* Takes in hand what such a text describes. 1 when it worked. Otherwise the hands stay as they
 * are: 0 for no blueprint (then `line`, if not NULL, is the bad line from 1, or 0), -1 when it comes
 * from a newer game, -2 when it is too large, -3 when it holds something this game doesn't know. */
int32_t ff_hold_blueprint(FfClient *client, const char *text, uint32_t *line);

#ifdef __cplusplus
}
#endif
#endif
