#include "FFBlocks.h"

#include "Algo/Find.h"
#include "Components/InstancedStaticMeshComponent.h"
#include "Components/PointLightComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/GameInstance.h"
#include "Engine/StaticMesh.h"
#include "FFBlocksFile.h"
#include "FFCopies.h"
#include "FFCover.h"
#include "FFLandLooks.h"
#include "FFLinkSubsystem.h"
#include "FFPlace.h"
#include "HAL/FileManager.h"
#include "Materials/MaterialInterface.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

DEFINE_LOG_CATEGORY_STATIC(LogFFBlocks, Log, All);

/// How far a lid swings, and how far off lamps still shine, in cm.
static constexpr float LidOpen = 105.f, LampsSeen = 15000.f;


namespace
{
	/// What each kind is made of, and its colour on top of that.
	struct FLook
	{
		const TCHAR* Kind;
		bool Timber;
		FVector3f Tint;
	};
	const FLook BoxLooks[] = {
		{TEXT("wall"), false, FVector3f(1.f, .96f, .88f)}, {TEXT("stone"), false, FVector3f(.80f, .82f, .84f)},
		{TEXT("pillar"), false, FVector3f(1.1f, 1.06f, .98f)}, {TEXT("stairs"), false, FVector3f(.95f, .92f, .86f)},
		{TEXT("fence"), false, FVector3f(.72f, .74f, .72f)}, {TEXT("floor"), true, FVector3f(.80f, .72f, .62f)},
		{TEXT("roof"), true, FVector3f(.42f, .40f, .40f)}, {TEXT("cover"), true, FVector3f(1.f, .90f, .76f)},
		{TEXT("timber"), true, FVector3f(.86f, .72f, .58f)}};

	/// Things of the expedition lands that lie at an angle are rows of small square boxes, and rocks are single ones.
	/// They are drawn as what they are, with the shapes of the land's own rocks and shrubs (world/build_extraction.py).
	struct FThings
	{
		FFFCopies Stone, Timber;
		TMap<UStaticMesh*, FFFCopies> Grown;
		TMap<UStaticMesh*, FFFCopies> Salt;
	};

	/// A beam between two points on its middle line, in cm.
	void Beam(FFFCopies& Of, const FVector& From, const FVector& To, double Wide, double High, const FVector3f& Tint)
	{
		const FVector Along = To - From;
		Of.Places.Emplace(Along.Rotation(), (From + To) / 2, FVector(Along.Size(), Wide, High) / 100);
		Of.Tints.Add(Tint);
	}

	/// A shape that fills a box, given by its middle and size in cm. One and the same place always gets the same shape.
	void Fill(TMap<UStaticMesh*, FFFCopies>& All, const FFFGrowthLook& Look, const FVector& Middle, const FVector& Size, double Yaw,
		const FVector3f& Tint)
	{
		const uint32 Chance = FFCover::Mix(uint32(FMath::RoundToInt32(Middle.X)), uint32(FMath::RoundToInt32(Middle.Y)));
		UStaticMesh* Shape = Look.Shapes.Num() ? Look.Shapes[Chance % Look.Shapes.Num()].Get() : nullptr;
		if (!Shape)
		{
			return;
		}
		const FBoxSphereBounds Bounds = Shape->GetBounds();
		const FVector Scale = Size / (2.0 * Bounds.BoxExtent.ComponentMax(FVector(1.0)));
		const FRotator Turn(0.0, Yaw + (Chance & 1024 ? 180.0 : 0.0), 0.0);
		FFFCopies& Mine = All.FindOrAdd(Shape);
		Mine.Places.Emplace(Turn, Middle - Turn.RotateVector(Bounds.Origin * Scale), Scale);
		Mine.Tints.Add(Tint * (.88f + .24f * float(Chance % 1000) / 1000.f));
	}

	/// How wide a row of square boxes really is, in cm, or 0 when boxes of this kind are never a row.
	double WidthOf(const FString& Kind)
	{
		return Kind == TEXT("stone") ? 100.0 : Kind == TEXT("wall") ? 80.0 : Kind == TEXT("timber") ? 110.0
			: Kind == TEXT("cover") ? 110.0 : Kind == TEXT("rail") ? 20.0 : Kind == TEXT("hedge") ? 190.0 : 0.0;
	}

	/// How many boxes from this one on are one row: squares of one size, each touching the next, on one line.
	size_t RowFrom(const std::vector<FFBlocksFile::Block>& All, size_t First)
	{
		const auto Side = [](const FFBlocksFile::Block& One) { return FIntPoint(One.High.X - One.Low.X, One.High.Z - One.Low.Z); };
		const auto Step = [&All](size_t To) { return FVector2D(All[To].Low.X - All[To - 1].Low.X, All[To].Low.Z - All[To - 1].Low.Z); };
		const FIntPoint Square = Side(All[First]);
		if (FMath::Abs(Square.X - Square.Y) > 2 || Square.X < 1190 || Square.X > 1810)
		{
			return 1;
		}
		size_t Next = First + 1;
		for (; Next < All.size() && All[Next].Kind == All[First].Kind; ++Next)
		{
			const FIntPoint Mine = Side(All[Next]);
			const FVector2D Now = Step(Next);
			if (FMath::Abs(Mine.X - Square.X) > 2 || FMath::Abs(Mine.Y - Square.Y) > 2 || Now.Size() > Square.X + 5 || Now.Size() < 100
				|| (Next > First + 1 && !Now.Equals(Step(First + 1), 5.0)))
			{
				break;
			}
		}
		return Next - First;
	}

