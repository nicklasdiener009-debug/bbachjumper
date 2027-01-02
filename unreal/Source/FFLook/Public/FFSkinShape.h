#pragma once
// The skin that a Hedgeweaver lays over a workshop, from its field of heights. Plain C++, so that it is tested
// without the engine (unreal/Tests/skin.cpp).
//
// The skin is walked on, so what is drawn is exactly what `Corners` says: two flat triangles in each square, split from
// its south-west to its north-east corner, as the land is. Whoever decides where a body stands has to use the same rule.
// Further away the same surface is drawn with fewer triangles and is never off by more than `Off`; no setting of the
// quality changes that. Only the strands on the fringe are left out far off and at low settings.
#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <vector>

namespace FFSkinShape
{
	/// Millimetres of a small builder: the side of a square.
	constexpr int32_t Square = 1000;
	/// Rings of squares in which it comes down to the land. At its first ring it still has this share of its height, in 1/20.
	constexpr int Rings = 2, Shoulder = 9;
	/// Three distances: up to so many metres of a small builder, and by how many millimetres the surface may be off there.
	/// Both grow alike, so that it stays less than a pixel. The first is drawn square by square, as it must be while it grows.
	constexpr int Levels = 3;
	constexpr float Within[Levels - 1] = {60.f, 300.f};
	constexpr int32_t Off[Levels] = {0, 50, 250};
	/// The largest block of squares that becomes one.
	constexpr int Block = 16;

	inline int Level(float Metres) { return Metres < Within[0] ? 0 : Metres < Within[1] ? 1 : 2; }

	enum class EKind : uint8_t
	{
		/// The land as it is.
		None,
		Skin,
		/// Comes down from the skin to the land.
		Fringe,
		/// Kept free: a wheel, a flue, a road. The skin ends there in a wall.
		Open
	};

	/// All lengths are millimetres of a small builder. Rows go from south to north, columns from west to east.
	struct Field
	{
		int Rows = 0, Columns = 0;
		/// Rows * Columns. `Top` counts only for Skin; `Order` says when a square grows, 0 first and 1000 last.
		std::vector<EKind> Kinds;
		std::vector<int32_t> Top;
		std::vector<uint16_t> Order;
		/// (Rows + 1) * (Columns + 1): the land under every corner.
		std::vector<int32_t> Land;

		bool Good() const
		{
			const size_t N = size_t(std::max(Rows, 0)) * size_t(std::max(Columns, 0));
			return N > 0 && Kinds.size() == N && Top.size() == N && Order.size() == N && Land.size() == size_t(Rows + 1) * size_t(Columns + 1);
		}
		EKind Kind(int Row, int Column) const { return Row < 0 || Column < 0 || Row >= Rows || Column >= Columns ? EKind::None : Kinds[size_t(Row) * Columns + Column]; }
		bool Covered(int Row, int Column) const { const EKind K = Kind(Row, Column); return K == EKind::Skin || K == EKind::Fringe; }
		size_t Corner(int Row, int Column) const { return size_t(Row) * (Columns + 1) + Column; }
	};

	/// How high the surface is at every corner, never under the land. A corner of the skin is as high as the highest square
	/// of the skin around it, so that nothing under it looks out. Whole numbers: the same everywhere.
	inline std::vector<int32_t> Corners(const Field& In)
	{
		std::vector<int32_t> Out = In.Land;
		std::vector<uint8_t> Bears(Out.size(), 0);
		for (int R = 0; R < In.Rows; ++R)
			for (int C = 0; C < In.Columns; ++C)
			{
				if (In.Kind(R, C) != EKind::Skin) continue;
				for (const size_t At : {In.Corner(R, C), In.Corner(R, C + 1), In.Corner(R + 1, C), In.Corner(R + 1, C + 1)})
				{
					Out[At] = std::max(Out[At], In.Top[size_t(R) * In.Columns + C]);
					Bears[At] = 1;
				}
			}
		const std::vector<int32_t> Skin = Out;
		for (int R = 0; R <= In.Rows; ++R)
			for (int C = 0; C <= In.Columns; ++C)
			{
				const size_t At = In.Corner(R, C);
				if (Bears[At] || !(In.Kind(R, C) == EKind::Fringe || In.Kind(R - 1, C) == EKind::Fringe || In.Kind(R, C - 1) == EKind::Fringe || In.Kind(R - 1, C - 1) == EKind::Fringe)) continue;
				for (int Y = std::max(R - 1, 0); Y <= std::min(R + 1, In.Rows); ++Y)
					for (int X = std::max(C - 1, 0); X <= std::min(C + 1, In.Columns); ++X)
						if (const size_t By = In.Corner(Y, X); Bears[By])
							Out[At] = std::max(Out[At], In.Land[At] + int32_t((int64_t(Skin[By]) - In.Land[At]) * Shoulder / 20));
			}
		return Out;
	}

