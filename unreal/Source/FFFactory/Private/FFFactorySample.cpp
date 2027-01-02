#include "FFFactorySample.h"

#include "FFPlace.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

namespace
{
constexpr double Square = 64.0;
/** Metres between machines along a line, and between lines. */
constexpr double Along = 16.0;
constexpr double Apart = 12.0;
constexpr float BeltLong = 11.f;
constexpr float BeltSpeed = 1.2f;
constexpr float GoodsApart = 0.6f;
/** From here on a square is drawn cheaper, as in crates/drawing. */
constexpr double FarFrom = 260.0;
constexpr double SmallGone = 600.0;
constexpr double AllGone = 1200.0;
constexpr int32 LongPiece = 8;

struct FBatchKey
{
	uint32 Kind, Model;
	int32 East, North;

	bool operator==(const FBatchKey& O) const
	{
		return Kind == O.Kind && Model == O.Model && East == O.East && North == O.North;
	}
	friend uint32 GetTypeHash(const FBatchKey& K)
	{
		return HashCombine(HashCombine(K.Kind, K.Model), HashCombine(uint32(K.East), uint32(K.North)));
	}
};

int32 ModelNumber(const FString& Marks, const TCHAR* Name)
{
	TArray<FString> Lines;
	Marks.ParseIntoArrayLines(Lines);
	int32 Number = 0;
	for (const FString& Line : Lines)
	{
		if (Line.StartsWith(TEXT("model ")))
		{
			if (Line.Mid(6).TrimEnd() == Name)
			{
				return Number;
			}
			++Number;
		}
	}
	return 0;
}
}