	/// What lies about to be taken (world/small_places.py): the plant of FFGrowth.h that shows it, how many of it stand
	/// about its spot, how far out in cm, how large, and its colour on top. `Home` is what it grows at, if it brings that
	/// along: one of it lies there as large, turned the same way, and stays when the find is taken.
	struct FFindLook
	{
		const TCHAR* Kind;
		const TCHAR* Plant;
		int32 Many;
		float Wide, Size;
		FVector3f Tint;
		const TCHAR* Home = nullptr;
	};
	const FFindLook FindLooks[] = {
		{TEXT("herbs"), TEXT("herbs"), 4, 45.f, 1.35f, FVector3f(1.f, 1.f, 1.f)},
		{TEXT("poppies"), TEXT("poppy"), 4, 40.f, 1.3f, FVector3f(1.f, 1.f, 1.f)},
		{TEXT("branches"), TEXT("branches"), 2, 30.f, 1.3f, FVector3f(1.f, 1.f, 1.f)},
		{TEXT("stones"), TEXT("rock"), 4, 45.f, .36f, FVector3f(1.25f, 1.2f, 1.1f)},
		{TEXT("clay_lumps"), TEXT("rock"), 4, 40.f, .30f, FVector3f(1.1f, .72f, .5f)},
		{TEXT("iron_bits"), TEXT("rock"), 4, 40.f, .30f, FVector3f(1.1f, .5f, .35f)},
		{TEXT("copper_bits"), TEXT("rock"), 4, 40.f, .30f, FVector3f(.5f, .95f, .78f)},
		{TEXT("mushrooms"), TEXT("rock"), 5, 40.f, .14f, FVector3f(.85f, .5f, .3f)},
		{TEXT("millcaps"), TEXT("millcaps"), 1, 0.f, 1.f, FVector3f(1.f, 1.f, 1.f), TEXT("millcap_bough")},
		{TEXT("flax_tufts"), TEXT("flax"), 3, 30.f, .8f, FVector3f(1.f, 1.f, 1.f)},
		// Dew in a hollow of the ground, to drink from: nobody takes it away.
		{TEXT("spring"), TEXT("spring"), 1, 0.f, .45f, FVector3f(1.f, 1.f, 1.f)},
		{TEXT("berries"), TEXT("herbs"), 3, 40.f, .9f, FVector3f(.5f, .35f, .75f)},
		{TEXT("nuts"), TEXT("rock"), 6, 35.f, .09f, FVector3f(.75f, .5f, .25f)},
		{TEXT("nest"), TEXT("rock"), 3, 14.f, .11f, FVector3f(1.4f, 1.35f, 1.2f)},
		{TEXT("lost_bundle"), TEXT("sacks"), 1, 0.f, .8f, FVector3f(1.f, 1.f, 1.f)}};
	/// Further off than this, in cm, a find isn't made out.
	constexpr float FindsSeen = 9000.f;

	FFPlace::Cm ToCm(const FFBlocksFile::Place& At)
	{
		return FFPlace::FromLand(At.X / 1000.0, At.Y / 1000.0, At.Z / 1000.0);
	}

	/// Whether a place of our files, in millimetres of the land, is this one of the game, in those of a builder.
	bool IsAt(const FIntVector& Of, const FfPos& Here)
	{
		// On a finer land a place of a mine, which is as big as what is built, may be told a little off.
		return (FVector(Of) * FFPlace::Scale()).Equals(FVector(Here.x, Here.y, Here.z), FFPlace::Scale() - 0.5);
	}

	/// A bare box of ten metres and more has no size to the eye. So it gets a foot, a course of stone every few metres and
	/// an edge on top, and a tower battlements and slits. Only to look at: they stand out less than a hand's length.
	void Dress(FFFCopies& Stone, FFFCopies& Dark, const FBox& Box, bool bTower, const FVector3f& Tint)
	{
		const FVector Middle = Box.GetCenter(), Size = Box.GetSize();
		const auto Course = [&](double From, double High, double Out)
		{
			Stone.Places.Emplace(FRotator::ZeroRotator, FVector(Middle.X, Middle.Y, Box.Min.Z + From + High / 2), (Size + FVector(2 * Out, 2 * Out, 0.0)) * FVector(.01, .01, 0.0) + FVector(0.0, 0.0, High / 100));
			Stone.Tints.Add(Tint * .82f);
		};
		// Boxes reach into the ground, so the foot is a high one.
		Course(0.0, 260.0, 18.0);
		const int32 Floors = FMath::Max(2, FMath::RoundToInt32(Size.Z / 480.0));
		for (int32 i = 1; i < Floors; ++i)
		{
			Course(Size.Z * i / Floors, 28.0, 9.0);
		}
		Course(Size.Z - 45.0, 50.0, 16.0);
		if (!bTower)
		{
			return;
		}
		const int32 Teeth = FMath::Max(2, FMath::RoundToInt32(Size.X / 170.0));
		for (int32 Side = 0; Side < 4; ++Side)
		{
			const FRotator Turn(0.0, 90.0 * Side, 0.0);
			const double Out = (Side % 2 ? Size.Y : Size.X) / 2, Along = Side % 2 ? Size.X : Size.Y;
			for (int32 i = 0; i < Teeth; ++i)
			{
				const double At = Along * ((i + .5) / Teeth - .5);
				Stone.Places.Emplace(Turn, FVector(Middle.X, Middle.Y, Box.Max.Z + 45.0) + Turn.RotateVector(FVector(Out - 12.0, At, 0.0)), FVector(.45, Along / Teeth * .0056, .95));
				Stone.Tints.Add(Tint * .9f);
			}
			for (int32 i = 1; i < Floors; ++i)
			{
				Dark.Places.Emplace(Turn, FVector(Middle.X, Middle.Y, Box.Min.Z + Size.Z * (i + .5) / Floors) + Turn.RotateVector(FVector(Out, 0.0, 0.0)), FVector(.03, .22, 1.3));
				Dark.Tints.Add(FVector3f(.05f, .045f, .04f));
			}
		}
	}

