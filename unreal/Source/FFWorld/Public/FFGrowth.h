#pragma once
// What grows and lies around a player: turf, ferns, flowers, reeds, small stones. Nobody bumps into
// it, so the simulation doesn't know it. Plain C++, see FFCover.h.
//
// It is made in three bands. A few plants are seen from far, more from half way, all of them only
// near by; each band has squares of its own size, so that few squares change as one walks.
#include "FFCover.h"

#include <cstring>

namespace FFGrowth
{
	using namespace FFCover;

	constexpr int Bands = 3;
	/// Metres: the side of a square, and up to where its plants are drawn. Squares never cross a tile's edge.
	constexpr float Square[Bands] = {16, 32, 64}, Reach[Bands] = {30, 62, 125};
	constexpr float TileSide = Cell * (Points - 1);

	/// How its colour follows the region.
	enum Colour { AsGrass, AsLeaf, AsRock, AsWood };

	struct Plant
	{
		/// The name of its shapes in UFFLandLooks.Growth.
		const char* Name;
		/// So many on a square metre where it likes everything.
		float Many;
		/// Which part of them is in each band.
		float Share[Bands];
		float Small, Large;
		/// How deep it stands in the ground, metres at size 1; how much it leans with the slope; how much it leans anyhow.
		float Sunk, Follows, Leans;
		float Likes[Habitats];
		/// It grows in drifts of about so many metres, where noise is over Low; from High on it is dense.
		float Drift, Low, High;
		/// How well it does in each region.
		float Region[Regions];
		Colour Tint;
		/// It only lies where the ground rises less than so many metres for each metre.
		float Steepest = 1000.f;
		/// And only where it rises at least so many. Whatever is higher than a step of 0.5 m stands where
		/// nobody can walk, over 45 degrees, or one would walk through it: such things belong in the map.
		float Gentlest = 0.f;
		/// It grows only at places of this kind, whatever the ground there.
		int Of = FFOre::Nothing;
		/// One of the small things that only make the land look lived in; ff.Land.Clutter leaves them away.
		bool Clutter = false;
		/// A bush that players pick. Maps that have their own say where each stands (world/pack.py, BUSHES), see Planted;
		/// on others it grows like the rest, only to be looked at.
		bool Picked = false;
	};