FFFactorySample::FFFactorySample(const FString& Marks, double Time, double Step)
{
	int32 Count = 6;
	FParse::Value(FCommandLine::Get(), TEXT("FFFactorySample="), Count);
	const int32 Side = FMath::Max(1, FMath::RoundToInt32(FMath::Sqrt(double(Count))));
	// South of the yard, in the simulation's metres.
	const FFPlace::Cm Yard = FFPlace::Yard();
	const FVector3f Start(float(Yard.Y / 100.0), float(Yard.Z / 100.0), float(Yard.X / 100.0 - 40.0 - (Count / Side) * Along));
	const auto PlaceOf = [&](int32 i) { return Start + FVector3f(float((i % Side) * Apart), 0.f, float((i / Side) * Along)); };

	// Everything that stands comes once.
	if (Time <= Step)
	{
		TMap<FBatchKey, TArray<FfRow>> Found;
		const auto Add = [&Found](uint32 Kind, uint32 Model, const FVector3f& At, const FVector4f& Data)
		{
			const FBatchKey Key{Kind, Model, FMath::FloorToInt32(At.X / Square), FMath::FloorToInt32(At.Z / Square)};
			const FfRow Row = {{At.X, At.Y, At.Z}, 0.f, 0.f, 1.f, {Data.X, Data.Y, Data.Z, Data.W}};
			Found.FindOrAdd(Key).Add(Row);
		};
		// As in a real factory: many kinds, of which the hearth is the heaviest.
		TArray<uint32> Machines = {uint32(ModelNumber(Marks, TEXT("hearth")))};
		for (const TCHAR* Name : {TEXT("ore_washer"), TEXT("kiln"), TEXT("sorter"), TEXT("mill"), TEXT("joiner_bench"), TEXT("wall_store"), TEXT("clockwork_assembler")})
		{
			if (const int32 Number = ModelNumber(Marks, Name))
			{
				Machines.Add(uint32(Number));
			}
		}
		const uint32 Belt = ModelNumber(Marks, TEXT("belt_1"));
		const int32 Long = ModelNumber(Marks, TEXT("belt_1_x8"));
		const uint32 Leg = ModelNumber(Marks, TEXT("belt_leg"));
		// Seen from where the measurements are made (Data/costs.json): the near edge, a quarter along.
		const double EyeEast = Start.X + Side * Apart / 4, EyeNorth = Start.Z;
		const auto Away = [&](const FVector3f& At)
		{
			const auto Beside = [](double Eye, double Place)
			{
				const double Low = FMath::FloorToDouble(Place / Square) * Square;
				return FMath::Max3(Low - Eye, Eye - Low - Square, 0.0);
			};
			return FMath::Sqrt(FMath::Square(Beside(EyeEast, At.X)) + FMath::Square(Beside(EyeNorth, At.Z)));
		};
		for (int32 i = 0; i < Count; ++i)
		{
			const FVector3f At = PlaceOf(i);
			// As the game does it: crates/drawing gives no belts beyond 600 m and nothing beyond 1,200 m.
			const double Metres = Away(At);
			if (Metres > AllGone)
			{
				continue;
			}
			const bool bFar = Metres > FarFrom;
			// One in five waits, so that the difference shows.
			const FVector4f Data(FMath::Frac(i * 0.618f), i % 5 == 4 ? 0.f : 0.0625f, i % 5 == 4 ? 1.f : 0.f, -1.f);
			const int32 Kind = i % Machines.Num();
			Add(FF_DRAW_MACHINE, Machines[Kind], At, Data);
			if (!bFar && Kind == 0)
			{
				Add(FF_DRAW_FIRE, 0, At + FVector3f(0.f, 1.12f, -0.95f), Data);
				Add(FF_DRAW_LIGHT, 0, At + FVector3f(0.f, 1.62f, -1.4f), Data);
				Add(FF_DRAW_SMOKE, 0, At + FVector3f(0.f, 6.75f, 0.75f), Data);
			}
			if (Metres > SmallGone)
			{
				continue;
			}
			int32 Pieces = 1;
			for (int32 Piece = 0; Piece < BeltLong; Piece += Pieces)
			{
				const float Phase = 1.f - FMath::Frac(Piece / 4.f);
				const bool bLong = bFar && Long > 0 && Piece + LongPiece <= BeltLong;
				Pieces = bLong ? LongPiece : 1;
				Add(FF_DRAW_BELT, bLong ? uint32(Long) : Belt, At + FVector3f(0.f, 1.f, 2.5f + Piece), FVector4f(Phase, BeltSpeed / 4.f, 0.f, 0.f));
			}
			for (float Far = 1.f; Far < BeltLong; Far += 3.f)
			{
				Add(FF_DRAW_LEG, Leg, At + FVector3f(0.f, 0.f, 2.5f + Far), FVector4f(0.f, 0.f, 0.f, -1.f));
			}
		}
		for (const TPair<FBatchKey, TArray<FfRow>>& Batch : Found)
		{
			const FBatchKey& K = Batch.Key;
			const FfBatch Head = {K.Kind, K.Model, K.East, K.North, 1, uint32(Rows.Num()), uint32(Batch.Value.Num())};
			Batches.Add(Head);
			Rows.Append(Batch.Value);
		}
	}
	// As in the game, goods are only drawn near the player: here the first hundred belts.
	const float Travel = FMath::Fmod(float(Time) * BeltSpeed, GoodsApart);
	for (int32 i = 0; i < FMath::Min(Count, 100); ++i)
	{
		const FVector3f At = PlaceOf(i) + FVector3f(0.f, 1.f, 2.5f);
		for (float Far = Travel; Far < BeltLong; Far += GoodsApart)
		{
			const float Before = At.Z + Far - float(Step) * BeltSpeed;
			const FfGood Good = {{At.X, At.Y, At.Z + Far}, {At.X, At.Y, Before}, 0.f, 0.f, FMath::Exp(-Far / 4.f)};
			Goods.Add(Good);
		}
	}
	const FfPile Bars = {1, 0, uint32(Goods.Num())};
	Piles.Add(Bars);
	Draw = {sizeof(FfDraw), float(FMath::Fmod(Time, 4096.0)), Batches.GetData(), size_t(Batches.Num()), Rows.GetData(),
		size_t(Rows.Num()), Piles.GetData(), size_t(Piles.Num()), Goods.GetData(), size_t(Goods.Num()), nullptr, 0, 1, 0, 0, nullptr};
}
