// The shape of a tile against what a body walks on, without the engine.
#include "FFTileShape.h"

#include <cstdio>
#include <cstdlib>

using namespace FFTileShape;

#define CHECK(What) if (!(What)) return std::printf("line %d: %s\n", __LINE__, #What), 1

/// Any land that has no even places. Metres, from points 2 m apart.
static float Land(int Row, int Column)
{
	return float(100 + 9 * std::sin(Row * .13) + 7 * std::cos(Column * .21 + Row * .05) + ((Row * 7919 + Column * 104729) % 13) * .11);
}

static std::vector<float> Heights(int FirstRow, int FirstColumn)
{
	std::vector<float> Out;
	for (int R = -1; R <= Points; ++R)
		for (int C = -1; C <= Points; ++C) Out.push_back(Land(FirstRow + R, FirstColumn + C));
	return Out;
}

/// As crates/client-core/tests/tables.rs stands on it: north and east in metres from the corner.
static double Stands(double North, double East)
{
	const int R = int(North / 2), C = int(East / 2);
	const double Fz = North / 2 - R, Fx = East / 2 - C, A = Land(R, C), D = Land(R + 1, C + 1);
	if (Fx >= Fz)
	{
		const double B = Land(R, C + 1);
		return A + (B - A) * Fx + (D - B) * Fz;
	}
	const double B = Land(R + 1, C);
	return A + (B - A) * Fz + (D - B) * Fx;
}

/// The height of the shape at a place, in cm, or -1 when no or more than one triangle lies there. Counts only what faces up.
static double Drawn(const Shape& S, double X, double Y)
{
	double Found = -1;
	for (size_t I = 0; I < S.Triangles.size(); I += 3)
	{
		const Corner &A = S.Corners[S.Triangles[I]], &B = S.Corners[S.Triangles[I + 1]], &C = S.Corners[S.Triangles[I + 2]];
		// Unreal's front is where the cross product in reverse points.
		const double Area = double(C.X - A.X) * (B.Y - A.Y) - double(C.Y - A.Y) * (B.X - A.X);
		if (Area <= 0) continue;
		const double U = ((X - A.X) * (B.Y - A.Y) - (Y - A.Y) * (B.X - A.X)) / Area, V = ((C.X - A.X) * (Y - A.Y) - (C.Y - A.Y) * (X - A.X)) / Area;
		if (U < 0 || V < 0 || U + V > 1) continue;
		if (Found >= 0) return -1;
		Found = A.Z + V * (B.Z - A.Z) + U * (C.Z - A.Z);
	}
	return Found;
}

