// What lies and grows on a tile, without the engine: whole at the edges, the same every time, on its feet.
#include "FFGrowth.h"

#include <cstdio>
#include <cstring>

using namespace FFGrowth;

#define CHECK(What) if (!(What)) return std::printf("line %d: %s\n", __LINE__, #What), 1

/// Hills with every kind of ground, a brook and a wood. Counted in points and metres from the south-west corner of the world.
static float High(int Row, int Column) { return float(60 + 11 * std::sin(Row * .07) + 8 * std::cos(Column * .09 + Row * .03)); }
static uint8_t KindAt(int Row, int Column) { return uint8_t(((Row / 9) * 5 + Column / 7) % (Kinds + 1)); }

struct Field
{
	std::vector<float> Heights, Levels;
	std::vector<uint8_t> Ground;
	std::vector<Tree> Trees;
	std::vector<FFOre::Lode> Lodes;
	Tile Table{};

	Field(int Row, int Column, const RegionMap& Where)
	{
		for (int R = -1; R <= Points; ++R)
			for (int C = -1; C <= Points; ++C) Heights.push_back(High(Row * 64 + R, Column * 64 + C));
		for (int R = -1; R <= Points; ++R)
			for (int C = -1; C <= Points; ++C) Ground.push_back(KindAt(Row * 64 + R, Column * 64 + C));
		for (int R = -1; R <= Waters; ++R)
			for (int C = -1; C <= Waters; ++C) Levels.push_back(Column * 16 + C > 20 ? -100000.f : 58.f);
		for (int I = 0; I < 900; ++I)
		{
			const float North = float(Mix(I) % 25600) / 100 - Row * TileSide, East = float(Mix(I, 7) % 25600) / 100 - Column * TileSide;
			if (std::max(std::abs(North - 64), std::abs(East - 64)) < 64 + Shed) Trees.push_back({North, East, I % 3 ? 1.f : .8f});
		}
		Table = {Heights.data(), Ground.data(), Levels.data(), -99999.f, Trees.data(), Trees.size(), Row * double(TileSide), Column * double(TileSide), Where};
		// One ore place beside the edge of the first two tiles, one in a corner.
		for (const auto& [North, East] : {std::pair{40.f, 125.f}, std::pair{130.f, 60.f}}) Lodes.push_back({North - Row * TileSide, East - Column * TileSide, {{.2f, .05f, .02f}, 1}});
		Table.Lodes = Lodes.data();
		Table.LodeCount = Lodes.size();
	}
};

/// Where Unreal's FRotator turns the axis that points up.
static void UpOf(const Sprout& S, float* Out)
{
	const float D = .01745329f, Cp = std::cos(S.Pitch * D), Sp = std::sin(S.Pitch * D), Cy = std::cos(S.Yaw * D), Sy = std::sin(S.Yaw * D), Cr = std::cos(S.Roll * D), Sr = std::sin(S.Roll * D);
	Out[0] = -(Cr * Sp * Cy + Sr * Sy), Out[1] = Cy * Sr - Cr * Sp * Sy, Out[2] = Cr * Cp;
}