	/// Draws what begins with this box, unless it is an ordinary box, and says how many boxes it took.
	size_t PutUpThing(FThings& Out, const FString& Kind, const std::vector<FFBlocksFile::Block>& All, size_t First,
		const FFFGrowthLook* Rock, const FFFGrowthLook* Shrub)
	{
		const auto Corner = [](const FFBlocksFile::Place& At) { const FFPlace::Cm Is = ToCm(At); return FVector(Is.X, Is.Y, Is.Z); };
		const FBox Box(TArray<FVector>{Corner(All[First].Low), Corner(All[First].High)});
		const FVector Middle = Box.GetCenter(), Size = Box.GetSize();
		if (Rock && (Kind == TEXT("crag") || Kind == TEXT("salt")))
		{
			const bool bSalt = Kind == TEXT("salt");
			// A little larger than the box, as a rock has no corners.
			Fill(bSalt ? Out.Salt : Out.Grown, *Rock, Middle, Size * FVector(1.15, 1.15, 1.08), 0.0,
				bSalt ? FVector3f(1.7f, 1.62f, 1.5f) : FVector3f(.72f, .70f, .66f));
			return 1;
		}
		const double Wide = WidthOf(Kind);
		const size_t Row = Wide > 0.0 ? RowFrom(All, First) : 1;
		const bool bRail = Kind == TEXT("rail"), bHedge = Kind == TEXT("hedge") && Shrub;
		if (Row < 2 && !bRail && !bHedge)
		{
			return 0;
		}
		// The top of the middle line, from one end to the other, and how high it stands there.
		TArray<FVector> Tops;
		double High = 0.0;
		if (Row > 1)
		{
			for (size_t i = First; i < First + Row; ++i)
			{
				const FBox Each(TArray<FVector>{Corner(All[i].Low), Corner(All[i].High)});
				Tops.Emplace(Each.GetCenter().X, Each.GetCenter().Y, Each.Max.Z);
				High = FMath::Max(High, Each.GetSize().Z);
			}
			const FVector Half = (Tops[1] - Tops[0]).GetSafeNormal2D() * Size.X / 2;
			Tops[0] -= Half;
			Tops.Last() += Half;
		}
		else
		{
			const FVector Half = Size.X > Size.Y ? FVector(Size.X / 2, 0.0, 0.0) : FVector(0.0, Size.Y / 2, 0.0);
			const int32 Parts = FMath::Max(1, FMath::RoundToInt32(Half.Size() / 60.0));
			for (int32 i = 0; i <= Parts; ++i)
			{
				Tops.Add(FVector(Middle.X, Middle.Y, Box.Max.Z) + Half * (2.0 * i / Parts - 1.0));
			}
			High = Size.Z;
		}
		if (bRail)
		{
			// A post at every other place, and two rails between them.
			const FVector3f Tint(.72f, .60f, .47f);
			for (int32 i = 0; i < Tops.Num(); i += 2)
			{
				Out.Timber.Places.Emplace(FRotator(0.0, (Tops.Last() - Tops[0]).Rotation().Yaw, 0.0), Tops[i] - FVector(0.0, 0.0, High / 2), FVector(.14, .14, High / 100));
				Out.Timber.Tints.Add(Tint);
				const int32 To = FMath::Min(i + 2, Tops.Num() - 1);
				for (const double Down : {18.0, 68.0})
				{
					if (To > i)
					{
						Beam(Out.Timber, Tops[i] - FVector(0.0, 0.0, Down), Tops[To] - FVector(0.0, 0.0, Down), 7.0, 13.0, Tint);
					}
				}
			}
			return Row;
		}
		const FLook* Look = BoxLooks;
		for (const FLook& Each : BoxLooks)
		{
			Look = Kind == Each.Kind ? &Each : Look;
		}
		for (int32 i = 0; i + 1 < Tops.Num(); ++i)
		{
			const FVector Down(0.0, 0.0, High / 2);
			if (bHedge)
			{
				const FVector Along = Tops[i + 1] - Tops[i];
				// They grow into each other.
				Fill(Out.Grown, *Shrub, (Tops[i] + Tops[i + 1]) / 2 - Down, FVector(Along.Size2D() * 1.7, Wide * 1.1, High * 1.05), Along.Rotation().Yaw,
					FVector3f(.62f, .74f, .46f));
			}
			else
			{
				Beam(Look->Timber ? Out.Timber : Out.Stone, Tops[i] - Down, Tops[i + 1] - Down, Wide, High, Look->Tint);
			}
		}
		return Row;
	}