	constexpr Plant Plants[] = {
		// name            many  near  half  far   size          sunk  slope lean   meadow under heath bank water swamp bare bloom shore   drift low  high   iron stone dye tar wood
		{"turf",           2.60f, {.58f, .30f, .12f}, 1.05f, 1.70f, .02f, .92f, .03f, {1, .16f, .40f, .6f, 0, .6f, 0, .8f, 0}, 7, -.10f, .22f, {.85f, 1, 1, .6f, .95f}, AsGrass},
		{"turf_high",      .85f, {.38f, .34f, .28f}, .95f, 1.70f, .02f, .80f, .05f, {1, .06f, .6f, 1, 0, .6f, 0, .5f, .15f}, 13, .30f, .66f, {.8f, .9f, 1, .9f, .8f}, AsGrass},
		{"fern",           .95f, {.40f, .35f, .25f}, .80f, 1.80f, .02f, .5f, .10f, {.02f, 1, .08f, .30f, 0, 0, .05f, 0, 0}, 11, .16f, .52f, {.8f, .9f, .8f, .4f, 1.5f}, AsGrass},
		{"nettle",         .30f, {.6f, .4f, 0}, 1.5f, 2.9f, .01f, .3f, .08f, {.35f, .15f, 0, 1, 0, .2f, 0, .1f, 0}, 9, .72f, .92f, {.6f, .8f, 1, .8f, .8f}, AsGrass},
		{"celandine",      1.10f, {1, 0, 0}, .9f, 1.5f, .005f, .9f, .08f, {.5f, .35f, 0, .5f, 0, 0, 0, 1, 0}, 5, .60f, .86f, {.3f, .8f, 1, .1f, .9f}, AsGrass},
		{"blossom",        1.60f, {.55f, .30f, .15f}, .8f, 1.5f, .01f, .7f, .10f, {.07f, 0, .05f, .05f, 0, 0, 0, 1, 0}, 8, .36f, .66f, {.4f, .8f, 1.3f, 0, .6f}, AsWood},
		{"heather",        1.30f, {.45f, .32f, .23f}, .75f, 1.35f, .03f, .8f, .05f, {.01f, .03f, 1, 0, 0, 0, .12f, 0, 0}, 9, .22f, .55f, {1.2f, .8f, .6f, .5f, .7f}, AsWood},
		{"reed",           .95f, {.34f, .33f, .33f}, .55f, 1.05f, .10f, 0, .05f, {0, 0, 0, .30f, .55f, .6f, 0, 0, 0}, 10, .48f, .74f, {.5f, .6f, .9f, 1.3f, .7f}, AsGrass},
		{"shrub",          .030f, {0, .4f, .6f}, .8f, 1.6f, .04f, .2f, .05f, {.8f, .8f, .8f, .8f, 0, .3f, .25f, .6f, 0}, 17, .40f, .70f, {.6f, 1.1f, 1, .4f, 1.1f}, AsLeaf, 1000.f, 0, FFOre::Nothing, false, true},
		// Bushes and young trees, simpler with distance: they close the view between the trees, stop nobody, and
		// give way to whatever is built. Their clumps keep to the same drifts, so that open ground stays between.
		{"sapling",        .060f, {0, 0, 1}, .55f, 1.45f, .10f, 0, .04f, {.10f, 1, .5f, 0, 0, .1f, .15f, .05f, 0}, 21, .38f, .70f, {1.2f, .7f, .5f, .4f, 1}, AsWood},
		{"hazel",          .080f, {0, 0, 1}, .65f, 1.35f, .05f, .2f, .05f, {.32f, 1, .30f, .7f, 0, .15f, 0, .3f, 0}, 26, .48f, .74f, {.8f, 1.1f, 1.1f, .4f, 1.2f}, AsLeaf, 1000.f, 0, FFOre::Nothing, false, true},
		{"bramble",        .085f, {0, 0, 1}, .75f, 1.60f, .04f, .7f, .05f, {.30f, 1, .7f, .8f, 0, .3f, .15f, .2f, 0}, 15, .46f, .74f, {.9f, 1, .9f, .7f, 1.2f}, AsLeaf, 1000.f, 0, FFOre::Nothing, false, true},
		{"young_tree",     .024f, {0, 0, 1}, .60f, 1.30f, .05f, 0, .05f, {.16f, 1, .35f, .6f, 0, .3f, 0, .2f, 0}, 31, .45f, .72f, {.7f, 1.1f, 1.1f, .5f, 1.2f}, AsLeaf},
		{"pebble",         1.10f, {1, 0, 0}, .04f, .13f, .16f, .5f, .4f, {.05f, .04f, .15f, .8f, 1, 0, 1, 0, .4f, 0, 0, 0, 1}, 4, .30f, .70f, {1.3f, 1.2f, .8f, .6f, .7f}, AsRock},
		{"rock",           .11f, {.3f, .4f, .3f}, .16f, .45f, .20f, .6f, .25f, {.04f, .10f, .35f, .55f, .5f, 0, 1, .05f, .3f, 0, 0, 0, 1}, 14, .34f, .72f, {1.5f, 1.3f, .7f, .6f, .9f}, AsRock},
		{"crag",           .010f, {0, .3f, .7f}, .9f, 2.4f, .30f, .6f, .20f, {.01f, .02f, .06f, .02f, 0, 0, 1, 0, .02f}, 24, .30f, .70f, {1.4f, 1.3f, .7f, .6f, .9f}, AsRock, 1000.f, 1.05f},
		{"branches",       .060f, {.7f, .3f, 0}, .6f, 1.2f, -.02f, .95f, .05f, {.02f, 1, .02f, .1f, 0, .1f, 0, 0, .1f}, 8, .40f, .80f, {.8f, .8f, .8f, 1.2f, 1.2f}, AsWood},
		{"log",            .0022f, {0, .4f, .6f}, .7f, 1.1f, .05f, .95f, .02f, {.05f, 1, .1f, .3f, 0, .5f, 0, 0, .1f}, 30, .30f, .70f, {.8f, .7f, .7f, 1.4f, 1.6f}, AsWood},
		{"tar",            .030f, {0, .3f, .7f}, 1.2f, 4.0f, .0f, 1, 0, {0, 0, 0, .15f, 0, 1.3f, 0, 0, 0}, 26, .30f, .62f, {0, 0, 0, 1, 0}, AsWood, .07f},
		{"stump",          .0030f, {.1f, .4f, .5f}, .6f, .9f, .05f, .2f, .04f, {.15f, 1, .1f, .1f, 0, .3f, 0, 0, 0}, 26, .40f, .75f, {1.1f, .7f, .8f, 1.3f, 1.2f}, AsWood},
		// name            many  near  half  far   size          sunk  slope lean   only at one kind of place of FFOre.h
		{"barley",         4.20f, {.45f, .30f, .25f}, .80f, 1.20f, .02f, .5f, .05f, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Barley},
		{"flax",           4.00f, {.50f, .30f, .20f}, .80f, 1.25f, .02f, .5f, .06f, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Flax},
		{"herbs",          2.60f, {.50f, .30f, .20f}, .70f, 1.30f, .02f, .7f, .08f, {}, 5, .05f, .45f, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Herbs},
		{"poppy",          3.20f, {.50f, .30f, .20f}, .75f, 1.25f, .02f, .5f, .08f, {}, 6, 0, .35f, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Poppy},
		{"woad",           3.00f, {.45f, .30f, .25f}, .90f, 1.40f, .02f, .5f, .06f, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Woad},
		{"madder",         3.00f, {.45f, .30f, .25f}, .90f, 1.40f, .02f, .5f, .06f, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Madder},
		{"antler",         .070f, {.4f, .3f, .3f}, .80f, 1.20f, .01f, 1, .04f, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Hides},
		{"wool",           .45f, {.5f, .3f, .2f}, .70f, 1.40f, .01f, 1, .10f, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Wool},
		{"silk",           .16f, {.2f, .3f, .5f}, .80f, 1.20f, .03f, .2f, .05f, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Silk},
		{"spring",         .040f, {0, .3f, .7f}, 1.10f, 2.60f, 0, 1, 0, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, .12f, 0, FFOre::Spring},
		{"spring_reed",    .42f, {.4f, .3f, .3f}, .45f, .80f, .05f, .2f, .05f, {}, 5, .30f, .60f, {1, 1, 1, 1, 1}, AsGrass, 1000.f, 0, FFOre::Spring},
		// What makes the land look lived in: on trodden ground, under the trees, in the meadows.
		// Likes: meadow under heath bank water swamp bare bloom shore trodden. All of it lower than a step.
		{"tuft",          1.60f, {.6f, .4f, 0}, .45f, .80f, .02f, .9f, .05f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 1}, 6, .42f, .72f, {1, 1, 1, 1, 1}, AsGrass, 1000.f, 0, FFOre::Nothing, true},
		{"grit",          .60f, {1, 0, 0}, .04f, .11f, .10f, 1, .4f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 1}, 5, .30f, .70f, {1, 1, 1, 1, 1}, AsRock, 1000.f, 0, FFOre::Nothing, true},
		{"straw",         1.00f, {.7f, .3f, 0}, .7f, 1.3f, 0, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 1}, 9, .55f, .85f, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Nothing, true},
		{"chips",         .28f, {.7f, .3f, 0}, .7f, 1.3f, 0, 1, .02f, {0, .1f, 0, 0, 0, 0, 0, 0, 0, 1}, 11, .60f, .88f, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Nothing, true},
		{"mushroom",      .12f, {1, 0, 0}, .7f, 1.4f, .005f, .5f, .08f, {.03f, 1, 0, 0, 0, .1f, 0, 0, 0, 0}, 7, .55f, .85f, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Nothing, true},
		{"daisy",         .90f, {.6f, .4f, 0}, .7f, 1.3f, .005f, .9f, .08f, {1, .03f, 0, .3f, 0, 0, 0, .3f, 0, .03f}, 8, .60f, .85f, {1, 1, 1, 1, 1}, AsWood, 1000.f, 0, FFOre::Nothing, true},
		{"camp",          .0012f, {0, .4f, .6f}, .85f, 1.1f, 0, 1, 0, {1, .6f, .5f, .2f, 0, 0, .2f, .3f, .3f, .6f}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"millstone",     .0006f, {0, .4f, .6f}, .8f, 1.1f, .04f, 1, .03f, {.5f, .3f, .3f, .5f, 0, 0, .3f, 0, 0, 1}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"planks",        .0010f, {0, .4f, .6f}, .85f, 1.05f, .02f, 1, .02f, {.4f, .5f, .1f, .2f, 0, 0, 0, 0, 0, 1}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		// Stones, roots, dead wood and the signs of animals.
		{"stones",       .16f, {.5f, .35f, .15f}, .12f, .42f, .18f, .8f, .12f, {.07f, .25f, .5f, .6f, 0, .15f, .5f, .1f, .5f, .7f, 0, 0, .5f}, 7, .50f, .82f, {1, 1, 1, 1, 1}, AsRock, .6f, 0, FFOre::Nothing, true},
		{"roots",        .030f, {.5f, .35f, .15f}, .7f, 1.25f, .015f, 1, 0, {.02f, 1, .08f, .25f, 0, .2f, 0, 0, 0, .03f}, 12, .35f, .70f, {1, 1, 1, 1, 1}, AsWood, .6f, 0, FFOre::Nothing, true},
		{"deadwood",     .022f, {.5f, .35f, .15f}, 1.5f, 2.2f, .02f, 1, .01f, {.05f, 1, .20f, .5f, 0, .4f, .1f, .05f, .5f, .10f}, 15, .35f, .72f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"molehill",     .012f, {.7f, .3f, 0}, .7f, 1.2f, .01f, 1, .02f, {1, 0, .1f, .3f, 0, 0, 0, .6f, 0, .03f}, 13, .58f, .82f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"anthill",      .010f, {0, .4f, .6f}, .7f, 1.15f, .03f, .4f, .02f, {.45f, 1, .6f, .2f, 0, 0, 0, .1f, 0, 0}, 19, .40f, .72f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"burrow",       .004f, {0, .4f, .6f}, .8f, 1.2f, .02f, 1, .02f, {.6f, .8f, 1, .6f, 0, 0, 0, .3f, 0, 0}, 21, .45f, .75f, {1, 1, 1, 1, 1}, AsWood, .5f, 0, FFOre::Nothing, true},
		{"bones",        .0016f, {0, .4f, .6f}, .8f, 1.1f, .01f, 1, .02f, {.6f, 1, .7f, .3f, 0, .3f, .3f, 0, .2f, .25f}, 25, .40f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"feathers",     .012f, {.7f, .3f, 0}, .7f, 1.3f, .0f, 1, .02f, {.7f, .8f, .4f, .6f, 0, 0, 0, .3f, .6f, .4f}, 9, .45f, .80f, {1, 1, 1, 1, 1}, AsWood, .6f, 0, FFOre::Nothing, true},
		{"nest",         .008f, {.7f, .3f, 0}, .8f, 1.2f, .015f, .8f, .03f, {.5f, .3f, .8f, 1, 0, .3f, 0, .3f, 0, 0}, 11, .45f, .75f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"seep",           .060f, {0, .3f, .7f}, 1.10f, 3.00f, 0, 1, 0, {}, 7, -1, 0, {1, 1, 1, 1, 1}, AsWood, .12f, 0, FFOre::Seep},
		// Small animals of the air: a few to a shape, over flowers, by the water, and at night.
		{"butterfly",    .010f, {1, 0, 0}, .8f, 1.2f, 0, 0, 0, {.45f, 0, .5f, .25f, 0, 0, 0, 1, 0, 0}, 15, .42f, .70f, {.7f, 1, 1.3f, .2f, 1}, AsWood, .6f, 0, FFOre::Nothing, true},
		{"dragonfly",    .014f, {1, 0, 0}, .9f, 1.2f, 0, 0, 0, {0, 0, 0, 1, .8f, .5f, 0, 0, 0, 0}, 13, .30f, .60f, {1, 1, 1, .7f, 1}, AsWood, .6f, 0, FFOre::Nothing, true},
		{"firefly",      .012f, {1, 0, 0}, .9f, 1.1f, 0, 0, 0, {.35f, .8f, .2f, 1, 0, .8f, 0, .7f, 0, 0}, 18, .35f, .65f, {.8f, 1, 1, .6f, 1.2f}, AsWood, .6f, 0, FFOre::Nothing, true},
		// What a team leaves about its start. Likes: ..., trodden, used, verge (the last two only at the start).
		// Nothing of it is higher than a step.
		//                 name          many  near  half  far   size        sunk  slope lean  likes                                        drift low  high
		{"wheel", .030f, {0, .4f, .6f}, .85f, 1.1f, .01f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, .40f, 1}, 9, .35f, .65f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"sacks", .065f, {0, .4f, .6f}, .8f, 1.1f, .02f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, .30f, 1}, 8, .40f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"crate", .055f, {0, .4f, .6f}, .8f, 1.1f, .02f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, .30f, 1}, 11, .42f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"woodpile", .040f, {0, .4f, .6f}, .8f, 1.1f, .02f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, .20f, 1}, 10, .42f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"chopping", .032f, {0, .4f, .6f}, .8f, 1.05f, .02f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, .35f, 1}, 12, .42f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"bucket", .065f, {0, .4f, .6f}, .8f, 1.15f, .01f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, .40f, 1}, 7, .40f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"rope", .050f, {0, .4f, .6f}, .8f, 1.2f, .005f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, .45f, 1}, 7, .40f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"staves", .080f, {0, .4f, .6f}, .8f, 1.2f, .005f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, .55f, 1}, 9, .40f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"scrap", .060f, {0, .4f, .6f}, .8f, 1.2f, .005f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, .6f}, 6, .55f, .80f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"embers", .020f, {0, .4f, .6f}, .8f, 1.1f, .01f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, .3f}, 13, .40f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"hoofprints", .10f, {.6f, .4f, 0}, .9f, 1.1f, 0, 1, 0, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, .2f}, 9, .48f, .72f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		{"litter", .45f, {.6f, .4f, 0}, .7f, 1.3f, .0f, 1, .02f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, .8f}, 5, .40f, .70f, {1, 1, 1, 1, 1}, AsWood, .35f, 0, FFOre::Nothing, true},
		// Laid along the ways of the start, not sown: see Ruts.
		{"rut", 0, {0, 1, 0}, 1, 1, 0, 1, 0, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0}, 5, 0, 1, {1, 1, 1, 1, 1}, AsWood, .35f},
		{"weed", 2.4f, {.6f, .4f, 0}, .55f, 1.0f, .02f, 1, .06f, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1}, 4, .30f, .62f, {1, 1, 1, 1, 1}, AsGrass, .35f, 0, FFOre::Nothing, true},
		// What covers the ground between all of it, for eyes that look down: only near by, nothing higher than a hand.
		{"clover", 1.70f, {1, 0, 0}, .75f, 1.40f, .004f, .95f, .04f, {1, .22f, .10f, .5f, 0, 0, 0, .9f, 0, .05f}, 6, .34f, .62f, {.7f, 1, 1.1f, .5f, 1}, AsGrass, 1000.f, 0, FFOre::Nothing, true},
		{"twigs", 1.50f, {1, 0, 0}, .70f, 1.40f, 0, 1, .02f, {.10f, 1, .30f, .4f, 0, .2f, .10f, .05f, .3f, .15f}, 5, .25f, .55f, {.9f, .9f, .8f, .8f, 1.1f}, AsWood, 1000.f, 0, FFOre::Nothing, true},
		{"moss", .95f, {1, 0, 0}, .70f, 1.70f, .015f, .95f, .04f, {.10f, 1, .25f, .7f, 0, .4f, .20f, .1f, .1f}, 6, .32f, .62f, {.6f, 1.1f, .8f, .8f, 1.2f}, AsGrass, 1000.f, 0, FFOre::Nothing, true},
	};
	constexpr int PlantCount = int(sizeof(Plants) / sizeof(Plants[0]));

	struct Sprout
	{
		uint16_t Plant;
		/// Any number; the same for the same place. Picks one of the shapes.
		uint16_t Pick;
		/// Cm from the tile's south-west corner, X north; Z up from the map's zero.
		float X, Y, Z;
		/// Unreal's turns in degrees: yaw, and the lean that lets it stand on the slope.
		float Yaw, Pitch, Roll, Size;
		float Tint[3];
	};

	/// Numbers at random that are the same for the same square.
	struct Dice
	{
		uint32_t Now;
		float Roll()
		{
			Now += 0x9e3779b9u;
			return float(Mix(Now) >> 8) / 16777216.f;
		}
	};

	/// The ground a body walks on: metres up, and the rise for each metre north and east.
	inline void Stand(const float* Heights, float North, float East, float& Up, float& RiseNorth, float& RiseEast)
	{
		const float Y = std::clamp(North / Cell, 0.f, Points - 1.001f), X = std::clamp(East / Cell, 0.f, Points - 1.001f);
		const int R = int(Y), C = int(X);
		const float V = Y - R, U = X - C;
		const float* From = &Heights[(R + 1) * Wide + C + 1];
		const float A = From[0], B = From[1], D = From[Wide], E = From[Wide + 1];
		RiseNorth = (U >= V ? E - B : D - A) / Cell;
		RiseEast = (U >= V ? B - A : E - D) / Cell;
		Up = A + (RiseNorth * V + RiseEast * U) * Cell;
	}

	/// Unreal's pitch and roll, in radians, of what is turned by Yaw degrees and follows so much of the ground's rise.
	inline void Lean(float RiseNorth, float RiseEast, float Yaw, float Follows, float& Pitch, float& Roll)
	{
		// The slope as it is seen once turned: ahead, and to the right.
		const float A = Yaw * .01745329f, Ahead = RiseNorth * std::cos(A) + RiseEast * std::sin(A), Aside = RiseEast * std::cos(A) - RiseNorth * std::sin(A);
		Pitch = std::atan(Ahead * Follows);
		Roll = -std::atan(Aside * Follows * std::cos(Pitch));
	}

	/// Whether a place of this kind comes near a square that begins at so many metres.
	inline bool Reaches(const Tile& T, int Of, float North, float East, float Side)
	{
		for (size_t K = 0; K < T.LodeCount; ++K)
		{
			const FFOre::Lode& L = T.Lodes[K];
			if (L.Ground.Of == Of && std::abs(L.North - North - Side / 2) < Side / 2 + FFOre::Reach && std::abs(L.East - East - Side / 2) < Side / 2 + FFOre::Reach) return true;
		}
		return false;
	}

	/// How much of the ground there belongs to a place of this kind.
	inline float Share(const Tile& T, int Of, float North, float East)
	{
		float Most = 0;
		for (size_t K = 0; K < T.LodeCount; ++K)
			if (T.Lodes[K].Ground.Of == Of) Most = std::max(Most, FFOre::Much(std::hypot(North - T.Lodes[K].North, East - T.Lodes[K].East), Noise(T.North + North, T.East + East, 5, 31)));
		return Most;
	}

	/// The ways carts have worn through the team's start, `paths` of the yard in world/shaped.json and one
	/// through its middle: from and to, metres north and east in the world.
	constexpr double Ways[][4] = {
		{2027, 1770.6, 2056, 1770.6}, {2056, 1770.6, 2070, 1770.6}, {2070, 1770.6, 2092, 1766.6}, {2092, 1766.6, 2124, 1755.6},
		{2027, 1770.6, 1992, 1770.6}, {1992, 1770.6, 1962, 1763.6}, {1962, 1763.6, 1930, 1729.6},
		{2028, 1778.6, 2016, 1778.6}, {2027, 1770.6, 2028, 1778.6}};
	/// Metres of one piece of rut.
	constexpr double RutLong = 1.2;

	/// The pieces of rut that lie in one square: end to end along the ways, wavering, here and there grown over.
	inline void Ruts(const Tile& T, const Point* Cover, int Kind_, float Side, int Row, int Column, std::vector<Sprout>& Out)
	{
		for (const auto& Way : Ways)
		{
			const double Dn = Way[2] - Way[0], De = Way[3] - Way[1], Long = std::hypot(Dn, De);
			for (int I = 0; (I + .5) * RutLong < Long; ++I)
			{
				const double Along = (I + .5) * RutLong / Long, N = Way[0] + Dn * Along, E = Way[1] + De * Along;
				const float Aside = (Noise(N, E, 9, 71) - .5f) * .7f;
				const float North = float(N - T.North - Aside * De / Long), East = float(E - T.East + Aside * Dn / Long);
				if (North < Row * Side || North >= (Row + 1) * Side || East < Column * Side || East >= (Column + 1) * Side) continue;
				// They end where the rest of what a team leaves ends.
				if (std::hypot(N - StartNorth, E - StartEast) > StartReach + StartFade || At(Cover, North, East).Likes[Trodden] < .25f || Noise(N, E, 6, 72) < .12f) continue;
				Sprout S{};
				S.Plant = uint16_t(Kind_);
				S.Pick = uint16_t(Mix(uint32_t(int32_t(N * 4)), uint32_t(int32_t(E * 4))) & 0xffff);
				S.Size = 1;
				float Up, RiseNorth, RiseEast;
				Stand(T.Heights, North, East, Up, RiseNorth, RiseEast);
				S.X = North * 100, S.Y = East * 100, S.Z = Up * 100;
				S.Yaw = float(std::atan2(De, Dn) * 57.29578);
				float Pitch, Roll;
				Lean(RiseNorth, RiseEast, S.Yaw, 1, Pitch, Roll);
				S.Pitch = Pitch * 57.29578f, S.Roll = Roll * 57.29578f;
				for (float& Tone : S.Tint) Tone = .8f + .3f * Noise(N, E, 3, 73);
				Out.push_back(S);
			}
		}
	}

	/// The plant of this name that the map itself places, or -1.
	inline int PickedOf(const char* Name)
	{
		for (int K = 0; K < PlantCount; ++K)
			if (Plants[K].Picked && !std::strcmp(Plants[K].Name, Name)) return K;
		return -1;
	}

	/// The colour of a plant there, lighter or darker by `Bright` from 0 to 1.
	inline void Tinted(const Point& Here, Colour As, float Bright, float* Tint)
	{
		for (int C = 0; C < 3; ++C)
		{
			float Tone = 0;
			for (int G = 0; G < Regions; ++G)
			{
				const Look& L = LookOf(G);
				Tone += Here.Region[G] * (As == AsGrass ? L.Grass[C] : As == AsLeaf ? L.Leaf[C] : As == AsRock ? L.Rock[C] : 1.f);
			}
			Tint[C] = Tone * (.84f + .30f * Bright);
		}
	}

	/// A bush of the map: which plant, metres from the tile's corner, how far it is turned from 0 to 1, and its size.
	inline Sprout Planted(const Tile& T, const Point* Cover, int Plant_, float North, float East, float Turn, float Size)
	{
		Sprout S{};
		S.Plant = uint16_t(Plant_);
		S.Pick = uint16_t(Mix(uint32_t(int32_t((T.North + North) * 100)), uint32_t(int32_t((T.East + East) * 100))) & 0xffff);
		S.Size = Size;
		float Up, RiseNorth, RiseEast, Pitch, Roll;
		Stand(T.Heights, North, East, Up, RiseNorth, RiseEast);
		S.X = North * 100, S.Y = East * 100, S.Z = (Up - Plants[Plant_].Sunk * Size) * 100;
		S.Yaw = Turn * 360;
		Lean(RiseNorth, RiseEast, S.Yaw, Plants[Plant_].Follows, Pitch, Roll);
		S.Pitch = Pitch * 57.29578f, S.Roll = Roll * 57.29578f;
		Tinted(At(Cover, North, East), Plants[Plant_].Tint, (S.Pick >> 8) / 255.f, S.Tint);
		return S;
	}

	/// All that belongs to one square of a band but the bushes of the map. `Row` and `Column` count squares from the tile's corner.
	inline void Grow(const Tile& T, const Point* Cover, int Band, int Row, int Column, std::vector<Sprout>& Out)
	{
		const float Side = Square[Band];
		const uint32_t Seed = Mix(Mix(uint32_t(int32_t(std::floor(T.North))) + Row, uint32_t(int32_t(std::floor(T.East))) + Column), Band);
		for (int K = 0; K < PlantCount; ++K)
		{
			const Plant& One = Plants[K];
			if (One.Picked && T.Bushes) continue;
			if (One.Share[Band] > 0 && !std::strcmp(One.Name, "rut")) Ruts(T, Cover, K, Side, Row, Column, Out);
			if (One.Of != FFOre::Nothing && !Reaches(T, One.Of, Row * Side, Column * Side, Side)) continue;
			Dice Any{Mix(Seed, K)};
			const int Tries = int(One.Many * One.Share[Band] * Side * Side + Any.Roll());
			for (int I = 0; I < Tries; ++I)
			{
				const float North = (Row + Any.Roll()) * Side, East = (Column + Any.Roll()) * Side;
				const float Luck = Any.Roll(), Turn = Any.Roll(), Big = Any.Roll(), LeanA = Any.Roll(), LeanB = Any.Roll(), Bright = Any.Roll(), Which = Any.Roll();
				const Point Here = At(Cover, North, East);
				float Chance = 0, Place = 0;
				for (int H = 0; H < Habitats; ++H) Chance += One.Likes[H] * Here.Likes[H];
				if (One.Of != FFOre::Nothing) Chance = Share(T, One.Of, North, East);
				if (Chance <= Luck) continue;
				for (int G = 0; G < Regions; ++G) Place += One.Region[G] * Here.Region[G];
				const float Dense = Smooth(Noise(T.North + North, T.East + East, One.Drift, 100 + K), One.Low, One.High);
				if (std::min(Chance, 1.f) * Place * Dense <= Luck) continue;

				Sprout S{};
				S.Plant = uint16_t(K);
				S.Pick = uint16_t(Which * 65535.f);
				S.Size = One.Small + (One.Large - One.Small) * Big * (.5f + .5f * Dense);
				float Up, RiseNorth, RiseEast;
				Stand(T.Heights, North, East, Up, RiseNorth, RiseEast);
				const float Rise = RiseNorth * RiseNorth + RiseEast * RiseEast;
				if (Rise > One.Steepest * One.Steepest || Rise < One.Gentlest * One.Gentlest) continue;
				S.X = North * 100, S.Y = East * 100, S.Z = (Up - One.Sunk * S.Size) * 100;
				S.Yaw = Turn * 360;
				float Pitch, Roll;
				Lean(RiseNorth, RiseEast, S.Yaw, One.Follows, Pitch, Roll);
				S.Pitch = (Pitch + (LeanA - .5f) * 3 * One.Leans) * 57.29578f;
				S.Roll = (Roll - (LeanB - .5f) * 3 * One.Leans) * 57.29578f;
				Tinted(Here, One.Tint, Bright, S.Tint);
				Out.push_back(S);
			}
		}
	}
}