	/// X north, Y east, Z up, in centimetres of a small builder from the field's south-west corner and the height `Base`.
	struct Point
	{
		float X, Y, Z;
		float Nx, Ny, Nz;
		/// When it grows, 0 to 1; how far down the fringe it is, 0 on the skin and 1 on the land; 1 on a wall.
		float Grows, Down, Wall;
	};

	struct Shape
	{
		std::vector<Point> Points;
		/// Three for a triangle, turning as those of the land do (FFTileShape.h): fronts are up, and out for a wall.
		std::vector<uint32_t> Triangles;
	};

	/// What `Corners` gives for this field comes with it, so that three distances reckon it once.
	inline Shape Build(const Field& In, const std::vector<int32_t>& Heights, int32_t Base, int AtLevel)
	{
		Shape Out;
		const auto High = [&](int R, int C) { return Heights[In.Corner(R, C)]; };
		const auto Cm = [](int32_t Mm) { return float(Mm) / 10.f; };
		const auto Grows = [&In](int R, int C)
		{
			int First = 1000;
			for (const auto& [Y, X] : {std::pair{R, C}, {R - 1, C}, {R, C - 1}, {R - 1, C - 1}})
				if (In.Covered(Y, X)) First = std::min(First, int(In.Order[size_t(Y) * In.Columns + X]));
			return float(First) / 1000.f;
		};
		const auto Down = [&In](int R, int C)
		{
			// Corners of the skin are 0; the first ring is half way.
			float Least = 1.f;
			for (int Y = R - 2; Y <= R + 1; ++Y)
				for (int X = C - 2; X <= C + 1; ++X)
					if (In.Kind(Y, X) == EKind::Skin) Least = std::min(Least, Y >= R - 1 && Y <= R && X >= C - 1 && X <= C ? 0.f : 0.5f);
			return Least;
		};
		constexpr uint32_t Unknown = UINT32_MAX;
		std::vector<uint32_t> Known(Heights.size(), Unknown);
		const auto At = [&](int R, int C)
		{
			uint32_t& Where = Known[In.Corner(R, C)];
			if (Where == Unknown)
			{
				Where = uint32_t(Out.Points.size());
				// How much it rises for each square, over the two next to it where the surface goes on.
				const auto Rise = [&](bool bSouth, bool bNorth, int32_t South, int32_t Here, int32_t North)
				{
					return float(bSouth && bNorth ? (North - South) / 2 : bNorth ? North - Here : bSouth ? Here - South : 0) / Square;
				};
				const bool bS = In.Covered(R - 1, C) || In.Covered(R - 1, C - 1), bN = In.Covered(R, C) || In.Covered(R, C - 1);
				const bool bW = In.Covered(R, C - 1) || In.Covered(R - 1, C - 1), bE = In.Covered(R, C) || In.Covered(R - 1, C);
				const float North = Rise(bS, bN, bS ? High(R - 1, C) : 0, High(R, C), bN ? High(R + 1, C) : 0);
				const float East = Rise(bW, bE, bW ? High(R, C - 1) : 0, High(R, C), bE ? High(R, C + 1) : 0);
				const float Long = std::sqrt(North * North + East * East + 1.f);
				Out.Points.push_back({Cm(R * Square), Cm(C * Square), Cm(High(R, C) - Base), -North / Long, -East / Long, 1.f / Long, Grows(R, C), Down(R, C), 0.f});
			}
			return Where;
		};
		// Whether a block of squares can be drawn as one: all there, and no corner in it further off than allowed.
		// Both surfaces are flat between the same corners, so nowhere else is further off than at a corner.
		const auto Flat = [&](int R, int C, int Side)
		{
			if (R + Side > In.Rows || C + Side > In.Columns) return false;
			for (int Y = R; Y < R + Side; ++Y)
				for (int X = C; X < C + Side; ++X)
					if (!In.Covered(Y, X)) return false;
			const int64_t A = High(R, C), B = High(R, C + Side), D = High(R + Side, C), E = High(R + Side, C + Side);
			for (int Y = 0; Y <= Side; ++Y)
				for (int X = 0; X <= Side; ++X)
				{
					const int64_t Plane = X >= Y ? A * Side + (B - A) * X + (E - B) * Y : A * Side + (D - A) * Y + (E - D) * X;
					if (std::llabs(Plane - int64_t(High(R + Y, C + X)) * Side) > int64_t(Off[AtLevel]) * Side) return false;
				}
			return true;
		};
		const auto Lay = [&](auto&& Again, int R, int C, int Side) -> void
		{
			if (R >= In.Rows || C >= In.Columns) return;
			if (Side == 1 ? In.Covered(R, C) : AtLevel > 0 && Flat(R, C, Side))
			{
				const uint32_t Sw = At(R, C), Se = At(R, C + Side), Ne = At(R + Side, C + Side), Nw = At(R + Side, C);
				Out.Triangles.insert(Out.Triangles.end(), {Sw, Se, Ne, Sw, Ne, Nw});
			}
			else if (Side > 1)
			{
				const int Half = Side / 2;
				for (const auto& [Y, X] : {std::pair{0, 0}, {0, Half}, {Half, 0}, {Half, Half}}) Again(Again, R + Y, C + X, Half);
			}
		};
		for (int R = 0; R < In.Rows; R += Block)
			for (int C = 0; C < In.Columns; C += Block) Lay(Lay, R, C, Block);

		// Walls down to the land wherever the surface ends above it. Left and right as seen from outside.
		const auto Wall = [&](int LeftR, int LeftC, int RightR, int RightC, float Nx, float Ny)
		{
			const int32_t LandL = In.Land[In.Corner(LeftR, LeftC)], LandR = In.Land[In.Corner(RightR, RightC)];
			if (High(LeftR, LeftC) <= LandL && High(RightR, RightC) <= LandR) return;
			const uint32_t First = uint32_t(Out.Points.size());
			const auto Add = [&](int R, int C, int32_t Z) { Out.Points.push_back({Cm(R * Square), Cm(C * Square), Cm(Z - Base), Nx, Ny, 0.f, Grows(R, C), Down(R, C), 1.f}); };
			Add(LeftR, LeftC, LandL);
			Add(RightR, RightC, LandR);
			Add(RightR, RightC, High(RightR, RightC));
			Add(LeftR, LeftC, High(LeftR, LeftC));
			Out.Triangles.insert(Out.Triangles.end(), {First, First + 1, First + 2, First, First + 2, First + 3});
		};
		for (int R = 0; R < In.Rows; ++R)
			for (int C = 0; C < In.Columns; ++C)
			{
				if (!In.Covered(R, C)) continue;
				if (!In.Covered(R - 1, C)) Wall(R, C, R, C + 1, -1.f, 0.f);
				if (!In.Covered(R + 1, C)) Wall(R + 1, C + 1, R + 1, C, 1.f, 0.f);
				if (!In.Covered(R, C - 1)) Wall(R + 1, C, R, C, 0.f, -1.f);
				if (!In.Covered(R, C + 1)) Wall(R, C + 1, R + 1, C + 1, 0.f, 1.f);
			}
		return Out;
	}

