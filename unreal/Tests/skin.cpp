// The skin over a workshop, without the engine: closed, over everything under it, the same shape from every distance.
#include "FFSkinShape.h"

#include <cstdio>

using namespace FFSkinShape;

#define CHECK(What) if (!(What)) return std::printf("line %d: %s\n", __LINE__, #What), 1

static uint32_t Seed = 1;
static int Any(int Most) { Seed = Seed * 1664525u + 1013904223u; return int((Seed >> 8) % uint32_t(Most)); }

/// A few halls on a slope, smoothed as the rules do it: neighbours differ by 1.5 m at most, only upwards.
static Field Workshop(int Side, int Halls, int Holes)
{
	Field F;
	F.Rows = F.Columns = Side;
	const size_t N = size_t(Side) * Side;
	F.Kinds.assign(N, EKind::None);
	F.Top.assign(N, 0);
	F.Order.assign(N, 0);
	for (int R = 0; R <= Side; ++R)
		for (int C = 0; C <= Side; ++C) F.Land.push_back(50000 + R * 80 + C * 30 + (R * 7 + C * 13) % 5 * 20);
	for (int H = 0; H < Halls; ++H)
	{
		const int R0 = 2 + Any(Side - 8), C0 = 2 + Any(Side - 8), R1 = std::min(Side - 2, R0 + 4 + Any(14)), C1 = std::min(Side - 2, C0 + 4 + Any(14)), Top = 54000 + Any(7000);
		for (int R = R0; R < R1; ++R)
			for (int C = C0; C < C1; ++C)
			{
				F.Kinds[size_t(R) * Side + C] = EKind::Skin;
				F.Top[size_t(R) * Side + C] = std::max(F.Top[size_t(R) * Side + C], Top);
			}
	}
	for (bool bMore = true; bMore;)
	{
		bMore = false;
		for (int R = 1; R < Side - 1; ++R)
			for (int C = 1; C < Side - 1; ++C)
				for (const auto& [Y, X] : {std::pair{1, 0}, {-1, 0}, {0, 1}, {0, -1}})
				{
					int32_t& Here = F.Top[size_t(R) * Side + C];
					const size_t By = size_t(R + Y) * Side + C + X;
					if (F.Kinds[size_t(R) * Side + C] == EKind::Skin && F.Kinds[By] == EKind::Skin && Here < F.Top[By] - 1500) Here = F.Top[By] - 1500, bMore = true;
				}
	}
	for (int H = 0; H < Holes; ++H) F.Kinds[size_t(4 + Any(Side - 8)) * Side + 4 + Any(Side - 8)] = EKind::Open;
	const std::vector<EKind> Skin = F.Kinds;
	for (int R = 0; R < Side; ++R)
		for (int C = 0; C < Side; ++C)
		{
			F.Order[size_t(R) * Side + C] = uint16_t((R + C) * 1000 / (2 * Side));
			for (int Y = std::max(0, R - Rings); Y <= std::min(Side - 1, R + Rings); ++Y)
				for (int X = std::max(0, C - Rings); X <= std::min(Side - 1, C + Rings); ++X)
					if (Skin[size_t(R) * Side + C] == EKind::None && Skin[size_t(Y) * Side + X] == EKind::Skin) F.Kinds[size_t(R) * Side + C] = EKind::Fringe;
		}
	return F;
}

/// The height drawn at a place in squares, in millimetres; `Many` triangles lie over it.
static double Drawn(const Shape& S, double R, double C, int& Many)
{
	double Z = 0;
	Many = 0;
	for (size_t i = 0; i < S.Triangles.size(); i += 3)
	{
		const Point &A = S.Points[S.Triangles[i]], &B = S.Points[S.Triangles[i + 1]], &D = S.Points[S.Triangles[i + 2]];
		if (A.Wall > 0) continue;
		const double X = R * 100, Y = C * 100, All = (B.X - A.X) * (D.Y - A.Y) - (D.X - A.X) * (B.Y - A.Y);
		const double U = ((X - A.X) * (D.Y - A.Y) - (D.X - A.X) * (Y - A.Y)) / All, V = ((B.X - A.X) * (Y - A.Y) - (X - A.X) * (B.Y - A.Y)) / All;
		if (U < 0 || V < 0 || U + V > 1) continue;
		++Many;
		Z = (A.Z + U * (B.Z - A.Z) + V * (D.Z - A.Z)) * 10;
	}
	return Z;
}

