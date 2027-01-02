#pragma once
// What lies on the ground of one tile, at every point of it: litter under the trees, mud by the
// water, stone where it is steep, and the colours of its region. Plain C++, so that it is tested
// and drawn without the engine (unreal/Tests/growth.cpp, world/unreal/valley.py).
//
// Everything follows from the map and from places in the world, never from the order of things:
// two tiles say the same about the points they share, and it looks the same on every machine.
#include "FFOre.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <vector>

namespace FFCover
{
	constexpr int Points = 65, Waters = 17;
	/// Metres between two points of the ground, and of the water.
	constexpr float Cell = 2.f, WaterCell = 8.f;
	/// Heights and kinds come with one more row on every side, and so do the levels of the water.
	constexpr int Wide = Points + 2, WideWaters = Waters + 2;
	/// Metres from which trees of the neighbours still drop their leaves on this tile.
	constexpr float Shed = 9.f;
	constexpr int Regions = 5;

	/// The order of FfTile.ground.
	enum Kind { Grass, Forest, Heath, Rock, Sand, Road, Bed, Marsh, Flowers, PaleRock, RedRock, Snow, Kinds };
	/// What a plant can like, each 0 to 1.
	enum Habitat { Meadow, Under, Heather, Bank, InWater, Swamp, Bare, Bloom, Shore, Trodden, Used, Verge, Sunken, Habitats };
	/// The layers of the ground's material above the meadow. Damp is no layer: it darkens.
	enum Layer { Litter, Earth, Stones, Damp, Cliff, White, Layers };

	/// The team's start, see `yard` in world/shaped.json: the middle of its trodden ground in metres of the
	/// world, how far around it things are left lying, and over how many metres that ends.
	constexpr double StartNorth = 2028, StartEast = 1777;
	constexpr float StartReach = 24, StartFade = 12;

	struct Point
	{
		float Lies[Layers];
		/// The ground's colour is multiplied by it.
		float Tint[3];
		float Likes[Habitats];
		/// How much of the place belongs to each region.
		float Region[Regions];
	};

	/// A tree that sheds, in metres from the tile's south-west corner. Dark is 1 for a fir.
	struct Tree
	{
		float North, East, Dark;
	};

	/// Bytes of a square picture, four for a point: the shares of regions 1 to 4; the rest is region 5.
	struct RegionMap
	{
		const uint8_t* Bytes = nullptr;
		int Side = 0;
		/// Metres: the south-west corner, also in X, and the size of one point.
		double Corner = 0, Step = 1;
	};

	struct Tile
	{
		/// Wide * Wide metres, rows from south to north.
		const float* Heights;
		/// Wide * Wide, like the heights.
		const uint8_t* Kinds;
		/// WideWaters * WideWaters metres; what lies below Dry is no water.
		const float* Levels;
		float Dry;
		const Tree* Trees;
		size_t TreeCount;
		/// Metres: the south-west corner in the world.
		double North, East;
		RegionMap Where;
		/// Places with something to dig or gather, also those of its neighbours that reach into it.
		const FFOre::Lode* Lodes = nullptr;
		size_t LodeCount = 0;
		/// The map says where the bushes stand that players pick, see FFGrowth::Planted.
		bool Bushes = false;
	};

	inline float Smooth(float A, float Low, float High)
	{
		const float T = std::clamp((A - Low) / (High - Low), 0.f, 1.f);
		return T * T * (3 - 2 * T);
	}

	inline uint32_t Mix(uint32_t A)
	{
		A = (A ^ (A >> 16)) * 0x45d9f3bu;
		A = (A ^ (A >> 16)) * 0x45d9f3bu;
		return A ^ (A >> 16);
	}
	inline uint32_t Mix(uint32_t A, uint32_t B) { return Mix(A * 0x9e3779b9u + Mix(B + 0x7f4a7c15u)); }

	/// Soft noise, 0 to 1, with bumps of about `Size` metres.
	inline float Noise(double North, double East, float Size, uint32_t Seed)
	{
		const double Y = North / Size, X = East / Size;
		const double Fy = std::floor(Y), Fx = std::floor(X);
		const float V = Smooth(float(Y - Fy), 0, 1), U = Smooth(float(X - Fx), 0, 1);
		const uint32_t R = uint32_t(int32_t(Fy)), C = uint32_t(int32_t(Fx));
		const auto At = [Seed](uint32_t Row, uint32_t Column) { return float(Mix(Mix(Row, Column), Seed) >> 8) / 16777215.f; };
		const float Low = At(R, C) * (1 - U) + At(R, C + 1) * U, High = At(R + 1, C) * (1 - U) + At(R + 1, C + 1) * U;
		const float Raw = Low * (1 - V) + High * V;
		// Corners at random give a heap around the middle; this spreads it.
		return Smooth(Raw, .12f, .88f);
	}