	/// A root that hangs on the fringe, drawn only near by. In the same centimetres as `Point`.
	struct Strand
	{
		float X, Y, Z;
		/// Where it hangs to, in degrees from north over east; how long it is, 1 as it was made; when it grows.
		float Turn, Long, Grows;
	};

	/// Three in each square of the fringe, always the same ones: from the place alone, `East` and `North` being the field's
	/// corner in whole squares of the world.
	inline std::vector<Strand> Strands(const Field& In, const std::vector<int32_t>& Heights, int32_t Base, int32_t East, int32_t North)
	{
		constexpr uint32_t Each = 3;
		std::vector<Strand> Out;
		for (int R = 0; R < In.Rows; ++R)
			for (int C = 0; C < In.Columns; ++C)
			{
				if (In.Kind(R, C) != EKind::Fringe) continue;
				const float A = float(Heights[In.Corner(R, C)]), B = float(Heights[In.Corner(R, C + 1)]), D = float(Heights[In.Corner(R + 1, C)]), E = float(Heights[In.Corner(R + 1, C + 1)]);
				for (uint32_t i = 0; i < Each; ++i)
				{
					uint32_t H = uint32_t(North + R) * 73856093u ^ uint32_t(East + C) * 19349663u ^ (i + 1) * 83492791u;
					H = (H ^ (H >> 15)) * 2246822519u;
					H = (H ^ (H >> 13)) * 3266489917u;
					H ^= H >> 16;
					const float Y = float(H & 255) / 256.f, X = (float(i) + float((H >> 8) & 255) / 256.f) / float(Each);
					const bool bEast = X >= Y;
					const float Ey = bEast ? B - A : E - D, Ny = bEast ? E - B : D - A;
					// On flat ground there is nothing to hang from.
					if (Ey * Ey + Ny * Ny < 100.f * 100.f) continue;
					Out.push_back({(float(R) + Y) * Square / 10.f, (float(C) + X) * Square / 10.f, (A + Ey * X + Ny * Y - float(Base)) / 10.f,
						std::atan2(-Ey, -Ny) * 57.2957795f, 0.7f + 0.6f * float((H >> 16) & 255) / 255.f, float(In.Order[size_t(R) * In.Columns + C]) / 1000.f});
				}
			}
		return Out;
	}
}