int main()
{
	std::vector<uint8_t> Bytes(8 * 8 * 4);
	for (size_t I = 0; I < Bytes.size(); ++I) Bytes[I] = uint8_t(I % 4 == (I / 16) % 5 ? 255 : 0);
	const RegionMap Where{Bytes.data(), 8, 0, 32};
	const Field Here(0, 0, Where), Right(0, 1, Where), Up(1, 0, Where);
	const std::vector<Point> A = Of(Here.Table), B = Of(Right.Table), C = Of(Up.Table);

	for (const Point& One : A)
	{
		float All = 0, Regional = 0;
		for (const float Much : One.Lies) CHECK(Much >= 0 && Much <= 1);
		for (const int K : {Litter, Earth, Stones, Cliff, White}) All += One.Lies[K];
		CHECK(All < 1.001f);
		for (const float Much : One.Likes) CHECK(Much >= 0 && Much <= 1.001f);
		for (const float Much : One.Region) Regional += Much;
		CHECK(std::abs(Regional - 1) < 1e-4f);
		for (const float Much : One.Tint) CHECK(Much > .05f && Much < 4);
	}
	// Two tiles say the same about the edge they share, or a line would show there.
	for (int I = 0; I < Points; ++I)
	{
		const Point &E = A[I * Points + Points - 1], &F = B[I * Points], &G = A[(Points - 1) * Points + I], &H = C[I];
		for (int K = 0; K < Layers; ++K) CHECK(std::abs(E.Lies[K] - F.Lies[K]) < 1e-3f && std::abs(G.Lies[K] - H.Lies[K]) < 1e-3f);
		for (int K = 0; K < 3; ++K) CHECK(std::abs(E.Tint[K] - F.Tint[K]) < 1e-3f && std::abs(G.Tint[K] - H.Tint[K]) < 1e-3f);
	}

	// A road runs into the grass beside it instead of ending in a line.
	{
		Field Plain(0, 0, Where);
		std::fill(Plain.Heights.begin(), Plain.Heights.end(), 70.f);
		std::fill(Plain.Levels.begin(), Plain.Levels.end(), -100000.f);
		Plain.Table.TreeCount = Plain.Table.LodeCount = 0;
		for (size_t I = 0; I < Plain.Ground.size(); ++I) Plain.Ground[I] = uint8_t(I % Wide >= 30 && I % Wide < 36 ? Road : Grass);
		const std::vector<Point> All = Of(Plain.Table);
		float Step = 0, Middle = 0, Sides = 0;
		for (int R = 0; R < Points; ++R)
		{
			for (int C = 24; C < 40; ++C) Step += std::abs(All[R * Points + C + 1].Lies[Earth] - All[R * Points + C].Lies[Earth]) > .6f;
			Middle += All[R * Points + 32].Lies[Earth] / Points, Sides += All[R * Points + 29].Lies[Earth] / Points;
			CHECK(All[R * Points + 32].Likes[Meadow] == 0);
		}
		CHECK(Step < Points / 4 && Middle > .7f && Sides > .1f && Sides < .7f);
	}

	// An ore place is bare and has the colour of its ore; the tests above show that its stain runs on in the next tile.
	const Point &Ore = A[20 * Points + 62], &Beside = B[20 * Points + 1];
	for (const Point* One : {&Ore, &Beside})
	{
		CHECK(One->Lies[Earth] + One->Lies[Stones] + One->Lies[Cliff] > .8f && One->Likes[Meadow] < .1f);
		CHECK(One->Tint[0] > 2 * One->Tint[1]);
	}
	for (const uint32_t Purity : {50u, 100u, 200u, 300u})
	{
		CHECK(FFOre::LedgesOf(Purity) <= 32);
		for (int I = 0; I < FFOre::LedgesOf(Purity); ++I)
		{
			const FFOre::Ledge One = FFOre::LedgeAt(I, Purity * 7 + 3);
			CHECK(std::hypot(One.North, One.East) + One.Size < FFOre::Reach && One.Size > .15f && One.Size < 2.3f);
		}
	}

	int Seen[PlantCount] = {}, Leaning = 0;
	for (int Band = 0; Band < Bands; ++Band)
	{
		float Shares_ = 0;
		const int Side = int(TileSide / Square[Band]);
		CHECK(Side * Square[Band] == TileSide && (!Band || Reach[Band] > Reach[Band - 1]) && Reach[Band] < TileSide);
		for (int Row = 0; Row < Side; ++Row)
		{
			for (int Column = 0; Column < Side; ++Column)
			{
				std::vector<Sprout> First, Again;
				Grow(Here.Table, A.data(), Band, Row, Column, First);
				Grow(Here.Table, A.data(), Band, Row, Column, Again);
				CHECK(First.size() == Again.size() && !std::memcmp(First.data(), Again.data(), First.size() * sizeof(Sprout)));
				for (const Sprout& S : First)
				{
					++Seen[S.Plant];
					const Plant& P = Plants[S.Plant];
					CHECK(S.X >= Row * Square[Band] * 100 - .1f && S.X <= (Row + 1) * Square[Band] * 100 + .1f && S.Y >= Column * Square[Band] * 100 - .1f && S.Y <= (Column + 1) * Square[Band] * 100 + .1f);
					CHECK(S.Size >= P.Small && S.Size <= P.Large);
					float High_, North, East;
					Stand(Here.Table.Heights, S.X / 100, S.Y / 100, High_, North, East);
					CHECK(std::abs(S.Z / 100 + P.Sunk * S.Size - High_) < 1e-3f);
					// What follows the slope and hardly leans by itself stands upright on it, whichever way it is turned.
					if (P.Follows > .9f && P.Leans < .04f)
					{
						const float Long = std::sqrt(North * North + East * East + 1);
						float Axis[3];
						UpOf(S, Axis);
						CHECK((-Axis[0] * North - Axis[1] * East + Axis[2]) / Long > .985f);
						Leaning += Long > 1.05f;
					}
				}
				Shares_ += float(First.size());
			}
		}
		CHECK(Shares_ > 50);
	}
	CHECK(Leaning > 20);
	// Under water, whatever its bed is, nothing of the land grows: no bush, no young tree.
	{
		Field Sunk(0, 0, Where);
		for (float& Up_ : Sunk.Heights) Up_ = 57 + (Up_ - 60) * .05f;
		std::fill(Sunk.Levels.begin(), Sunk.Levels.end(), 60.f);
		const std::vector<Point> There = Of(Sunk.Table);
		std::vector<Sprout> All;
		for (int Q = 0; Q < 4; ++Q) Grow(Sunk.Table, There.data(), 2, Q / 2, Q % 2, All);
		int Stones_ = 0;
		for (const Sprout& S : All)
		{
			CHECK(Plants[S.Plant].Tint != AsLeaf && std::strcmp(Plants[S.Plant].Name, "sapling") && std::strcmp(Plants[S.Plant].Name, "heather"));
			Stones_ += Plants[S.Plant].Tint == AsRock;
		}
		CHECK(Stones_ > 5);
	}
	// Bushes that the map places grow nowhere else then, and nothing else changes; each stands on its foot.
	{
		Tile Own = Here.Table;
		Own.Bushes = true;
		std::vector<Sprout> All, Rest;
		for (int Q = 0; Q < 4; ++Q)
		{
			Grow(Here.Table, A.data(), 2, Q / 2, Q % 2, All);
			Grow(Own, A.data(), 2, Q / 2, Q % 2, Rest);
		}
		All.erase(std::remove_if(All.begin(), All.end(), [](const Sprout& S) { return Plants[S.Plant].Picked; }), All.end());
		CHECK(!Rest.empty() && All.size() == Rest.size() && !std::memcmp(All.data(), Rest.data(), All.size() * sizeof(Sprout)));
		for (const char* Name : {"hazel", "bramble", "shrub"})
		{
			const int K = PickedOf(Name);
			CHECK(K >= 0 && PickedOf("fern") < 0);
			const Sprout S = Planted(Own, A.data(), K, 40.25f, 90.5f, .25f, 1.2f);
			float High_, North, East;
			Stand(Own.Heights, 40.25f, 90.5f, High_, North, East);
			CHECK(S.X == 4025 && S.Y == 9050 && S.Yaw == 90 && S.Size == 1.2f && std::abs(S.Z / 100 + Plants[K].Sunk * 1.2f - High_) < 1e-3f);
			for (const float Tone : S.Tint) CHECK(Tone > .05f && Tone < 4);
		}
	}
	// What belongs to one region only is looked for in a level marsh there, and must not grow in the same marsh elsewhere.
	for (int K = 0; K < PlantCount; ++K)
	{
		int Homes = 0;
		for (const float Much : Plants[K].Region) Homes += Much > 0;
		if (Homes != 1) continue;
		for (int G = 0; G < Regions; ++G)
		{
			std::vector<uint8_t> One(Bytes.size());
			for (size_t I = 0; I < One.size(); ++I) One[I] = int(I % 4) == G ? 255 : 0;
			Field Level(0, 0, {One.data(), 8, 0, 32});
			std::fill(Level.Ground.begin(), Level.Ground.end(), uint8_t(Marsh));
			for (float& Up_ : Level.Heights) Up_ = 70 + (Up_ - 60) * .05f;
			std::fill(Level.Levels.begin(), Level.Levels.end(), -100000.f);
			const std::vector<Point> There = Of(Level.Table);
			std::vector<Sprout> All;
			for (int Band = 0; Band < Bands; ++Band)
			{
				const int Side = int(TileSide / Square[Band]);
				for (int Q = 0; Q < Side * Side; ++Q) Grow(Level.Table, There.data(), Band, Q / Side, Q % Side, All);
			}
			const auto Many = std::count_if(All.begin(), All.end(), [K](const Sprout& S) { return S.Plant == K; });
			CHECK(!All.empty() && (Plants[K].Region[G] > 0) == (Many > 0));
			Seen[K] += int(Many);
		}
	}
	// Rocks as high as a man, which stop nobody, stand only on cliffs that nobody can walk up.
	for (const float Rise : {.9f, 1.3f})
	{
		Field Slope(0, 0, Where);
		for (size_t I = 0; I < Slope.Heights.size(); ++I) Slope.Heights[I] = 60 + float(I % Wide) * Cell * Rise;
		std::fill(Slope.Levels.begin(), Slope.Levels.end(), -100000.f);
		const std::vector<Point> There = Of(Slope.Table);
		std::vector<Sprout> All;
		for (int Q = 0; Q < 4; ++Q) Grow(Slope.Table, There.data(), 2, Q / 2, Q % 2, All);
		int Crags = 0;
		for (const Sprout& S : All)
		{
			const bool bCrag = !std::strcmp(Plants[S.Plant].Name, "crag");
			Crags += bCrag, Seen[S.Plant] += bCrag;
		}
		CHECK((Crags > 0) == (Rise > 1.025f));
	}
	// What belongs to a field, a pasture or a spring grows there, and nowhere else.
	for (const FFOre::Look& Look : FFOre::Looks)
	{
		if (Look.Ground.Of == FFOre::Nothing) continue;
		Field Level(0, 0, Where);
		std::fill(Level.Heights.begin(), Level.Heights.end(), 70.f);
		std::fill(Level.Ground.begin(), Level.Ground.end(), uint8_t(Grass));
		std::fill(Level.Levels.begin(), Level.Levels.end(), -100000.f);
		const FFOre::Lode Place{60, 64, Look.Ground};
		Level.Table.Lodes = &Place, Level.Table.LodeCount = 1;
		const std::vector<Point> There = Of(Level.Table);
		std::vector<Sprout> All;
		for (int Band = 0; Band < Bands; ++Band)
		{
			const int Side = int(TileSide / Square[Band]);
			for (int Q = 0; Q < Side * Side; ++Q) Grow(Level.Table, There.data(), Band, Q / Side, Q % Side, All);
		}
		int Own = 0;
		for (const Sprout& S : All)
		{
			const int Of_ = Plants[S.Plant].Of;
			CHECK(Of_ == FFOre::Nothing || (Of_ == Look.Ground.Of && std::hypot(S.X / 100 - Place.North, S.Y / 100 - Place.East) < FFOre::Reach));
			if (Of_ != FFOre::Nothing) ++Own, ++Seen[S.Plant];
		}
		if (Own < 6) return std::printf("only %d grow at %s\n", Own, Look.Name), 1;
	}
	// What a team leaves about its start lies there, on the road and beside it, and nowhere else.
	{
		Field Level(0, 0, Where);
		std::fill(Level.Heights.begin(), Level.Heights.end(), 70.f);
		std::fill(Level.Levels.begin(), Level.Levels.end(), -100000.f);
		Level.Table.TreeCount = Level.Table.LodeCount = 0;
		for (size_t I = 0; I < Level.Ground.size(); ++I) Level.Ground[I] = uint8_t(I % Wide >= 20 && I % Wide < 44 ? Road : Grass);
		for (const bool bThere : {true, false})
		{
			Level.Table.North = bThere ? StartNorth - 64 : 0, Level.Table.East = bThere ? StartEast - 64 : 0;
			const std::vector<Point> There = Of(Level.Table);
			std::vector<Sprout> All;
			for (int Band = 0; Band < Bands; ++Band)
			{
				const int Side = int(TileSide / Square[Band]);
				for (int Q = 0; Q < Side * Side; ++Q) Grow(Level.Table, There.data(), Band, Q / Side, Q % Side, All);
			}
			int Left = 0;
			for (const Sprout& S : All)
			{
				const Plant& P = Plants[S.Plant];
				if (P.Likes[Used] + P.Likes[Verge] == 0) continue;
				++Left, ++Seen[S.Plant];
				CHECK(std::hypot(S.X / 100 - 64, S.Y / 100 - 64) < StartReach + StartFade + 2);
			}
			CHECK(bThere ? Left > 100 : Left == 0);
		}
	}
	for (int K = 0; K < PlantCount; ++K)
	{
		if (!Seen[K]) return std::printf("no %s grows anywhere\n", Plants[K].Name), 1;
		CHECK(std::abs(Plants[K].Share[0] + Plants[K].Share[1] + Plants[K].Share[2] - 1) < 1e-4f && Plants[K].Low < Plants[K].High);
	}
	return 0;
}