int main()
{
	std::vector<FFCover::Point> Cover(Points * Points);
	for (size_t I = 0; I < Cover.size(); ++I)
	{
		for (size_t K = 0; K < FFCover::Layers; ++K) Cover[I].Lies[K] = float((I * 7 + K) % 11) / 10;
		for (float& Much : Cover[I].Tint) Much = float(I % 5) / 4;
	}
	const std::vector<float> Here = Heights(0, 0), East = Heights(0, Points - 1), North = Heights(Points - 1, 0);

	const Shape Fine = Ground(Here.data(), Cover.data(), 1);
	std::srand(1);
	for (int I = 0; I < 600; ++I)
	{
		const double N = (std::rand() % 127990 + 3.7) / 1000, E = (std::rand() % 127990 + 5.3) / 1000;
		CHECK(std::abs(Drawn(Fine, N * 100, E * 100) - Stands(N, E) * 100) < .05);
	}
	for (const Corner& One : Fine.Corners)
	{
		CHECK(std::abs(One.Nx * One.Nx + One.Ny * One.Ny + One.Nz * One.Nz - 1) < 1e-4 && One.Nz > 0);
		for (const float Much : One.Lies) CHECK(Much >= 0 && Much <= 1);
		for (const float Much : One.Tint) CHECK(Much >= 0 && Much <= 1);
	}

	// Next to each other: the same heights and the same light along the shared edge, north and east.
	const Shape Right = Ground(East.data(), Cover.data(), 1), Up = Ground(North.data(), Cover.data(), 1);
	for (int I = 0; I < Points; ++I)
	{
		const Corner &A = Fine.Corners[I * Points + Points - 1], &B = Right.Corners[I * Points];
		const Corner &C = Fine.Corners[(Points - 1) * Points + I], &D = Up.Corners[I];
		CHECK(A.Z == B.Z && A.Nx == B.Nx && A.Ny == B.Ny && C.Z == D.Z && C.Nx == D.Nx && C.Ny == D.Ny);
	}

	// Every step fills the whole tile once, and its hanging edges face outwards.
	for (const int Step : {1, 2, 4, 8})
	{
		const Shape S = Ground(Here.data(), Cover.data(), Step);
		const int Side = (Points - 1) / Step;
		CHECK(S.Triangles.size() == size_t(6 * Side * Side + 24 * Side));
		CHECK(Drawn(S, 6399.1, 777.7) > 0 && Drawn(S, 12799, 12798) > 0 && Drawn(S, 1, 2) > 0);
		for (size_t I = size_t(6 * Side * Side); I < S.Triangles.size(); I += 3)
		{
			const Corner &A = S.Corners[S.Triangles[I]], &B = S.Corners[S.Triangles[I + 1]], &C = S.Corners[S.Triangles[I + 2]];
			const double Bx = B.X - A.X, By = B.Y - A.Y, Bz = B.Z - A.Z, Cx = C.X - A.X, Cy = C.Y - A.Y, Cz = C.Z - A.Z;
			const double Nx = Cy * Bz - Cz * By, Ny = Cz * Bx - Cx * Bz;
			const double Mx = (A.X + B.X + C.X) / 3 - 6400, My = (A.Y + B.Y + C.Y) / 3 - 6400;
			const bool OnNorthSouth = A.X == B.X && B.X == C.X;
			CHECK(OnNorthSouth ? Nx * Mx > 0 : Ny * My > 0);
		}
	}

	// Water: one dry corner takes its squares away.
	constexpr int V = FFCover::WideWaters;
	std::vector<float> Levels(V * V, 3.5f), Bed(Wide * Wide, 0.f);
	const auto Pond = [&](bool Finely) { return Water(Levels.data(), Bed.data(), -99999.f, Finely); };
	CHECK(Pond(true).Triangles.size() == 16 * 16 * 6);
	Levels[6 * V + 6] = -100000.f;
	const Shape Pool = Pond(true);
	CHECK(Pool.Triangles.size() == (16 * 16 - 4) * 6 && Pool.Corners.size() == Waters * Waters - 1);
	CHECK(std::abs(Drawn(Pool, 100, 130) - 350) < 1e-3 && Drawn(Pool, 4100, 4130) < 0);
	for (const Corner& One : Pool.Corners) CHECK(One.Tint[0] == 3.5f && One.Tint[1] == 0 && One.Tint[2] == 0);
	// A bed that rises to the east: the shore has the ground's own points, deep water keeps its large squares, dry land has none.
	Levels.assign(V * V, 3.5f);
	for (int R = 0; R < Wide; ++R)
		for (int C = 0; C < Wide; ++C) Bed[R * Wide + C] = (C - 1) * .1f;
	const Shape Beach = Pond(true);
	CHECK(Drawn(Beach, 6401, 129) > 0 && Drawn(Beach, 6401, 3.45 / .1 * Cell) > 0 && Drawn(Beach, 6401, 4.3 / .1 * Cell) < 0);
	CHECK(Beach.Triangles.size() > 3000 && Beach.Triangles.size() < Pond(false).Triangles.size() * 16);
	for (const Corner& One : Beach.Corners) CHECK(std::abs(One.Tint[0] - (3.5f - One.Y / Cell * .1f)) < 1e-4);
	// It runs down, north here, and as fast on both sides of a tile's edge.
	for (int R = 0; R < V; ++R)
		for (int C = 0; C < V; ++C) Levels[R * V + C] = 20.f - R * .16f;
	const Shape Brook = Pond(true);
	CHECK(!Brook.Corners.empty());
	for (const Corner& One : Brook.Corners) CHECK(std::abs(One.Tint[1] - 1) < 1e-3 && std::abs(One.Tint[2]) < 1e-3);
	Levels.assign(V * V, -100000.f);
	CHECK(Pond(true).Triangles.empty());

	CHECK(StepAt(0) == 1 && StepAt(2) == 1 && StepAt(Reach) == FarStep);

	// A square of far land, joined from its tiles: whole inside, and it hangs down only around itself.
	{
		Shape All;
		for (int R = 0; R < Block; ++R)
		{
			for (int C = 0; C < Block; ++C)
			{
				const unsigned Edges = (R == 0 ? 1 : 0) | (C == Block - 1 ? 2 : 0) | (R == Block - 1 ? 4 : 0) | (C == 0 ? 8 : 0);
				Join(All, Ground(Heights(R * (Points - 1), C * (Points - 1)).data(), Cover.data(), FarStep, FarKnown, Edges), R * 12800.f, C * 12800.f);
			}
		}
		const size_t Side = (Points - 1) / FarStep;
		CHECK(All.Triangles.size() == 6 * Side * Side * Block * Block + 6 * Side * Block * 4);
		for (int I = 0; I < 300; ++I)
		{
			CHECK(Drawn(All, std::rand() % 51190 + 3.7, std::rand() % 51190 + 5.3) > 0);
		}
	}
	// The square a tile is in, seen from 9: tiles 8 to 11 are one square.
	CHECK(SquareAway(8, 9) == 0 && SquareAway(11, 9) == 0 && SquareAway(12, 9) == 3 && SquareAway(15, 9) == 3 && SquareAway(7, 9) == 2 && SquareAway(0, 9) == 6);
	// What is worked out for far land is what near land has at the same points.
	{
		std::vector<uint8_t> Kinds(FFCover::Wide * FFCover::Wide, 3);
		std::vector<float> Dry(FFCover::WideWaters * FFCover::WideWaters, -100000.f);
		FFCover::Tile T{};
		T.Heights = Here.data(), T.Kinds = Kinds.data(), T.Levels = Dry.data(), T.Dry = -99999.f;
		const std::vector<FFCover::Point> Full = FFCover::Of(T), Few = FFCover::Of(T, FarKnown);
		for (int R = 0; R < Points; R += FarKnown)
			for (int C = 0; C < Points; C += FarKnown)
				for (int K = 0; K < 3; ++K) CHECK(Full[R * Points + C].Tint[K] == Few[R * Points + C].Tint[K]);
	}
	return 0;
}
