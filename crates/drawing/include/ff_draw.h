/* What there is to draw of a factory. The client core hands it out, see ff_client.h.
 *
 * Places are metres, x east, y up, z north, from the nought that FfDraw gives. Turns go clockwise from north, `rise` up from
 * level, both in radians. The Rust side is crates/drawing/src/table.rs; keep both alike.
 */
#ifndef FF_DRAW_H
#define FF_DRAW_H

#include <stddef.h>
#include <stdint.h>

/* FfBatch.kind */
enum { FF_DRAW_MACHINE = 0, FF_DRAW_BELT = 1, FF_DRAW_FIRE = 2, FF_DRAW_SMOKE = 3, FF_DRAW_LIGHT = 4,
    /* under a belt */ FF_DRAW_LEG = 5,
    FF_DRAW_STEAM = 6, FF_DRAW_SPARKS = 7, FF_DRAW_DUST = 8 };
/* FfRow.data[2] of everything but belts. A machine's own model (FF_DRAW_MACHINE) has more in this number: below the
 * point how full it is, and 16 times what its arm says, see `Sign` in scene.rs. Lights and effects never have. */
enum { FF_DRAW_RUNNING = 0, FF_DRAW_WAITING = 1, FF_DRAW_STUCK = 2, FF_DRAW_NO_POWER = 3 };

/* One copy of a model. `data` is made for the material:
 * - a belt: phase, cycles per second, slant of its start, slant of its end;
 * - sparks: the same as others, but a cycle is one stroke, and it lands when the phase is whole;
 * - all others: phase, cycles per second, state, and when it started or stopped on the
 *   clock of FfDraw (negative: long ago). */
typedef struct FfRow {
    float at[3];
    float turn, rise;
    float length; /* stretches it along its way, a leg upwards, an effect to all sides; 0 hides it */
    float data[4];
} FfRow;

/* All copies of one model in one square of land of 64 m. It comes only when it changed. */
typedef struct FfBatch {
    uint32_t kind;
    uint32_t model;      /* place in the text given to ff_draw_models; 0 for fire, smoke and the other effects */
    int32_t east, north; /* the square */
    uint32_t moved;      /* 0: only `data` changed, and the rows are in the same order */
    uint32_t first, count; /* in FfDraw.rows; count 0: the batch is gone */
} FfBatch;

typedef struct FfGood {
    float at[3];
    float before[3]; /* in the picture before this one */
    float turn, rise;
    float hot; /* 0 to 1 */
} FfGood;

/* All goods of one item. Comes for every picture, also when it is empty now. */
typedef struct FfPile {
    uint32_t item;
    uint32_t first, count; /* in FfDraw.goods */
} FfPile;

/* One horse or cart. They come for every picture, the nearest first. `data`:
 * - phase and turns per second, of the wheels or of a horse's strides;
 * - a horse: its pace (0 stands, 1 walks, 2 gallops), and how far it has lain down, 0 to 1;
 * - a cart: 1 with a cloth over a load that we may not see, and 0. */
typedef struct FfMoved {
    uint32_t entity; /* a cart and its horse have the same */
    uint32_t model;
    float at[3];
    float turn, rise;
    float before[3]; /* in the picture before this one */
    float turn_before, rise_before;
    float data[4];
} FfMoved;

typedef struct FfDraw {
    uint32_t size;
    float clock; /* seconds, starts again at 0 after 4096 */
    const FfBatch *batches;
    size_t batch_count;
    const FfRow *rows;
    size_t row_count;
    const FfPile *piles;
    size_t pile_count;
    const FfGood *goods;
    size_t good_count;
    const FfMoved *moved;
    size_t moved_count;
    /* So many metres of this list are one of the land: 1 in most worlds. */
    int32_t scale;
    /* Where nought is, in squares of 64 m of this list. When this or `scale` is another than in the picture before, all
     * that was given is gone, and everything comes anew. */
    int32_t east, north;
    /* Where `scale` is not 1: another such list, of what is as large as the land, with a scale of 1. Else NULL. */
    const struct FfDraw *land;
} FfDraw;

#endif
