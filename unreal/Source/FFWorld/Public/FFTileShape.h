#pragma once
// The shape of one tile of land, from the tables of ff_client.h. Plain C++, so that it is
// tested without the engine (unreal/Tests/tile.cpp).
//
// A body walks on two flat triangles in every square, split from its south-west to its
// north-east corner. With `Step` 1 these are drawn exactly, or feet sink in or hover.
#include "FFCover.h"

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <vector>

namespace FFTileShape
{
	constexpr int Points = 65, Waters = 17;
	/// Centimetres between two points of the ground, and of the water.
	constexpr float Cell = 200.f, WaterCell = 800.f;
	/// With one more row on every side, for the light at the edge. The corners don't count.
	constexpr int Wide = Points + 2;
	/// The coarsest step, and how many points of the cover are left out for it.
	constexpr int FarStep = 8, FarKnown = 4;

	/// X north, Y east, from the tile's south-west corner; Z up from the map's zero; in cm.
	struct Corner
	{
		float X, Y, Z;
		float Nx, Ny, Nz;
		/// What the ground's material shows, 0 to 1, in the order of FFCover::Layer.
		float Lies[FFCover::Layers];
		float Tint[3];
	};

	struct Shape
	{
		std::vector<Corner> Corners;
		/// Three for a triangle. Seen from above they go clockwise, which is Unreal's front.
		std::vector<uint32_t> Triangles;
	};

	inline void Square(std::vector<uint32_t>& Out, uint32_t SouthWest, uint32_t SouthEast, uint32_t NorthWest, uint32_t NorthEast)
	{
		Out.insert(Out.end(), {SouthWest, SouthEast, NorthEast, SouthWest, NorthEast, NorthWest});
	}

	/// `Heights` is Wide * Wide metres, rows from south to north; `Cover` is Points * Points.
	/// `Step` is 1, 2, 4 or 8: every how many points one is taken. Around the tile hangs an edge
	/// that hides the gap to a neighbour with another step. `Known`: only each so many-th point of the
	/// cover is worked out, see FFCover::Of. `Edges`: which sides hang, a bit each: south, east, north, west.
	inline Shape Ground(const float* Heights, const FFCover::Point* Cover, int Step, int Known = 1, unsigned Edges = 15)
	{
		Shape Out;
		const int Side = (Points - 1) / Step + 1;
		const auto At = [Heights](int Row, int Column) { return Heights[(Row + 1) * Wide + Column + 1]; };
		Out.Corners.reserve(Side * Side + 4 * Side);
		Out.Triangles.reserve(6 * (Side - 1) * (Side + 3));
		for (int R = 0; R < Side; ++R)
		{
			for (int C = 0; C < Side; ++C)
			{
				const int Row = R * Step, Column = C * Step;
				// Metres of rise for each metre north and east.
				const float North = (At(Row + 1, Column) - At(Row - 1, Column)) / 4, East = (At(Row, Column + 1) - At(Row, Column - 1)) / 4;
				const float Long = std::sqrt(North * North + East * East + 1);
				Corner One = {Row * Cell, Column * Cell, At(Row, Column) * 100, -North / Long, -East / Long, 1 / Long, {}, {}};
				// Far off a point stands for all around it, or the hills would be speckled by chance.
				int Many = 0;
				const int Half = Step / 2, Every = std::max({1, Half / 2, Known});
				for (int Y = std::max(0, Row - Half); Y <= std::min(Points - 1, Row + Half); Y += Every)
				{
					for (int X = std::max(0, Column - Half); X <= std::min(Points - 1, Column + Half); X += Every, ++Many)
					{
						const FFCover::Point& What = Cover[Y * Points + X];
						for (int K = 0; K < FFCover::Layers; ++K) One.Lies[K] += What.Lies[K];
						for (int K = 0; K < 3; ++K) One.Tint[K] += What.Tint[K];
					}
				}
				for (float& Much : One.Lies) Much /= float(Many);
				for (float& Much : One.Tint) Much /= float(Many);
				Out.Corners.push_back(One);
			}
		}
		for (int R = 0; R + 1 < Side; ++R)
		{
			for (int C = 0; C + 1 < Side; ++C)
			{
				const uint32_t Q = R * Side + C;
				Square(Out.Triangles, Q, Q + 1, Q + Side, Q + Side + 1);
			}
		}
		// The edge that hangs down, seen from outside: south, east, north, west.
		const float Hang = 100.f * (1 + Step);
		for (int Edge = 0; Edge < 4; ++Edge)
		{
			if (!(Edges >> Edge & 1)) continue;
			const uint32_t First = uint32_t(Out.Corners.size());
			for (int I = 0; I < Side; ++I)
			{
				const int J = Side - 1 - I;
				const uint32_t Top = Edge == 0 ? I : Edge == 1 ? I * Side + Side - 1 : Edge == 2 ? (Side - 1) * Side + J : J * Side;
				Corner Low = Out.Corners[Top];
				Low.Z -= Hang;
				Out.Corners.push_back(Low);
				if (I)
				{
					const uint32_t Before = Edge == 0 ? Top - 1 : Edge == 1 ? Top - Side : Edge == 2 ? Top + 1 : Top + Side;
					Out.Triangles.insert(Out.Triangles.end(), {Before, First + I - 1, First + I, Before, First + I, Top});
				}
			}
		}
		return Out;
	}