	/// The .ffmodels file that was made for the land with these buildings, or nothing. Each land has its buildings
	/// in a .ffblocks file too, and the models lie beside that one or, as make.py assets needs them, in a folder
	/// of the same name.
	FString ModelsFor(const TArray<uint8>& Buildings)
	{
		TArray<FString> Lands;
		for (const TCHAR* Option : {TEXT("FFMap="), TEXT("FFRoundMap=")})
		{
			FString Map;
			if (FParse::Value(FCommandLine::Get(), Option, Map))
			{
				Lands.Add(FPaths::ChangeExtension(Map, TEXT("ffblocks")));
			}
		}
		const FString Folder = FPaths::ProjectDir() / TEXT("Data/Made");
		TArray<FString> Names;
		IFileManager::Get().FindFiles(Names, *(Folder / TEXT("*.ffblocks")), true, false);
		for (const FString& Name : Names)
		{
			Lands.Add(Folder / Name);
		}
		// The lands of private homes lie in a folder of their own.
		Names.Reset();
		IFileManager::Get().FindFiles(Names, *(Folder / TEXT("shelf/*.ffblocks")), true, false);
		for (const FString& Name : Names)
		{
			Lands.Add(Folder / TEXT("shelf") / Name);
		}
		for (const FString& Land : Lands)
		{
			const FString Name = FPaths::GetBaseFilename(Land) + TEXT(".ffmodels");
			for (const FString& Models : {FPaths::GetPath(Land) / Name, Folder / FPaths::GetBaseFilename(Land) / Name})
			{
				TArray<uint8> Bytes;
				if (FPaths::FileExists(Models) && FFileHelper::LoadFileToArray(Bytes, *Land, FILEREAD_Silent) && Bytes == Buildings)
				{
					return Models;
				}
			}
		}
		return {};
	}

	/// The modelled buildings: each shape and where its copies stand. A shape is one of the abbey's
	/// (world/abbey/gamemodels.py) by its bare name, or a mesh of the factory's by its whole path
	/// (world/yard_blocks.py, as_models). Gives the ground that the abbey's cover, in metres east and north, and
	/// puts into `Hidden` the boxes that the factory's draw, by their number; neither kind of box is drawn.
	/// Without the file nothing is put up, and a box stays when its shape was never imported.
	TArray<FBox2D> PutUpModels(AActor* Owner, const FString& Path, TSet<int32>& Hidden)
	{
		FString Text;
		TSharedPtr<FJsonObject> File;
		if (!FPaths::FileExists(Path))
		{
			return {};
		}
		const TArray<TSharedPtr<FJsonValue>>*Names = nullptr, *Rows = nullptr, *Over = nullptr;
		if (!FFileHelper::LoadFileToString(Text, *Path) || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), File) ||
			!File || !File->TryGetArrayField(TEXT("meshes"), Names) || !File->TryGetArrayField(TEXT("copies"), Rows) ||
			!File->TryGetArrayField(TEXT("over"), Over))
		{
			UE_LOG(LogFFBlocks, Error, TEXT("%s can't be read."), *Path);
			return {};
		}
		TArray<UStaticMesh*> Shapes;
		for (const TSharedPtr<FJsonValue>& Name : *Names)
		{
			const FString One = Name->AsString();
			const bool bWhole = One.StartsWith(TEXT("/"));
			const FString Asset = bWhole ? One : TEXT("/Game/Made/Abbey/Meshes/") + One;
			Shapes.Add(LoadObject<UStaticMesh>(nullptr, *(Asset + TEXT(".") + FPaths::GetBaseFilename(Asset)), nullptr, LOAD_NoWarn));
			if (!Shapes.Last() && bWhole)
			{
				UE_LOG(LogFFBlocks, Warning, TEXT("No shape %s: its boxes stand bare"), *One);
				continue;
			}
			if (!Shapes.Last())
			{
				UE_LOG(LogFFBlocks, Error, TEXT("No shape %s: run unreal/make.py assets with the abbey's models in Data/Made/abbey"), *One);
				return {};
			}
		}
		TArray<FFFCopies> Copies;
		Copies.SetNum(Shapes.Num());
		int32 Stand = 0;
		// Shape, x east, y up, z north in metres, turn from east towards north in degrees, size along its own axes.
		for (const TSharedPtr<FJsonValue>& Row : *Rows)
		{
			const TArray<TSharedPtr<FJsonValue>>& Of = Row->AsArray();
			const int32 Shape = Of.Num() == 8 ? int32(Of[0]->AsNumber()) : -1;
			if (!Copies.IsValidIndex(Shape))
			{
				continue;
			}
			const FFPlace::Cm At = FFPlace::FromLand(Of[1]->AsNumber(), Of[2]->AsNumber(), Of[3]->AsNumber());
			if (!Shapes[Shape])
			{
				continue;
			}
			// Unrotated, a model of the abbey has its east along X and its south along Y, so a quarter turn sets it on the
			// map. The factory's have their north along X and their east along Y already (unreal/Make/factory_parts/bake.py).
			const bool bFactory = (*Names)[Shape]->AsString().StartsWith(TEXT("/"));
			Copies[Shape].Places.Emplace(FRotator(0, (bFactory ? 0 : 90) - Of[4]->AsNumber(), 0), FVector(At.X, At.Y, At.Z),
				FVector(Of[5]->AsNumber(), Of[6]->AsNumber(), Of[7]->AsNumber()));
			++Stand;
		}
		for (int32 i = 0; i < Shapes.Num(); ++i)
		{
			if (Copies[i].Places.Num())
			{
				Copies[i].PutUp(Owner, Shapes[i]);
			}
		}
		// Each is a name, then west, south, east, north.
		TArray<FBox2D> Covered;
		for (const TSharedPtr<FJsonValue>& Row : *Over)
		{
			const TArray<TSharedPtr<FJsonValue>>& Of = Row->AsArray();
			if (Of.Num() == 5)
			{
				Covered.Emplace(FVector2D(Of[1]->AsNumber(), Of[2]->AsNumber()), FVector2D(Of[3]->AsNumber(), Of[4]->AsNumber()));
			}
		}
		// Each is a box's number and the shape that draws it.
		const TArray<TSharedPtr<FJsonValue>>* Drawn = nullptr;
		if (File->TryGetArrayField(TEXT("hidden"), Drawn))
		{
			for (const TSharedPtr<FJsonValue>& Row : *Drawn)
			{
				const TArray<TSharedPtr<FJsonValue>>& Of = Row->AsArray();
				const int32 Shape = Of.Num() == 2 ? int32(Of[1]->AsNumber()) : -1;
				if (Shapes.IsValidIndex(Shape) && Shapes[Shape])
				{
					Hidden.Add(int32(Of[0]->AsNumber()));
				}
			}
		}
		UE_LOG(LogFFBlocks, Display, TEXT("%d models stand, in place of %d boxes."), Stand, Hidden.Num());
		return Covered;
	}
}

