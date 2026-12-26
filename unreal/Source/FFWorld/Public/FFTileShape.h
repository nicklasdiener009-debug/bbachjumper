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

	/// Water no deeper than this many metres is drawn as finely as the ground, so that its shore is as smooth.
	constexpr float Shallow = 1.2f;
	/// How far under the ground, in metres, water ends: farther off the ground is drawn more coarsely.
	constexpr float Buried = .5f;
	/// Metres of fall for each metre at which water runs at speed 1.
	constexpr float Runs = .02f;

	/// `Levels` is FFCover::WideWaters squared, `Heights` is Wide * Wide, both metres with one more row on every side; what
	/// lies below `Dry` is no water. A square with a dry corner has none. Without any water the shape is empty. Tint says
	/// how deep it is in metres and how fast it runs north and east. `Fine`: the shore gets the ground's own points.
	inline Shape Water(const float* Levels, const float* Heights, float Dry, bool Fine)
	{
		constexpr int V = FFCover::WideWaters, Each = int(WaterCell / Cell);
		Shape Out;
		std::vector<int64_t> Known(Points * Points, -1);
		const auto Level = [Levels](int Row, int Column) { return Levels[(Row + 1) * V + Column + 1]; };
		// Between two points as the simulation reads it: two flat triangles a square.
		const auto Between = [](float A, float B, float D, float E, float North, float East)
		{
			return East >= North ? A + (B - A) * East + (E - B) * North : A + (D - A) * North + (E - D) * East;
		};
		// Where it runs to, from the points beside; it is the same on both sides of a tile's edge.
		const auto Fall = [&](int Row, int Column, bool North)
		{
			const float Here = Level(Row, Column), Before = Level(Row - North, Column - !North), After = Level(Row + North, Column + !North);
			const bool One = Before > Dry, Two = After > Dry;
			return One || Two ? ((One ? Before : Here) - (Two ? After : Here)) / ((One + Two) * WaterCell / 100) : 0.f;
		};
		const auto Take = [&](int Row, int Column)
		{
			int64_t& Number = Known[Row * Points + Column];
			if (Number < 0)
			{
				Number = int64_t(Out.Corners.size());
				const int R = std::min(Row / Each, Waters - 2), C = std::min(Column / Each, Waters - 2);
				const float North = float(Row - R * Each) / Each, East = float(Column - C * Each) / Each;
				const float Up = Between(Level(R, C), Level(R, C + 1), Level(R + 1, C), Level(R + 1, C + 1), North, East);
				float Way[2];
				for (int K = 0; K < 2; ++K)
				{
					Way[K] = Between(Fall(R, C, !K), Fall(R, C + 1, !K), Fall(R + 1, C, !K), Fall(R + 1, C + 1, !K), North, East);
				}
				const float Steep = std::hypot(Way[0], Way[1]);
				const float Much = Steep > 1e-5f ? std::min(2.f, std::sqrt(Steep / Runs)) / Steep : 0.f;
				Out.Corners.push_back({Row * Cell, Column * Cell, Up * 100, 0, 0, 1, {}, {Up - Heights[(Row + 1) * Wide + Column + 1], Way[0] * Much, Way[1] * Much}});
			}
			return uint32_t(Number);
		};
		for (int R = 0; R + 1 < Waters; ++R)
		{
			for (int C = 0; C + 1 < Waters; ++C)
			{
				const float A = Level(R, C), B = Level(R, C + 1), D = Level(R + 1, C), E = Level(R + 1, C + 1);
				if (std::min({A, B, D, E}) <= Dry) continue;
				float Deep[Each + 1][Each + 1], Least = 1e9f, Most = -1e9f;
				for (int Y = 0; Y <= Each; ++Y)
				{
					for (int X = 0; X <= Each; ++X)
					{
						Deep[Y][X] = Between(A, B, D, E, float(Y) / Each, float(X) / Each) - Heights[(R * Each + Y + 1) * Wide + C * Each + X + 1];
						Least = std::min(Least, Deep[Y][X]), Most = std::max(Most, Deep[Y][X]);
					}
				}
				if (Most < -Buried) continue;
				const int Step = Fine && Least < Shallow ? 1 : Each;
				for (int Y = 0; Y < Each; Y += Step)
				{
					for (int X = 0; X < Each; X += Step)
					{
						if (Step == 1 && std::max({Deep[Y][X], Deep[Y][X + 1], Deep[Y + 1][X], Deep[Y + 1][X + 1]}) < -Buried) continue;
						const int Row = R * Each + Y, Column = C * Each + X;
						const uint32_t P = Take(Row, Column), Q = Take(Row, Column + Step), S = Take(Row + Step, Column), T = Take(Row + Step, Column + Step);
						Square(Out.Triangles, P, Q, S, T);
					}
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