	/// `Levels` is Waters * Waters metres; what lies below `Dry` metres is no water. A square with
	/// a dry corner has none. Without any water the shape is empty.
	inline Shape Water(const float* Levels, float Dry)
	{
		Shape Out;
		std::vector<int64_t> Known(Waters * Waters, -1);
		const auto Take = [&](int Row, int Column)
		{
			int64_t& Number = Known[Row * Waters + Column];
			if (Number < 0)
			{
				Number = int64_t(Out.Corners.size());
				Out.Corners.push_back({Row * WaterCell, Column * WaterCell, Levels[Row * Waters + Column] * 100, 0, 0, 1, {}, {1, 1, 1}});
			}
			return uint32_t(Number);
		};
		for (int R = 0; R + 1 < Waters; ++R)
		{
			for (int C = 0; C + 1 < Waters; ++C)
			{
				bool Wet = true;
				for (const int I : {R * Waters + C, R * Waters + C + 1, (R + 1) * Waters + C, (R + 1) * Waters + C + 1})
				{
					Wet = Wet && Levels[I] > Dry;
				}
				if (Wet)
				{
					const uint32_t A = Take(R, C), B = Take(R, C + 1), D = Take(R + 1, C), E = Take(R + 1, C + 1);
					Square(Out.Triangles, A, B, D, E);
				}
			}
		}
		return Out;
	}

	/// Every how many points one is drawn for a tile that lies `Away` tiles off.
	inline int StepAt(int Away)
	{
		return Away <= 2 ? 1 : Away <= 5 ? 2 : Away <= 10 ? 4 : FarStep;
	}

	/// So many tiles around the eyes are put up one by one and change their step. The land beyond, to the end of
	/// the map, stands in squares of `Square` by `Square` tiles that are made once and only hidden where tiles stand.
	constexpr int Reach = 16, Block = 4;

	/// Along one side of the map: how many tiles from `Middle` the nearest tile of the square lies that `At` is in.
	inline int SquareAway(int At, int Middle)
	{
		const int Low = At / Block * Block;
		return std::max({Low - Middle, Middle - (Low + Block - 1), 0});
	}

	/// Puts one shape to another, moved by so many cm.
	inline void Join(Shape& All, const Shape& One, float North, float East)
	{
		const uint32_t First = uint32_t(All.Corners.size());
		for (Corner Each : One.Corners)
		{
			Each.X += North, Each.Y += East;
			All.Corners.push_back(Each);
		}
		for (const uint32_t Each : One.Triangles) All.Triangles.push_back(First + Each);
	}
}