AFFBlocks::AFFBlocks()
{
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
	RootComponent->SetMobility(EComponentMobility::Static);
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.TickInterval = 0.25f;
}

FTransform AFFBlocks::Lie(const FChest& Chest, const FLidPart& Part)
{
	// Up and over towards the north: the lock is on the south side.
	const FQuat Swing = Chest.Open ? FQuat(FVector::RightVector, FMath::DegreesToRadians(LidOpen)) : FQuat::Identity;
	if (Part.Inside)
	{
		return FTransform(FQuat::Identity, Part.Middle, Chest.Open ? Part.Size : FVector::ZeroVector);
	}
	return FTransform(Swing, Chest.Hinge + Swing.RotateVector(Part.Middle - Chest.Hinge), Part.Size);
}

void AFFBlocks::PutUpFinds(const TArray<TPair<FString, FIntVector>>& Spots, const UFFLandLooks& Looks)
{
	TArray<UStaticMesh*> Shapes;
	TArray<FFFCopies> Copies;
	TMap<UStaticMesh*, FFFCopies> Homes;
	// The land's height in its own millimetres; the game counts in those of a builder.
	const auto Ground = [this, Scale = FFPlace::Scale()](double East, double North)
	{
		return Link->Library().height(Link->Client(), FMath::RoundToInt32(East * Scale), FMath::RoundToInt32(North * Scale)) / Scale;
	};
	for (const TPair<FString, FIntVector>& Spot : Spots)
	{
		// The name of its kind, then its number.
		FString Kind, Number;
		if (!Spot.Key.Split(TEXT("_"), &Kind, &Number, ESearchCase::CaseSensitive, ESearchDir::FromEnd))
		{
			continue;
		}
		const FFindLook* Look = Algo::FindByPredicate(FindLooks, [&Kind](const FFindLook& One) { return Kind == One.Kind; });
		const FFFGrowthLook* Plant = Look ? Looks.Growth.Find(FName(Look->Plant)) : nullptr;
		if (!Plant || !Plant->Shapes.Num())
		{
			continue;
		}
		FRandomStream Own(FCString::Atoi(*Number) + 1);
		UStaticMesh* Mesh = Plant->Shapes[Own.RandHelper(Plant->Shapes.Num())].Get();
		if (!Mesh)
		{
			continue;
		}
		FFind& Find = Finds.AddDefaulted_GetRef();
		Find.At = Spot.Value;
		Find.Shape = Shapes.AddUnique(Mesh);
		if (Copies.Num() < Shapes.Num())
		{
			FFFCopies& New = Copies.AddDefaulted_GetRef();
			New.Moves = true;
			New.Shadow = false;
			New.Reach = FindsSeen;
		}
		FFFCopies& Mine = Copies[Find.Shape];
		Find.First = Mine.Places.Num();
		for (int32 i = 0; i < Look->Many; ++i)
		{
			const float Turn = 360.f * (i + Own.FRand() * .6f) / Look->Many, Out = i ? Look->Wide * (.5f + .5f * Own.FRand()) : 0.f;
			const FVector Aside = FRotator(0, Turn, 0).RotateVector(FVector(Out, 0, 0));
			const int32 High = FMath::RoundToInt32(Ground(Spot.Value.X + Aside.Y * 10, Spot.Value.Z + Aside.X * 10));
			const FFPlace::Cm At = ToCm({Spot.Value.X, High, Spot.Value.Z});
			Find.Copies.Emplace(FRotator(0, Own.FRand() * 360.f, 0), FVector(At.X, At.Y, At.Z) + Aside, FVector(Look->Size * (.85f + .3f * Own.FRand())));
			Mine.Places.Add(Find.Copies.Last());
			Mine.Tints.Add(Look->Tint);
		}
		const FFFGrowthLook* Home = Look->Home ? Looks.Growth.Find(FName(Look->Home)) : nullptr;
		UStaticMesh* Bed = Home && Home->Shapes.Num() ? Home->Shapes[Own.RandHelper(Home->Shapes.Num())].Get() : nullptr;
		if (!Bed)
		{
			continue;
		}
		// It is long, so it lies as the ground does, and the find leans with it.
		const auto Rise = [&](int32 East, int32 North)
		{
			return (Ground(Spot.Value.X + East, Spot.Value.Z + North) - Ground(Spot.Value.X - East, Spot.Value.Z - North)) / (2.0 * (East + North));
		};
		FTransform& Lies = Find.Copies[0];
		Lies.SetRotation(FRotationMatrix::MakeFromZX(FVector(-Rise(0, 600), -Rise(600, 0), 1.0), Lies.GetUnitAxis(EAxis::X)).ToQuat());
		Mine.Places.Last() = Lies;
		FFFCopies& Under = Homes.FindOrAdd(Bed);
		Under.Reach = FindsSeen;
		Under.Places.Add(Lies);
		Under.Tints.Add(Look->Tint);
	}
	for (const TPair<UStaticMesh*, FFFCopies>& Home : Homes)
	{
		Home.Value.PutUp(this, Home.Key);
	}
	for (int32 i = 0; i < Shapes.Num(); ++i)
	{
		Growing.Add(Copies[i].PutUp(this, Shapes[i]));
	}
}