	inline void Shares(const RegionMap& Map, double North, double East, float* Out)
	{
		for (int K = 0; K < Regions; ++K) Out[K] = 0;
		if (!Map.Bytes || Map.Side < 1)
		{
			Out[0] = 1;
			return;
		}
		const double Y = std::clamp((North - Map.Corner) / Map.Step - .5, 0., Map.Side - 1.), X = std::clamp((East - Map.Corner) / Map.Step - .5, 0., Map.Side - 1.);
		const int R = int(Y), C = int(X), Up = std::min(R + 1, Map.Side - 1), Right = std::min(C + 1, Map.Side - 1);
		const float V = float(Y - R), U = float(X - C);
		float Rest = 1;
		for (int K = 0; K < 4; ++K)
		{
			const auto At = [&](int Row, int Column) { return Map.Bytes[(size_t(Row) * Map.Side + Column) * 4 + K] / 255.f; };
			Out[K] = std::min(Rest, (At(R, C) * (1 - U) + At(R, Right) * U) * (1 - V) + (At(Up, C) * (1 - U) + At(Up, Right) * U) * V);
			Rest -= Out[K];
		}
		Out[4] = std::max(Rest, 0.f);
	}

	/// How the land differs from region to region: iron hills, stone valley, dyers' meadow, tar marsh, great wood.
	struct Look
	{
		float Ground[3], Rock[3], Grass[3], Leaf[3], Needle[3];
	};
	inline const Look& LookOf(int Region)
	{
		static const Look Table[Regions] = {
			{{.94f, .86f, .78f}, {.74f, .58f, .48f}, {.92f, .86f, .78f}, {.86f, .72f, .62f}, {.85f, .95f, 1.08f}},
			{{1.12f, 1.10f, 1.00f}, {1.55f, 1.46f, 1.26f}, {1.00f, 1.08f, .92f}, {1.25f, 1.00f, 1.15f}, {1.08f, 1.10f, .95f}},
			{{1.06f, 1.02f, .82f}, {.92f, .80f, .70f}, {1.18f, 1.06f, .72f}, {1.02f, 1.08f, .80f}, {1.00f, 1.00f, .86f}},
			{{.82f, .82f, .70f}, {.46f, .44f, .43f}, {.80f, .74f, .56f}, {.66f, .58f, .44f}, {.75f, .72f, .62f}},
			{{.98f, .88f, .68f}, {.74f, .74f, .68f}, {1.08f, .92f, .62f}, {1.70f, .95f, .50f}, {.95f, .95f, .85f}}};
		return Table[Region];
	}

	/// What each kind of ground brings by itself: litter, earth, stones, damp, cliff, snow; and its colour.
	struct Soil
	{
		float Lies[Layers], Tint[3];
	};
	inline const Soil& SoilOf(uint8_t Kind)
	{
		static const Soil Table[Kinds] = {
			{{0, 0, 0, 0, 0, 0}, {1, 1, 1}},
			{{.55f, .06f, 0, 0, 0, 0}, {.94f, .94f, .92f}},
			{{.25f, .18f, .05f, 0, 0, 0}, {1.12f, .92f, .74f}},
			{{0, .12f, .22f, 0, .62f, 0}, {1, 1, 1}},
			{{0, .72f, .12f, 0, 0, 0}, {1.75f, 1.55f, 1.20f}},
			{{0, .88f, .14f, 0, 0, 0}, {1.50f, 1.20f, .88f}},
			{{0, .25f, .70f, .3f, 0, 0}, {.92f, .94f, .88f}},
			{{.10f, .90f, 0, .72f, 0, 0}, {1.02f, .98f, .80f}},
			{{0, 0, 0, 0, 0, 0}, {1.05f, 1.06f, .92f}},
			{{0, .05f, .30f, 0, .62f, 0}, {1.18f, 1.14f, 1.04f}},
			{{0, .22f, .22f, 0, .55f, 0}, {1.22f, .95f, .78f}},
			{{0, 0, .08f, 0, .10f, .92f}, {1, 1, 1}}};
		return Table[Kind < Kinds ? Kind : 0];
	}