int main()
{
	CHECK(Level(0) == 0 && Level(60) == 1 && Level(299) == 1 && Level(300) == 2);
	CHECK(!Field{}.Good());
	constexpr int32_t Base = 50000;
	for (int Round = 0; Round < 20; ++Round)
	{
		const Field F = Workshop(40, 1 + Round % 5, Round % 4);
		CHECK(F.Good());
		const std::vector<int32_t> High = Corners(F);
		for (size_t i = 0; i < High.size(); ++i) CHECK(High[i] >= F.Land[i]);
		// Nothing under the skin looks out, and the fringe ends on the land.
		for (int R = 0; R < F.Rows; ++R)
			for (int C = 0; C < F.Columns; ++C)
				if (F.Kind(R, C) == EKind::Skin)
					for (const size_t At : {F.Corner(R, C), F.Corner(R, C + 1), F.Corner(R + 1, C), F.Corner(R + 1, C + 1)}) CHECK(High[At] >= F.Top[size_t(R) * F.Columns + C]);
		size_t Before = SIZE_MAX;
		for (int L = 0; L < Levels; ++L)
		{
			const Shape S = Build(F, High, Base, L);
			CHECK(!S.Triangles.empty() && S.Triangles.size() <= Before);
			Before = S.Triangles.size();
			// Fronts are up, or out for a wall: the corner order and the normal agree. It is how the land turns, too.
			double Area = 0;
			for (size_t i = 0; i < S.Triangles.size(); i += 3)
			{
				const Point &A = S.Points[S.Triangles[i]], &B = S.Points[S.Triangles[i + 1]], &D = S.Points[S.Triangles[i + 2]];
				const double Ux = B.X - A.X, Uy = B.Y - A.Y, Uz = B.Z - A.Z, Vx = D.X - A.X, Vy = D.Y - A.Y, Vz = D.Z - A.Z;
				const double Nx = Uz * Vy - Uy * Vz, Ny = Ux * Vz - Uz * Vx, Nz = Uy * Vx - Ux * Vy;
				CHECK(A.Wall > 0 ? Nx * A.Nx + Ny * A.Ny >= 0 && std::fabs(Nz) < 1e-3 : Nz > 0);
				Area += A.Wall > 0 ? 0 : Nz / 2 / 1e4;
			}
			int Squares = 0;
			for (int R = 0; R < F.Rows; ++R)
				for (int C = 0; C < F.Columns; ++C) Squares += F.Covered(R, C);
			CHECK(std::fabs(Area - Squares) < 0.01);
			for (const Point& P : S.Points)
				CHECK(P.Grows >= 0 && P.Grows <= 1 && P.Down >= 0 && P.Down <= 1 && std::fabs(P.Nx * P.Nx + P.Ny * P.Ny + P.Nz * P.Nz - 1) < 1e-4);
			// Exactly one surface over every covered place and none over the rest, as high as the corners say.
			for (int i = 0; i < 400; ++i)
			{
				const double R = Any(F.Rows * 100) / 100. + .0031, C = Any(F.Columns * 100) / 100. + .0047;
				const int Y = int(R), X = int(C);
				int Many = 0;
				const double Z = Drawn(S, R, C, Many) + Base;
				CHECK(Many == (F.Covered(Y, X) ? 1 : 0));
				if (!Many) continue;
				const double Fy = R - Y, Fx = C - X, A = High[F.Corner(Y, X)], E = High[F.Corner(Y + 1, X + 1)];
				const double B = High[Fx >= Fy ? F.Corner(Y, X + 1) : F.Corner(Y + 1, X)];
				const double Walked = Fx >= Fy ? A + (B - A) * Fx + (E - B) * Fy : A + (B - A) * Fy + (E - B) * Fx;
				CHECK(std::fabs(Z - Walked) <= Off[L] + 0.5);
			}
		}
		for (const Strand& One : Strands(F, High, Base, 100, 200))
		{
			CHECK(F.Kind(int(One.X / 100), int(One.Y / 100)) == EKind::Fringe);
			CHECK(One.Long >= 0.7f && One.Long <= 1.3f);
		}
	}
	// One square kept free in a flat skin has four walls, and far off a large flat skin is a few blocks.
	Field F;
	F.Rows = F.Columns = 32;
	F.Kinds.assign(1024, EKind::Skin);
	F.Top.assign(1024, 3000);
	F.Order.assign(1024, 0);
	F.Land.assign(33 * 33, 0);
	std::vector<int32_t> High = Corners(F);
	constexpr size_t Around = 4 * 32 * 6;
	CHECK(Build(F, High, 0, 0).Triangles.size() == 1024 * 6 + Around && Build(F, High, 0, 2).Triangles.size() == 4 * 6 + Around);
	F.Kinds[10 * 32 + 10] = EKind::Open;
	CHECK(Build(F, Corners(F), 0, 0).Triangles.size() == 1023 * 6 + Around + 4 * 6);
	// The most the loom takes: 10,000 squares.
	const Field Large = Workshop(110, 90, 6);
	High = Corners(Large);
	std::printf("110 x 110: %zu, %zu and %zu triangles\n", Build(Large, High, Base, 0).Triangles.size() / 3, Build(Large, High, Base, 1).Triangles.size() / 3, Build(Large, High, Base, 2).Triangles.size() / 3);
	return 0;
}