void AFFBlocks::Tick(float Seconds)
{
	Super::Tick(Seconds);
	if (!Link || !Link->Client())
	{
		return;
	}
	FfPos Empty[64];
	const size_t Count = Link->Library().empty_chests(Link->Client(), Empty, UE_ARRAY_COUNT(Empty));
	TBitArray<> Picked(false, Growing.Num());
	for (FFind& Find : Finds)
	{
		bool Taken = false;
		for (size_t i = 0; i < Count; ++i)
		{
			Taken = Taken || IsAt(Find.At, Empty[i]);
		}
		if (Taken == Find.Taken)
		{
			continue;
		}
		Find.Taken = Taken;
		for (int32 i = 0; i < Find.Copies.Num(); ++i)
		{
			FTransform Now = Find.Copies[i];
			Now.SetScale3D(Taken ? FVector::ZeroVector : Now.GetScale3D());
			Growing[Find.Shape]->UpdateInstanceTransform(Find.First + i, Now, true);
		}
		Picked[Find.Shape] = true;
	}
	for (int32 i = 0; i < Growing.Num(); ++i)
	{
		if (Picked[i])
		{
			Growing[i]->MarkRenderStateDirty();
		}
	}
	if (!Lids)
	{
		return;
	}
	bool Changed = false;
	for (FChest& Chest : Chests)
	{
		bool Open = false;
		for (size_t i = 0; i < Count; ++i)
		{
			Open = Open || IsAt(Chest.At, Empty[i]);
		}
		if (Open == Chest.Open)
		{
			continue;
		}
		Chest.Open = Open;
		for (int32 i = 0; i < Chest.Parts.Num(); ++i)
		{
			Lids->UpdateInstanceTransform(Chest.First + i, Lie(Chest, Chest.Parts[i]));
		}
		Changed = true;
	}
	if (Changed)
	{
		Lids->MarkRenderStateDirty();
	}
}


void AFFBlocks::BeginPlay()
{
	Super::BeginPlay();
	Link = GetGameInstance() ? GetGameInstance()->GetSubsystem<UFFLinkSubsystem>() : nullptr;
	if (Link)
	{
		Listening = Link->OnFrame.AddUObject(this, &AFFBlocks::OnFrame);
	}
}

void AFFBlocks::EndPlay(const EEndPlayReason::Type Reason)
{
	if (Link)
	{
		Link->OnFrame.Remove(Listening);
	}
	Super::EndPlay(Reason);
}

void AFFBlocks::OnFrame(const FfFrame& Frame)
{
	if (!Stood || *Stood != Frame.land)
	{
		Stood = Frame.land;
		PutUp();
	}
}