	/// Points * Points of them, rows from south to north. With `Every` only each so many-th is worked out, for land far off.
	inline std::vector<Point> Of(const Tile& T, int Every = 1)
	{
		std::vector<Point> Out(Points * Points);
		std::vector<float> Shade(Points * Points, 0.f);
		for (size_t I = 0; I < T.TreeCount; ++I)
		{
			const Tree& One = T.Trees[I];
			const int Low = std::max(0, int(std::ceil((One.North - Shed) / Cell))), High = std::min(Points - 1, int(std::floor((One.North + Shed) / Cell)));
			const int Left = std::max(0, int(std::ceil((One.East - Shed) / Cell))), Right = std::min(Points - 1, int(std::floor((One.East + Shed) / Cell)));
			for (int R = Low; R <= High; ++R)
			{
				for (int C = Left; C <= Right; ++C)
				{
					const float Dn = R * Cell - One.North, De = C * Cell - One.East, Far = Dn * Dn + De * De;
					if (Far < Shed * Shed)
					{
						Shade[R * Points + C] += One.Dark * (std::exp(-Far / 20.f) - std::exp(-Shed * Shed / 20.f));
					}
				}
			}
		}
		const auto Height = [&T](int R, int C) { return T.Heights[(R + 1) * Wide + C + 1]; };
		for (int R = 0; R < Points; R += Every)
		{
			for (int C = 0; C < Points; C += Every)
			{
				Point& P = Out[R * Points + C];
				const double North = T.North + R * Cell, East = T.East + C * Cell;
				const float Up = Height(R, C);
				const float Dn = (Height(R + 1, C) - Height(R - 1, C)) / (2 * Cell), De = (Height(R, C + 1) - Height(R, C - 1)) / (2 * Cell);
				const float Steep = std::sqrt(Dn * Dn + De * De);
				const float Broad = Noise(North, East, 34, 21), Small = Noise(North, East, 9, 22), Tiny = Noise(North, East, 3.6f, 23);
				const float Patchy = Broad * .3f + Small * .4f + Tiny * .3f;
				// One kind of ground runs into the next: the points around count too, or every border is a hard line.
				float Own[Kinds] = {};
				Soil From{};
				for (int K = 0; K < 9; ++K)
				{
					const int Row = K / 3, Column = K % 3;
					const uint8_t One = T.Kinds[(R + Row) * Wide + C + Column];
					const float Much = (Row == 1 ? .5f : .25f) * (Column == 1 ? .5f : .25f);
					Own[One < Kinds ? One : uint8_t(Grass)] += Much;
				}
				for (int K = 0; K < Kinds; ++K)
				{
					for (int I = 0; I < Layers; ++I) From.Lies[I] += Own[K] * SoilOf(uint8_t(K)).Lies[I];
					for (int I = 0; I < 3; ++I) From.Tint[I] += Own[K] * SoilOf(uint8_t(K)).Tint[I];
				}
				// And the border is ragged: grass creeps in here, earth is trodden out there.
				From.Lies[Earth] = std::clamp(From.Lies[Earth] + (Patchy - .5f) * 2.2f * From.Lies[Earth] * (1 - From.Lies[Earth]), 0.f, 1.f);
				// Moss on the humps of a marsh, wet peat between them.
				const float Hollow = 1 - Own[Marsh] * (1 - Smooth(Small * .65f + Tiny * .35f, .40f, .72f));
				From.Lies[Earth] *= Hollow;
				From.Lies[Damp] *= .35f + .65f * Hollow;

				// The level between the points of the water, from those that have any; a square with a dry one has none.
				const float Wy = R * Cell / WaterCell + 1, Wx = C * Cell / WaterCell + 1;
				const int Wr = std::min(int(Wy), WideWaters - 2), Wc = std::min(int(Wx), WideWaters - 2);
				float Level = 0, Weight = 0;
				bool Covered = true;
				for (int K = 0; K < 4; ++K)
				{
					const float One = T.Levels[(Wr + K / 2) * WideWaters + Wc + K % 2];
					const float Much = (K / 2 ? Wy - Wr : 1 - Wy + Wr) * (K % 2 ? Wx - Wc : 1 - Wx + Wc) + .001f;
					if (One > T.Dry) Level += One * Much, Weight += Much;
					Covered = Covered && One > T.Dry;
				}
				const bool Near = Weight > 0;
				const float Above = Near ? Up - Level / Weight : 99.f;

				float Litter_ = Smooth(Shade[R * Points + C] + (Patchy - .5f) * 1.3f, .40f, 1.10f) * .92f;
				Litter_ = std::max(Litter_, From.Lies[Litter] * (.55f + .9f * Small));
				float Earth_ = std::max(Smooth(Steep + (Patchy - .5f) * .5f, .50f, .90f) * .85f, Smooth(.20f - Above + (Patchy - .5f) * .25f, 0, .2f) * .9f * (Above > 0 ? Hollow : 1.f));
				Earth_ = std::max({Earth_, From.Lies[Earth], Smooth(Small * .6f + Tiny * .4f, .86f, .98f) * .45f});
				float Stones_ = std::max(From.Lies[Stones] * (.6f + .8f * Tiny), Smooth(Steep + (Tiny - .5f) * .6f, .55f, .95f) * .55f);
				if (Covered && Above < -.05f) Stones_ = std::max(Stones_, .75f * Smooth(Tiny + Small, .5f, 1.1f));
				const float Cliff_ = std::max(From.Lies[Cliff] * (.35f + 1.1f * Small), Smooth(Steep + (Patchy - .5f) * .45f, .72f, 1.10f));
				float Lode = 0, Bare_ = 0, Stony = 0, Wet = 0, Stain[3] = {1, 1, 1};
				for (size_t K = 0; K < T.LodeCount; ++K)
				{
					const FFOre::Lode& One = T.Lodes[K];
					const float Here = FFOre::Much(std::hypot(R * Cell - One.North, C * Cell - One.East), Patchy);
					if (Here <= Lode) continue;
					const FFOre::Skin& Skin = One.Ground;
					Lode = Here, Bare_ = Skin.Earth, Stony = Skin.Stones, Wet = Skin.Damp;
					// The ground's own pictures are about a fifth as light as white.
					for (int I = 0; I < 3; ++I) Stain[I] = 1 + (std::pow(std::min(Skin.Colour[I] * 5, 1.9f), .75f) - 1) * Skin.Stain;
				}
				Earth_ = std::max(Earth_, Lode * Bare_);
				Stones_ = std::max(Stones_, Lode * Stony * (.25f + .5f * Tiny));

				// The trodden yard of the team's start is no one brown: wet hollows, grass coming through in the
				// cracks, gravel, and pale dust where nothing has stood for long.
				const float Worn = (1 - Smooth(float(std::hypot(North - StartNorth, East - StartEast)), StartReach + StartFade, StartReach + 3 * StartFade)) * Own[Road];
				const float Mud = Worn * Smooth(Noise(North, East, 9, 61) * .65f + Noise(North, East, 4.2f, 62) * .35f, .64f, .84f);
				const float Cracks = Worn * (1 - Mud / std::max(Worn, .001f)) * Smooth(Noise(North, East, 7, 63) * .55f + Noise(North, East, 3.1f, 64) * .45f, .48f, .76f);
				const float Dust = Worn * Smooth(Noise(North, East, 12, 65), .55f, .85f);
				Earth_ = std::max(Earth_ * (1 - .6f * Cracks), .9f * Mud);
				Stones_ = std::max(Stones_, Worn * Smooth(Noise(North, East, 5, 66), .66f, .92f) * .65f);

				float White_ = From.Lies[White] * Smooth(1.55f - Steep + (Patchy - .5f) * .6f, 0, .45f);

				// The upper layer hides what is below it.
				float* L = P.Lies;
				L[White] = std::min(White_, 1.f);
				L[Cliff] = std::min(Cliff_, 1.f) * (1 - L[White]);
				L[Stones] = std::min(Stones_, 1.f) * (1 - L[Cliff] - L[White]);
				L[Earth] = std::min(Earth_, 1.f) * std::max(0.f, 1 - L[Cliff] - L[White] - L[Stones]);
				L[Litter] = std::min(Litter_, 1.f) * std::max(0.f, 1 - L[Cliff] - L[White] - L[Stones] - L[Earth]);
				L[Damp] = std::clamp(std::max({From.Lies[Damp], Lode * Wet, Smooth(.24f - Above + (Tiny - .5f) * .16f, 0, .24f) * (Above < -.4f ? .4f : 1.f) * (Above > 0 ? .35f + .65f * Hollow : 1.f), .6f * Mud}), 0.f, 1.f);

				Shares(T.Where, North, East, P.Region);
				const float Hard = std::min(1.f, L[Cliff] + L[Stones]);
				// No slope in one flat colour: yellowed crowns, deep hollows.
				const float Tone[3] = {.80f + .44f * Broad + .10f * Small, .84f + .32f * Broad + .08f * Small, .86f + .16f * Broad + .08f * Small};
				for (int K = 0; K < 3; ++K)
				{
					float Here = 0;
					for (int I = 0; I < Regions; ++I) Here += P.Region[I] * (LookOf(I).Ground[K] * (1 - Hard) + LookOf(I).Rock[K] * Hard);
					P.Tint[K] = (Here * From.Tint[K] * Tone[K]) * (1 - L[White]) + L[White];
					P.Tint[K] += (Stain[K] * Tone[K] - P.Tint[K]) * Lode;
					P.Tint[K] *= (1 - .28f * Mud) * (1 + (.34f - .07f * K) * Dust * (1 - Mud));
				}

				const float Free = std::max(0.f, 1 - L[Litter] - L[Earth] - L[Stones] - L[Cliff] - L[White]);
				const float Dry = Smooth(Above, .06f, .30f), Way = 1 - Smooth(Own[Road], .15f, .75f);
				float* H = P.Likes;
				H[Meadow] = Way * Dry * Free * (1 - .65f * Own[Heath] - .9f * (Own[Marsh] + Own[Sand]));
				H[Under] = Way * Dry * L[Litter];
				H[Heather] = Way * Dry * Own[Heath] * std::min(1.f, Free + .5f * L[Litter]);
				H[Bank] = Near && Way > 0 ? Smooth(Above, -.12f, .05f) * (1 - Smooth(Above, .35f, .95f)) * (1 - L[Cliff]) : 0.f;
				H[InWater] = Covered ? Smooth(-Above, .02f, .12f) * (1 - Smooth(-Above, .5f, .9f)) : 0.f;
				// Land plants keep out of the water: what is bare down there is a bed, for stones only.
				const float Out_ = Smooth(Above, -.10f, .10f), Naked = Way * std::min(1.f, L[Cliff] * .8f + L[Stones]);
				H[Swamp] = Own[Marsh] * Smooth(Above, -.30f, -.02f);
				H[Bare] = Naked * Out_;
				H[Sunken] = Naked * (1 - Out_);
				H[Bloom] = Own[Flowers] * Dry * Free;
				H[Shore] = Own[Sand];
				H[Meadow] = std::max(H[Meadow], .8f * Cracks * Dry);
				H[Trodden] = Own[Road] * Smooth(Above, .06f, .30f);
				// What people leave about their start: on what they tread, and most where the grass begins.
				const float Used_ = (1 - Smooth(float(std::hypot(T.North + R * Cell - StartNorth, T.East + C * Cell - StartEast)), StartReach, StartReach + StartFade)) * Dry;
				H[Used] = Used_ * Own[Road];
				H[Verge] = Used_ * std::min(1.f, 4 * Own[Road] * (1 - Own[Road]));
			}
		}
		return Out;
	}

	/// Between the points, at so many metres from the corner.
	inline Point At(const Point* Cover, float North, float East)
	{
		const float Y = std::clamp(North / Cell, 0.f, Points - 1.001f), X = std::clamp(East / Cell, 0.f, Points - 1.001f);
		const int R = int(Y), C = int(X);
		const float V = Y - R, U = X - C;
		const Point* Near[4] = {&Cover[R * Points + C], &Cover[R * Points + C + 1], &Cover[(R + 1) * Points + C], &Cover[(R + 1) * Points + C + 1]};
		const float Much[4] = {(1 - V) * (1 - U), (1 - V) * U, V * (1 - U), V * U};
		constexpr int Numbers = sizeof(Point) / sizeof(float);
		Point Out{};
		float* To = reinterpret_cast<float*>(&Out);
		for (int K = 0; K < 4; ++K)
		{
			const float* From = reinterpret_cast<const float*>(Near[K]);
			for (int I = 0; I < Numbers; ++I) To[I] += From[I] * Much[K];
		}
		return Out;
	}
}
