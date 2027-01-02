// FFCover.h and FFGrowth.h for Python: a library with two functions, used by land.py.
#include "FFGrowth.h"
#include "FFTileShape.h"

#include <cstring>

using namespace FFGrowth;

extern "C"
{
	int ff_point() { return sizeof(Point) / sizeof(float); }
	int ff_sprout() { return sizeof(Sprout); }
	int ff_plants() { return PlantCount; }
	const char* ff_plant(int K) { return Plants[K].Name; }
	float ff_reach(int Band) { return Reach[Band]; }
	float ff_square(int Band) { return Square[Band]; }

	/// The colours of a region: ground, rock, grass, leaf, needle.
	const float* ff_look(int Region) { return LookOf(Region).Ground; }

	/// The ground of a place with something to dig or gather, or nothing.
	const FFOre::Skin* ff_ore(const char* Name)
	{
		const FFOre::Look* One = FFOre::LookOf(Name);
		return One ? &One->Ground : nullptr;
	}
	int ff_lode() { return sizeof(FFOre::Lode); }
	/// The ledges of an ore place, 32 at most; how many there are.
	int ff_ledges(uint32_t Place, uint32_t Purity, FFOre::Ledge* Out)
	{
		const int Many = std::min(FFOre::LedgesOf(Purity), 32);
		for (int I = 0; I < Many; ++I) Out[I] = FFOre::LedgeAt(I, Place);
		return Many;
	}
	/// Pitch and roll of what lies on a slope.
	void ff_lean(float RiseNorth, float RiseEast, float Yaw, float* Out) { Lean(RiseNorth, RiseEast, Yaw, 1, Out[0], Out[1]); }

	/// What lies on a tile. `Out` has room for Points * Points.
	void ff_cover(const Tile* T, Point* Out)
	{
		const std::vector<Point> All = Of(*T);
		std::memcpy(Out, All.data(), All.size() * sizeof(Point));
	}

	int ff_picked(const char* Name) { return PickedOf(Name); }
	void ff_planted(const Tile* T, const Point* Cover, int Plant_, float North, float East, float Turn, float Size, Sprout* Out)
	{
		*Out = Planted(*T, Cover, Plant_, North, East, Turn, Size);
	}

	/// What grows in one square; how many there are. Only `Room` of them are written.
	int ff_grow(const Tile* T, const Point* Cover, int Band, int Row, int Column, Sprout* Out, int Room)
	{
		std::vector<Sprout> All;
		Grow(*T, Cover, Band, Row, Column, All);
		std::memcpy(Out, All.data(), std::min(size_t(Room), All.size()) * sizeof(Sprout));
		return int(All.size());
	}
}