void AFFBlocks::PutUp()
{
	TInlineComponentArray<UPrimitiveComponent*> Shapes(this);
	for (UPrimitiveComponent* Shape : Shapes)
	{
		Shape->DestroyComponent();
	}
	TInlineComponentArray<UPointLightComponent*> Lights(this);
	for (UPointLightComponent* Light : Lights)
	{
		Light->DestroyComponent();
	}
	Chests.Reset();
	Lids = nullptr;
	Finds.Reset();
	Growing.Reset();
	const FFFLibrary& Library = Link->Library();
	TArray<uint8> Bytes;
	Bytes.SetNumUninitialized(int32(Library.buildings(Link->Client(), nullptr, 0)));
	if (Bytes.IsEmpty())
	{
		return;
	}
	Library.buildings(Link->Client(), Bytes.GetData(), size_t(Bytes.Num()));
	// The models were made for the land's own buildings, which come first; the mines under it are not among them.
	TArray<uint8> Own;
	Own.SetNumUninitialized(int32(Library.land_buildings(Link->Client(), nullptr, 0)));
	Library.land_buildings(Link->Client(), Own.GetData(), size_t(Own.Num()));
	FFBlocksFile::All All;
	if (!FFBlocksFile::Read(Bytes.GetData(), size_t(Bytes.Num()), All))
	{
		UE_LOG(LogFFBlocks, Error, TEXT("What stands on this land can't be read."));
		return;
	}
	const UFFLandLooks* Made = LoadObject<UFFLandLooks>(nullptr, TEXT("/Game/Made/Brook/Looks.Looks"), nullptr, LOAD_NoWarn);
	UStaticMesh* Cube = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Cube.Cube"));
	if (!Made || !Cube)
	{
		UE_LOG(LogFFBlocks, Error, TEXT("No looks: run unreal/make.py models assets"));
		return;
	}
	TSet<int32> Hidden;
	const TArray<FBox2D> Modelled = PutUpModels(this, ModelsFor(Own), Hidden);
	// The boxes that no model of the factory's draws.
	std::vector<FFBlocksFile::Block> Shown;
	for (size_t i = 0; i < All.Blocks.size(); ++i)
	{
		if (!Hidden.Contains(int32(i)))
		{
			Shown.push_back(All.Blocks[i]);
		}
	}
	TArray<TPair<FString, FIntVector>> Lying;
	for (const FFBlocksFile::Spot& Spot : All.Spots)
	{
		if (Spot.Kind == "forage" || Spot.Kind == "spring")
		{
			Lying.Emplace(UTF8_TO_TCHAR(Spot.In.c_str()), FIntVector(Spot.At.X, Spot.At.Y, Spot.At.Z));
		}
		if (Spot.Kind == "cache")
		{
			FChest& Chest = Chests.AddDefaulted_GetRef();
			Chest.At = FIntVector(Spot.At.X, Spot.At.Y, Spot.At.Z);
			const FFPlace::Cm Back = ToCm({Spot.At.X, Spot.At.Y + 420, Spot.At.Z + 300});
			Chest.Hinge = FVector(Back.X, Back.Y, Back.Z);
		}
	}
	PutUpFinds(Lying, *Made);
	FFFCopies Copies[2];
	FThings Things;
	const FFFGrowthLook* Rock = Made->Growth.Find(TEXT("crag"));
	const FFFGrowthLook* Shrub = Made->Growth.Find(TEXT("shrub"));
	for (size_t Next = 0, Row = 1; Next < Shown.size(); Next += Row)
	{
		FFBlocksFile::Block One = Shown[Next];
		Row = 1;
		// A box that a model covers is not drawn. It still stops a body; the simulation has it.
		const FVector2D West(One.Low.X / 1000.0, One.Low.Z / 1000.0), East(One.High.X / 1000.0, One.High.Z / 1000.0);
		if (Modelled.ContainsByPredicate([&](const FBox2D& Over) { return Over.IsInsideOrOn(West) && Over.IsInsideOrOn(East); }))
		{
			continue;
		}
		const FString Kind = UTF8_TO_TCHAR(All.Kinds[One.Kind].c_str());
		Row = Modelled.IsEmpty() ? PutUpThing(Things, Kind, Shown, Next, Rock, Shrub) : 0;
		if (Row)
		{
			continue;
		}
		Row = 1;
		const FLook* Look = BoxLooks;
		for (const FLook& Each : BoxLooks)
		{
			Look = Kind == Each.Kind ? &Each : Look;
		}
		// The lid of a chest and what is nailed to it (world/places_blocks.py) swing; the rest of the chest stands.
		const int32 Wide = One.High.X - One.Low.X, Deep = One.High.Z - One.Low.Z;
		const bool Lid = Kind == TEXT("roof") && FMath::Abs(Wide - 960) <= 2 && FMath::Abs(Deep - 600) <= 2;
		const bool Strap = Kind == TEXT("timber") && FMath::Abs(Wide - 80) <= 2 && FMath::Abs(Deep - 620) <= 2;
		FChest* Chest = !Lid && !Strap ? nullptr : Chests.FindByPredicate([&One](const FChest& Each)
		{
			return FMath::Abs((One.Low.X + One.High.X) / 2 - Each.At.X) <= 350 && FMath::Abs((One.Low.Z + One.High.Z) / 2 - Each.At.Z) <= 50 &&
				One.High.Y > Each.At.Y + 500 && One.High.Y < Each.At.Y + 650;
		});
		if (Chest)
		{
			const int32 Rim = Chest->At.Y + 420;
			const FFPlace::Cm Low = ToCm({One.Low.X, FMath::Max(One.Low.Y, Rim), One.Low.Z}), High = ToCm(One.High);
			const FVector From(Low.X, Low.Y, Low.Z), To(High.X, High.Y, High.Z);
			Chest->Parts.Add({(From + To) / 2, (To - From).GetAbs() / 100, false});
			if (Lid)
			{
				continue;
			}
			// The strap goes on down the front and back of the chest.
			One.High.Y = Rim;
		}
		const FFPlace::Cm Low = ToCm(One.Low), High = ToCm(One.High);
		const FVector From(Low.X, Low.Y, Low.Z), To(High.X, High.Y, High.Z);
		FFFCopies& Mine = Copies[Look->Timber];
		// The engine's cube is a metre wide, around its middle.
		Mine.Places.Emplace(FRotator::ZeroRotator, (From + To) / 2, (To - From).GetAbs() / 100);
		Mine.Tints.Add(Look->Tint);
		// The landmarks of the expedition lands, 4 or 6 m wide, and the high walls of their halls.
		const bool bTower = Kind == TEXT("pillar") && FMath::Abs(Wide - Deep) <= 2 && Wide >= 3990 && Wide <= 6010;
		if (Modelled.IsEmpty() && One.High.Y - One.Low.Y >= 10000 && (bTower || Kind == TEXT("wall")))
		{
			Dress(Copies[0], Copies[1], FBox(TArray<FVector>{From, To}), bTower, Look->Tint);
		}
	}
	// The large maps have no modelled containers. Their chests are put together here in the measures of those of the
	// big map (world/places_blocks.py), and stand also after somebody has taken the contents. A lid swings when the game
	// lists its chest among the empty ones.
	for (const FFBlocksFile::Spot& Spot : All.Spots)
	{
		if (Spot.Kind != "chest" || !Modelled.IsEmpty())
		{
			continue;
		}
		// A box about a middle beside the spot, from one height above it to another, in mm.
		const auto Box = [&Spot](int32 East, int32 North, int32 Wide, int32 Deep, int32 Bottom, int32 Top)
		{
			const FFPlace::Cm Low = ToCm({Spot.At.X + East - Wide / 2, Spot.At.Y + Bottom, Spot.At.Z + North - Deep / 2});
			const FFPlace::Cm High = ToCm({Spot.At.X + East + Wide / 2, Spot.At.Y + Top, Spot.At.Z + North + Deep / 2});
			return FBox(TArray<FVector>{FVector(Low.X, Low.Y, Low.Z), FVector(High.X, High.Y, High.Z)});
		};
		const auto Stand = [&Copies](int32 Timber, const FBox& Of, const FVector3f& Tint)
		{
			Copies[Timber].Places.Emplace(FRotator::ZeroRotator, Of.GetCenter(), Of.GetSize() / 100);
			Copies[Timber].Tints.Add(Tint);
		};
		FChest& Chest = Chests.AddDefaulted_GetRef();
		Chest.At = FIntVector(Spot.At.X, Spot.At.Y, Spot.At.Z);
		Chest.Hinge = Box(0, 300, 0, 0, 420, 420).GetCenter();
		const auto Swings = [&Chest](const FBox& Of) { Chest.Parts.Add({Of.GetCenter(), Of.GetSize() / 100, false}); };
		const FVector3f Iron(.22f, .22f, .24f);
		Stand(1, Box(0, 0, 900, 550, 0, 420), FVector3f(.80f, .72f, .62f));
		Swings(Box(0, 0, 960, 600, 420, 580));
		for (const int32 East : {-300, 300})
		{
			Stand(0, Box(East, 0, 70, 620, 0, 420), Iron);
			Swings(Box(East, 0, 70, 620, 420, 600));
		}
		// The lock, on the south side.
		Stand(0, Box(0, -320, 140, 60, 300, 460), Iron);
	}
	for (const FFFCopies* Mine : {&Things.Stone, &Things.Timber})
	{
		FFFCopies& Boxes = Copies[Mine == &Things.Timber];
		Boxes.Places.Append(Mine->Places);
		Boxes.Tints.Append(Mine->Tints);
	}
	for (const auto& [Shape, Mine] : Things.Grown)
	{
		Mine.PutUp(this, Shape);
	}
	for (const auto& [Shape, Mine] : Things.Salt)
	{
		UInstancedStaticMeshComponent* Heaps = Mine.PutUp(this, Shape);
		for (int32 i = 0; i < Heaps->GetNumMaterials(); ++i)
		{
			Heaps->SetMaterial(i, Made->Stone);
		}
	}
	for (int32 Timber = 0; Timber < 2; ++Timber)
	{
		if (Copies[Timber].Places.Num())
		{
			Copies[Timber].PutUp(this, Cube)->SetMaterial(0, Timber ? Made->Timber : Made->Stone);
		}
	}
	FFFCopies Swinging;
	Swinging.Moves = true;
	for (FChest& Chest : Chests)
	{
		const FFPlace::Cm Inside = ToCm({Chest.At.X, Chest.At.Y + 422, Chest.At.Z});
		Chest.Parts.Add({FVector(Inside.X, Inside.Y, Inside.Z), FVector(.48, .84, .004), true});
		Chest.First = Swinging.Places.Num();
		for (const FLidPart& Part : Chest.Parts)
		{
			Swinging.Places.Add(Lie(Chest, Part));
			// The straps and the lid are darker than the inside is black. The narrow straps of the large maps are iron.
			const bool Iron = Part.Size.GetMin() < .075;
			Swinging.Tints.Add(Part.Inside ? FVector3f(.06f, .045f, .03f) : Iron ? FVector3f(.22f, .22f, .24f) : FVector3f(.55f, .47f, .38f));
		}
	}
	if (Swinging.Places.Num())
	{
		Lids = Swinging.PutUp(this, Cube);
		Lids->SetMaterial(0, Made->Timber);
	}
	int32 Lamps = 0;
	for (const FFBlocksFile::Spot& Spot : All.Spots)
	{
		if (Spot.Kind != "lamp")
		{
			continue;
		}
		const FFPlace::Cm At = ToCm(Spot.At);
		UPointLightComponent* Lamp = NewObject<UPointLightComponent>(this);
		Lamp->SetMobility(EComponentMobility::Movable);
		Lamp->SetupAttachment(RootComponent);
		Lamp->SetRelativeLocation(FVector(At.X, At.Y, At.Z));
		Lamp->SetLightColor(FLinearColor(1.f, .62f, .30f));
		Lamp->SetIntensityUnits(ELightUnits::Lumens);
		// Down a mine no daylight helps, and the eyes are set for the day above: its lamps burn brighter and reach further.
		const bool bDeep = Spot.In == "mine";
		Lamp->SetIntensity(bDeep ? 9000.f : 1800.f);
		Lamp->SetAttenuationRadius(bDeep ? 2400.f : 1600.f);
		// There are dozens of them, and shadows of lamps are among the dearest things.
		Lamp->SetCastShadows(false);
		// A lamp this far off lights nothing that anybody can make out.
		Lamp->MaxDrawDistance = LampsSeen;
		Lamp->MaxDistanceFadeRange = LampsSeen / 5;
		Lamp->RegisterComponent();
		AddInstanceComponent(Lamp);
		++Lamps;
	}
	UE_LOG(LogFFBlocks, Display, TEXT("%d blocks and %d lamps stand."), Copies[0].Places.Num() + Copies[1].Places.Num(), Lamps);
}
