#include "FFLand.h"

#include "Components/InstancedStaticMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/GameInstance.h"
#include "Engine/StaticMesh.h"
#include "Engine/Texture2D.h"
#include "Engine/World.h"
#include "FFBlocksFile.h"
#include "FFCopies.h"
#include "FFLandLooks.h"
#include "FFLinkSubsystem.h"
#include "FFPlace.h"
#include "FFReady.h"
#include "GameFramework/PlayerController.h"
#include "Kismet/KismetMaterialLibrary.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialParameterCollection.h"
#include "MeshDescription.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Misc/ScopeExit.h"
#include "StaticMeshAttributes.h"

DEFINE_LOG_CATEGORY_STATIC(LogFFLand, Log, All);

namespace
{
	/// So many seconds in each picture go into the land at most, except for what lies under the feet.
	constexpr double Budget = 0.004;
	/// And while the game opens, until all that is near stands: a player waits a moment, but never sees bare land.
	constexpr double OpeningBudget = 0.4;
	/// Trees within so many metres shade the eyes; together they count so much when no more light comes through. Looked at so often (s).
	constexpr double LeavesWide = 14.0;
	constexpr float LeavesFull = 2.4f, LeavesEvery = 0.3f;
	/// So many metres in one picture are no walk.
	constexpr double LeavesLeap = 30.0;
	/// Tiles this near come before plants and trees, and trees this near (cm) before the tiles beyond.
	constexpr int32 NearTiles = 5;
	constexpr double NearTrees = 150000.0;
	/// Built floors are looked up by squares of so many cm.
	constexpr double FloorSquare = 1600.0;
	/// Plants keep so far from a floor's edge, and grow freely under one that lies this high above them.
	constexpr double FloorEdge = 12.0, FloorHigh = 150.0;
	/// Beside whatever is built the ground is trodden: this far in cm beside the smallest things, by this share of its longer
	/// side farther beside large ones, and nowhere farther than FeetWide. What small players build is no larger than a tuft:
	/// there it is FeetSmall, as far as a piece of turf reaches. FeetFull of it is as good as bare at first.
	constexpr double FeetLeast = 180.0, FeetSmall = 90.0, FeetShare = .4, FeetWide = 450.0;
	constexpr float FeetFull = .9f, FeetFalls = 1.2f;
	/// Along a belt from so far beside its middle on, so far, and less.
	constexpr double WayWide = 45.0, WayFeet = 200.0;
	constexpr float WayWorn = .75f;
	/// A patch that carts have worn is this wide (ff_tracks). The list is asked for every so many seconds.
	constexpr double TrackWide = 200.0;
	constexpr float TrackEvery = 2.f;
	/// How far the water rises or falls for a river that runs high or low, in cm: at the shared homes, whose land is made
	/// large against its builders, and in an older world. And how fast it comes there, in cm a second.
	constexpr double RiseSmall = 8.0, RiseLarge = 25.0, RiseSpeed = .5;
	/// The picture of it: so many points a side, each so many cm. Painted anew after so many cm on the way, and not more
	/// often than so many seconds, for at most so many seconds a frame. brook.py has its size and looks no farther than
	/// half of it, less that way.
	constexpr int32 FeetPoints = 512;
	constexpr double FeetPoint = 50.0, FeetMoved = 1200.0;
	constexpr float FeetEvery = .25f;
	constexpr double FeetBudget = .0006;
	/// Grass lies down this far around what is about to be built (cm; breeze.py), glides there so fast, and stays down for so
	/// many seconds after it: until then the ground is trodden, if it was built.
	constexpr float SiteGlides = 14.f, SiteStays = .8f;
	/// What lies on trodden ground in place of the grass, and one in so many blades that leaves it there.
	constexpr const char* OnTrodden[] = {"grit", "pebble", "grit", "straw", "chips"};
	constexpr uint32 Fewer = 7;
	/// Tiles whose trees are collected in one go.
	constexpr int32 PlantedAtOnce = 60;
	/// How many tiles' tables are kept.
	constexpr int32 Kept = 400;
	/// Shadows of the ground itself matter only near by.
	constexpr int32 ShadowStep = 2;
	/// Metres a second that gusts travel in still weather, and what a storm adds; how strong they are in still weather,
	/// where a storm is 1; and the metres after which their pattern begins anew, as in Make/breeze.py.
	constexpr float Breeze = 2.5f, Storm = 9.f;
	constexpr double Calm = .3, GustsRound = 512.0;
	/// The ledges at ore places among the looks of things.
	const FName OreSort(TEXT("ore"));
	/// What a rock follows in FFFLandLook: it breaks where a tree falls.
	constexpr int32 RockColour = 3;

	/// The colour of a tree or a rock: that of its region, and no two quite alike. Metres in the world.
	FVector3f TintOf(const FFCover::RegionMap& Where, int32 Follows, double North, double East)
	{
		const uint32 Chance = FFCover::Mix(uint32(FMath::FloorToInt32(North * 10)), uint32(FMath::FloorToInt32(East * 10)));
		const float Light = .88f + .24f * float(Chance % 1000) / 1000.f;
		if (Follows < 1 || Follows > 3)
		{
			return FVector3f(Light);
		}
		float Share[FFCover::Regions];
		FFCover::Shares(Where, North, East, Share);
		FVector3f Out(0.f);
		for (int32 i = 0; i < FFCover::Regions; ++i)
		{
			const FFCover::Look& Look = FFCover::LookOf(i);
			const float* Tint = Follows == 1 ? Look.Leaf : Follows == 2 ? Look.Needle : Look.Rock;
			Out += FVector3f(Tint[0], Tint[1], Tint[2]) * Share[i] * Light;
		}
		return Out;
	}
}

AFFLand::AFFLand()
{
	PrimaryActorTick.bCanEverTick = true;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
	RootComponent->SetMobility(EComponentMobility::Static);
}

void AFFLand::BeginPlay()
{
	Super::BeginPlay();
	Looks = LoadObject<UFFLandLooks>(nullptr, TEXT("/Game/Made/Brook/Looks.Looks"), nullptr, LOAD_NoWarn);
	Link = GetGameInstance() ? GetGameInstance()->GetSubsystem<UFFLinkSubsystem>() : nullptr;
	Year = LoadObject<UMaterialParameterCollection>(nullptr, TEXT("/Game/Made/Brook/Year.Year"), nullptr, LOAD_NoWarn);
	if (!Looks || !Looks->Ground || !Link || !Link->Client())
	{
		UE_LOG(LogFFLand, Warning, TEXT("No land: %s"), Looks ? TEXT("no game is running") : TEXT("run unreal/make.py models assets"));
		SetActorTickEnabled(false);
		return;
	}
	// Written by world/unreal/export. Without it all land looks like that of the first region.
	FString Map, Path = FPaths::ProjectDir() / TEXT("Data/Made/world/regions.bin");
	if (FParse::Value(FCommandLine::Get(), TEXT("FFMap="), Map) && FPaths::FileExists(FPaths::ChangeExtension(Map, TEXT("regions"))))
	{
		// Another map than the big one brings its own.
		Path = FPaths::ChangeExtension(Map, TEXT("regions"));
	}
	const bool Read = FFileHelper::LoadFileToArray(Regions, *Path);
	const int32 Side = FMath::FloorToInt32(FMath::Sqrt(Regions.Num() / 4.f));
	if (!Read || Side <= 0 || Side * Side * 4 != Regions.Num())
	{
		Regions.Empty();
		UE_LOG(LogFFLand, Error, TEXT("%s can't be read."), *Path);
	}
	Soil = UMaterialInstanceDynamic::Create(Looks->Ground, this);
	Feet = UTexture2D::CreateTransient(FeetPoints, FeetPoints, PF_G8, TEXT("Feet"));
	if (Soil && Feet)
	{
		Feet->SRGB = false;
		Feet->Filter = TF_Bilinear;
		Feet->AddressX = Feet->AddressY = TA_Wrap;
		Feet->UpdateResource();
		Soil->SetTextureParameterValue(TEXT("Feet"), Feet);
	}
	AddMapFloors();
	Listening = Link->OnFrame.AddUObject(this, &AFFLand::OnFrame);
	Settings = FFFSpare::Listen(FConsoleCommandDelegate::CreateWeakLambda(this, [this, Was = FFFSpare::Now()]() mutable
	{
		if (const FFFSpare Now = FFFSpare::Now(); Now != Was)
		{
			Was = Now;
			Spare();
		}
	}));
	FFReady::Wait(this, 1);
}

void AFFLand::AddMapFloors()
{
	FString Map;
	TArray<uint8> Bytes;
	FFBlocksFile::All All;
	if (!FParse::Value(FCommandLine::Get(), TEXT("FFMap="), Map))
	{
		return;
	}
	const FString Path = FPaths::ChangeExtension(Map, TEXT("ffblocks"));
	if (!FPaths::FileExists(Path) || !FFileHelper::LoadFileToArray(Bytes, *Path) || !FFBlocksFile::Read(Bytes.GetData(), size_t(Bytes.Num()), All))
	{
		return;
	}
	// Numbers of their own, which no built thing has.
	uint32 Number = 0x80000000u;
	for (const FFBlocksFile::Block& One : All.Blocks)
	{
		const std::string& Kind = All.Kinds[One.Kind];
		const bool Roof = Kind == "roof" && One.High.X - One.Low.X >= 4000 && One.High.Z - One.Low.Z >= 4000;
		if (!Roof && Kind != "floor" && Kind != "stairs")
		{
			continue;
		}
		// In mm: x to the east, z to the north. Under a large roof nothing grows, however high it is.
		const FFloor Floor{FBox2D(FVector2D(One.Low.Z / 10.0, One.Low.X / 10.0), FVector2D(One.High.Z / 10.0, One.High.X / 10.0)).ExpandBy(FloorEdge),
			Roof ? -1e9 : One.Low.Y / 10.0, {}};
		const uint32 Entity = Number++;
		Floors.Add(Entity, Floor);
		const FBox2D Wide = Floor.Area.ExpandBy(FeetWide);
		for (int32 X = FMath::FloorToInt32(Wide.Min.X / FloorSquare); X <= FMath::FloorToInt32(Wide.Max.X / FloorSquare); ++X)
		{
			for (int32 Y = FMath::FloorToInt32(Wide.Min.Y / FloorSquare); Y <= FMath::FloorToInt32(Wide.Max.Y / FloorSquare); ++Y)
			{
				FloorsIn.FindOrAdd(FIntPoint(X, Y)).Add(Entity);
			}
		}
	}
}

void AFFLand::TellSeason(float Seconds)
{
	const FfWeather* Weather = Link ? Link->Weather() : nullptr;
	if (Weather)
	{
		const double To = Weather->river * (FFPlace::Scale() > 1.0 ? RiseSmall : RiseLarge);
		const double Was = Rise;
		Rise = FMath::FInterpConstantTo(Rise, To, double(Seconds), RiseSpeed);
		if (Rise != Was)
		{
			for (TMap<FIntPoint, FTile>* Map : {&Drawn, &Distant})
			{
				for (auto& [At, Tile] : *Map)
				{
					if (UStaticMeshComponent* Pool = Tile.Water.Get())
					{
						FVector Place = Pool->GetRelativeLocation();
						Place.Z = Rise;
						Pool->SetRelativeLocation(Place);
					}
				}
			}
		}
	}
	if (Year && Weather)
	{
		UKismetMaterialLibrary::SetScalarParameterValue(this, Year, TEXT("Dry"), Weather->dry);
		UKismetMaterialLibrary::SetScalarParameterValue(this, Year, TEXT("Turned"), Weather->turned);
		UKismetMaterialLibrary::SetScalarParameterValue(this, Year, TEXT("Snow"), Weather->snow);
		UKismetMaterialLibrary::SetScalarParameterValue(this, Year, TEXT("Wet"), Weather->wet);
		UKismetMaterialLibrary::SetScalarParameterValue(this, Year, TEXT("Night"), Weather->night);
		UKismetMaterialLibrary::SetScalarParameterValue(this, Year, TEXT("Rain"), Weather->rain);
		// Gusts travel with the wind. How far they have come is added up, or they would jump whenever the wind changes.
		const float To = FMath::DegreesToRadians(Weather->wind_to);
		const FVector2D Way(FMath::Cos(To), FMath::Sin(To));
		Gusts += Way * double((Breeze + Storm * Weather->wind) * Seconds);
		Gusts = FVector2D(FMath::Fmod(Gusts.X, GustsRound), FMath::Fmod(Gusts.Y, GustsRound));
		const double Strong = Calm + (1.0 - Calm) * Weather->wind;
		UKismetMaterialLibrary::SetVectorParameterValue(this, Year, TEXT("Blow"), FLinearColor(float(Way.X * Strong), float(Way.Y * Strong), float(Gusts.X), float(Gusts.Y)));
	}
}

float AFFLand::LeavesOver(const FVector& Eyes)
{
	const double North = (Eyes.X - Corner) / 100.0, East = (Eyes.Y - Corner) / 100.0;
	float Sum = 0.f;
	for (int32 Row = FMath::FloorToInt32((North - LeavesWide) / FF_TILE); Row <= FMath::FloorToInt32((North + LeavesWide) / FF_TILE); ++Row)
	{
		for (int32 Column = FMath::FloorToInt32((East - LeavesWide) / FF_TILE); Column <= FMath::FloorToInt32((East + LeavesWide) / FF_TILE); ++Column)
		{
			if (const FRaw* Raw = Read(FIntPoint(Column, Row)))
			{
				for (const FFCover::Tree& Tree : Raw->Trees)
				{
					const double Away = FMath::Sqrt(FMath::Square(Tree.North + double(Row) * FF_TILE - North) + FMath::Square(Tree.East + double(Column) * FF_TILE - East));
					Sum += float(FMath::Max(0.0, 1.0 - Away / LeavesWide)) * Tree.Dark;
				}
			}
		}
	}
	return FMath::Clamp(Sum / LeavesFull, 0.f, 1.f);
}

void AFFLand::EndPlay(const EEndPlayReason::Type Reason)
{
	FFReady::Wait(this, 0);
	IConsoleManager::Get().UnregisterConsoleVariableSink_Handle(Settings);
	if (Link)
	{
		Link->OnFrame.Remove(Listening);
	}
	Super::EndPlay(Reason);
}

#ifdef FF_TILE

static_assert(FFCover::Points == FF_HEIGHTS && FFCover::Waters == FF_WATERS && FFTileShape::Points == FF_HEIGHTS && FFTileShape::Waters == FF_WATERS && FFTileShape::Cell * (FFTileShape::Points - 1) == FF_TILE * 100.f);

bool AFFLand::Find()
{
	if (Tiles)
	{
		return true;
	}
	const FfLand* Land = Link->Library().land(Link->Client());
	if (!Land || !Land->tiles)
	{
		return false;
	}
	Tiles = int32(Land->tiles);
	Corner = Land->corner * 100.0;
	for (int32 I = FMath::DivideAndRoundUp(Tiles, FFTileShape::Block), One = I * I - 1; One >= 0; --One)
	{
		DistantTodo.Emplace(One % I, One / I);
	}
	// The expedition packs each have just the great wood region (the fifth share).
	static constexpr uint8 GreatWood[4] = {};
	const bool Away = Link->Frame() && Link->Frame()->destination;
	Where.Bytes = Away ? GreatWood : Regions.GetData();
	Where.Side = Away ? 1 : FMath::FloorToInt32(FMath::Sqrt(Regions.Num() / 4.f));
	Where.Corner = Land->corner;
	Where.Step = Where.Side ? double(FF_TILE) * Tiles / Where.Side : 1.0;
	for (size_t i = 0; i < Land->thing_kind_count; ++i)
	{
		const FName Sort(UTF8_TO_TCHAR(Land->thing_kinds[i].id));
		Sorts.Add(Sort);
		Bushes.Add(FFGrowth::PickedOf(Land->thing_kinds[i].id));
		HasBushes |= Bushes.Last() >= 0;
		if (Bushes.Last() < 0 && !Looks->Things.Contains(Sort))
		{
			UE_LOG(LogFFLand, Error, TEXT("No shape for %s."), *Sort.ToString());
		}
	}
	const FfCatalogue* All = Link->Library().catalogue(Link->Client());
	for (size_t i = 0; All && i < Land->ore_count; ++i)
	{
		AddOre(*All, Land->ores[i]);
	}
	return true;
}

void AFFLand::AddOre(const FfCatalogue& All, const FfOre& Ore)
{
	const bool Listed = Ore.resource >= 0 && size_t(Ore.resource) < All.resource_count;
	if (const FFOre::Look* Look = Listed ? FFOre::LookOf(All.resources[Ore.resource].key) : nullptr)
	{
		const FFPlace::Cm At = FFPlace::FromMillimetres(Ore.pos.x, Ore.pos.y, Ore.pos.z);
		Ores.Add({(At.X - Corner) / 100.0, (At.Y - Corner) / 100.0, Look, uint32(Ore.number), Ore.purity});
	}
}

void AFFLand::ShowLodes(const FfCatalogue& All)
{
	const int32 Count = int32(Link->Library().lodes(Link->Client(), nullptr, 0));
	if (Count == Lodes.Num())
	{
		return;
	}
	TArray<FfOre> Found;
	Found.SetNumZeroed(Count);
	Link->Library().lodes(Link->Client(), Found.GetData(), size_t(Count));
	for (const FfOre& One : Found)
	{
		bool bShown = false;
		Lodes.Add(uint32(One.number), &bShown);
		if (!bShown)
		{
			AddOre(All, One);
			// Their rocks may lie in a square that is up already.
			OrderedFor = FIntPoint(MIN_int32, MIN_int32);
		}
	}
}

void AFFLand::Tick(float Seconds)
{
	Super::Tick(Seconds);
	TellSeason(Seconds);
	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	if (!Player || !Find())
	{
		return;
	}
	FVector Eyes;
	FRotator Way;
	Player->GetPlayerViewPoint(Eyes, Way);
	// Unreal's X is north: rows.
	const double Wide = FF_TILE * 100.0;
	const FIntPoint Middle(FMath::FloorToInt32((Eyes.Y - Corner) / Wide), FMath::FloorToInt32((Eyes.X - Corner) / Wide));
	if (Middle != Around)
	{
		Plan(Middle);
	}
	const bool bElsewhere = FVector::Dist(Eyes, LeavesAt) > LeavesLeap * 100.0;
	LeavesAt = Eyes;
	LeavesIn -= Seconds;
	if (bElsewhere || LeavesIn <= 0.f)
	{
		LeavesIn = LeavesEvery;
		Link->bElsewhere |= bElsewhere;
		Link->Leaves = LeavesOver(Eyes);
	}
	const double Until = FPlatformTime::Seconds() + (Opening ? OpeningBudget : Budget);
	const auto InTime = [Until] { return FPlatformTime::Seconds() < Until; };
	// The nearest tiles, whatever they cost where the feet are; then what grows; then the trees; then the rest.
	const auto Lay = [this, &InTime](int32 Within)
	{
		while (Todo.Num())
		{
			const auto [At, Step] = Todo.Last();
			const int32 Away = FMath::Max(FMath::Abs(At.X - Around.X), FMath::Abs(At.Y - Around.Y));
			if (Away > Within || (Away > 1 && !InTime()))
			{
				return Away > Within;
			}
			Todo.Pop(EAllowShrinking::No);
			Draw(At, Step);
		}
		return true;
	};
	const bool Done = Lay(NearTiles);
	ReadTracks(Seconds);
	PaintTrodden(Eyes, Seconds);
	LayDown(Seconds);
	while (Done && InTime() && Grow(Eyes))
	{
	}
	while (Done && InTime() && Plant(Eyes, NearTrees))
	{
	}
	if (Done && InTime())
	{
		while (InTime() && DrawFar())
		{
		}
		if (Opening && DistantTodo.IsEmpty())
		{
			Opening = false;
			UE_LOG(LogFFLand, Display, TEXT("All that is near stands."));
		}
		Lay(MAX_int32);
		while (InTime() && Plant(Eyes, MAX_dbl))
		{
		}
	}
	const auto Height = [this](const FVector& Place) -> TOptional<double>
	{
		const TOptional<float> Up = HeightAt((Place.X - Corner) / 100.0, (Place.Y - Corner) / 100.0);
		return Up ? TOptional<double>(*Up) : TOptional<double>();
	};
	if (!Opening)
	{
		Felled.Tick(*this, *Link, *Looks, Eyes, Height, Seconds);
		for (const FIntPoint& Foot : Felled.Changed)
		{
			// A bush that was picked or bears again is drawn anew with its square, if that is up.
			const double Side = FFGrowth::Square[FFGrowth::Bands - 1] * 100.0;
			const FIntVector At(FMath::FloorToInt32((Foot.X - Corner) / Side), FMath::FloorToInt32((Foot.Y - Corner) / Side), FFGrowth::Bands - 1);
			if (!HasBushes || !Grown.Contains(At))
			{
				continue;
			}
			const int32 Every = FMath::RoundToInt32(FFGrowth::TileSide / FFGrowth::Square[FFGrowth::Bands - 1]);
			const FRaw* Raw = Read(FIntPoint(At.X / Every, At.Y / Every));
			if (Raw && Raw->Bushes.ContainsByPredicate([&Foot](const FRaw::FBush& One) { return One.Foot == Foot; }))
			{
				Stale.Add(At);
			}
		}
		Rocks.Tick(*this, *Link, *Looks, Seconds);
		for (const FBox2D& Square : Fire.Tick(*this, *Link, Soil, Height, Seconds))
		{
			for (const auto& [At, Parts] : Grown)
			{
				if (Square.Intersect(GrownOn(At)))
				{
					Stale.Add(At);
				}
			}
		}
	}
	FFReady::Wait(this, Opening ? 1 : 0);
}

void AFFLand::Clear()
{
	TInlineComponentArray<UStaticMeshComponent*> Parts(this);
	for (UStaticMeshComponent* Part : Parts)
	{
		Part->DestroyComponent();
	}
	Tiles = NextTile = NextOre = 0;
	Around = OrderedFor = FIntPoint(MIN_int32, MIN_int32);
	Drawn.Empty();
	Distant.Empty();
	DistantTodo.Empty();
	DistantGround = DistantWater = {};
	DistantTiles = 0;
	Floods.Empty();
	Known.Empty();
	Near.Empty();
	Grown.Empty();
	Felled.Clear();
	Rocks.Clear();
	Fire.Clear();
	Stale.Empty();
	Groups.Empty();
	Order.Empty();
	Todo.Empty();
	Sorts.Empty();
	Bushes.Empty();
	HasBushes = false;
	Ores.Empty();
	Lodes.Empty();
	Floors.Empty();
	FloorsIn.Empty();
	Tracks.Empty();
	TracksIn = 0.f;
	AddMapFloors();
	Opening = true;
}

void AFFLand::ShowFloods()
{
	FfPos Corners[16];
	const int32 Count = int32(Link->Library().floods(Link->Client(), Corners, UE_ARRAY_COUNT(Corners)));
	for (int32 i = 0; Looks && i < Count; ++i)
	{
		if (!Floods.IsValidIndex(i))
		{
			UStaticMeshComponent* Pool = NewObject<UStaticMeshComponent>(this);
			Pool->SetMobility(EComponentMobility::Movable);
			Pool->bAffectDistanceFieldLighting = false;
			Pool->SetStaticMesh(LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Plane.Plane")));
			Pool->SetMaterial(0, WaterLook());
			Pool->SetCollisionEnabled(ECollisionEnabled::NoCollision);
			Pool->SetCastShadow(false);
			Pool->SetupAttachment(RootComponent);
			Pool->RegisterComponent();
			Floods.Add(Pool);
		}
		UStaticMeshComponent* Pool = Floods[i].Get();
		if (!Pool)
		{
			continue;
		}
		// Unreal's X is north, and the plane is 1 m wide.
		const FFPlace::Cm Low = FFPlace::FromMillimetres(Corners[2 * i].x, Corners[2 * i].y, Corners[2 * i].z);
		const FFPlace::Cm High = FFPlace::FromMillimetres(Corners[2 * i + 1].x, Corners[2 * i + 1].y, Corners[2 * i + 1].z);
		const FVector Middle((Low.X + High.X) / 2.0, (Low.Y + High.Y) / 2.0, Low.Z);
		Pool->SetWorldLocationAndRotation(Middle, FRotator::ZeroRotator);
		Pool->SetWorldScale3D(FVector((High.X - Low.X) / 100.0, (High.Y - Low.Y) / 100.0, 1.0));
	}
}

void AFFLand::OnFrame(const FfFrame& Frame)
{
	if (Frame.land != Stood)
	{
		Stood = Frame.land;
		Clear();
	}
	ShowFloods();
	const FfCatalogue* All = Link->Library().catalogue(Link->Client());
	if (Tiles && All)
	{
		ShowLodes(*All);
	}
	const auto Each = [](const FBox2D& Area, auto&& Do)
	{
		for (int32 X = FMath::FloorToInt32(Area.Min.X / FloorSquare); X <= FMath::FloorToInt32(Area.Max.X / FloorSquare); ++X)
		{
			for (int32 Y = FMath::FloorToInt32(Area.Min.Y / FloorSquare); Y <= FMath::FloorToInt32(Area.Max.Y / FloorSquare); ++Y)
			{
				Do(FIntPoint(X, Y));
			}
		}
	};
	for (size_t i = 0; i < Frame.gone_count; ++i)
	{
		FFloor Floor;
		if (Floors.RemoveAndCopyValue(Frame.gone[i], Floor))
		{
			Each(Floor.Area.ExpandBy(FeetWide), [this, Entity = Frame.gone[i]](FIntPoint At)
			{
				if (TArray<uint32>* Here = FloorsIn.Find(At))
				{
					Here->RemoveSwap(Entity);
				}
			});
			Regrow(Floor.Area.ExpandBy(FeetWide));
			FeetOld = true;
		}
	}
	const auto Stand = [this, &Each](uint32 Entity, FFloor&& Floor)
	{
		const FBox2D Wide = Floor.Area.ExpandBy(FeetWide);
		Floors.Add(Entity, MoveTemp(Floor));
		Each(Wide, [this, Entity](FIntPoint At) { FloorsIn.FindOrAdd(At).AddUnique(Entity); });
		Regrow(Wide);
		FeetOld = true;
	};
	for (size_t i = 0; All && i < Frame.built_count; ++i)
	{
		const FfBuilt& One = Frame.built[i];
		if (One.point_count)
		{
			FFloor Floor{FBox2D(ForceInit), 0.0, {}};
			for (size_t k = 0; k < One.point_count; ++k)
			{
				const FFPlace::Cm Point = FFPlace::FromMillimetres(One.points[k].x, One.points[k].y, One.points[k].z);
				Floor.Way.Emplace(Point.X, Point.Y, Point.Z);
				Floor.Area += FVector2D(Floor.Way.Last());
			}
			Stand(One.entity, MoveTemp(Floor));
			continue;
		}
		for (size_t k = 0; k < All->buildable_count; ++k)
		{
			const FfBuildable& What = All->buildables[k];
			if (What.list != One.list || What.id != One.id)
			{
				continue;
			}
			// In mm: x to the east, z to the north.
			const FVector2D Half = One.turn % 2 ? FVector2D(What.extent.x, What.extent.z) : FVector2D(What.extent.z, What.extent.x);
			const FFPlace::Cm At = FFPlace::FromMillimetres(One.pos.x, One.pos.y, One.pos.z);
			const FVector2D Middle(At.X, At.Y), Reach = Half / 20.0 * FFPlace::Built() + FloorEdge * FFPlace::Built();
			Stand(One.entity, {FBox2D(Middle - Reach, Middle + Reach), At.Z, {}});
			break;
		}
	}
}

FBox2D AFFLand::GrownOn(const FIntVector& At) const
{
	const double Side = FFGrowth::Square[At.Z] * 100.0;
	const FVector2D Low(Corner + At.Y * Side, Corner + At.X * Side);
	return FBox2D(Low, Low + FVector2D(Side, Side));
}

void AFFLand::Regrow(const FBox2D& Floor)
{
	for (const auto& [At, Parts] : Grown)
	{
		if (Floor.Intersect(GrownOn(At)))
		{
			Stale.Add(At);
		}
	}
}

float AFFLand::FFloor::Trodden(const FVector& Foot) const
{
	const FVector2D Flat(Foot);
	if (Way.IsEmpty())
	{
		if (Low >= Foot.Z + FloorHigh)
		{
			return 0.f;
		}
		const double Away = FMath::Sqrt(Area.ComputeSquaredDistanceToPoint(Flat));
		const double Wide = FMath::Min(FeetWide, (FFPlace::Scale() > 1.0 ? FeetSmall : FeetLeast) + FeetShare * Area.GetSize().GetMax());
		return Away <= 0.0 ? 1.f : FMath::Clamp(FeetFalls * float(1.0 - Away / Wide), 0.f, FeetFull);
	}
	const auto Worn = [](double Away) { return float(1.0 - FMath::Clamp(Away / WayFeet, 0.0, 1.0)); };
	float Most = 0.f;
	for (int32 i = 1; i < Way.Num(); ++i)
	{
		const FVector2D From(Way[i - 1]), Along = FVector2D(Way[i]) - From;
		const double Long = Along.SizeSquared(), Part = Long > 0.0 ? FMath::Clamp((Flat - From).Dot(Along) / Long, 0.0, 1.0) : 0.0;
		if (FMath::Lerp(Way[i - 1].Z, Way[i].Z, Part) < Foot.Z + FloorHigh)
		{
			Most = FMath::Max(Most, WayWorn * Worn(FVector2D::Distance(Flat, From + Along * Part) - WayWide));
		}
	}
	return Most;
}

void AFFLand::ReadTracks(float Seconds)
{
	TracksIn -= Seconds;
	if (TracksIn > 0.f || !Link || !Link->Client() || !Link->Library().tracks)
	{
		return;
	}
	TracksIn = TrackEvery;
	TArray<FfTrack> List;
	List.SetNumUninitialized(512);
	size_t Count = Link->Library().tracks(Link->Client(), List.GetData(), List.Num());
	if (Count > size_t(List.Num()))
	{
		List.SetNumUninitialized(int32(Count));
		Count = FMath::Min(Count, Link->Library().tracks(Link->Client(), List.GetData(), List.Num()));
	}
	TMap<FIntPoint, float> Now;
	for (size_t i = 0; i < Count; ++i)
	{
		const FFPlace::Cm At = FFPlace::FromMillimetres(List[i].at.x, List[i].at.y, List[i].at.z);
		Now.Add(FIntPoint(FMath::FloorToInt32(At.X / TrackWide), FMath::FloorToInt32(At.Y / TrackWide)), List[i].wear);
	}
	// Grass is laid anew only where a patch came or went; one that only grew deeper just darkens.
	const auto Square = [](FIntPoint At) { return FBox2D(FVector2D(At) * TrackWide, FVector2D(At + FIntPoint(1, 1)) * TrackWide); };
	bool Changed = false;
	for (const auto& [At, Wear] : Now)
	{
		const float* Was = Tracks.Find(At);
		if (!Was)
		{
			Regrow(Square(At));
		}
		Changed = Changed || !Was || FMath::Abs(*Was - Wear) > .05f;
	}
	for (const auto& [At, Wear] : Tracks)
	{
		if (!Now.Contains(At))
		{
			Regrow(Square(At));
			Changed = true;
		}
	}
	if (Changed)
	{
		Tracks = MoveTemp(Now);
		FeetOld = true;
	}
}

float AFFLand::Trodden(const FVector& Foot) const
{
	const float* Worn = Tracks.Find(FIntPoint(FMath::FloorToInt32(Foot.X / TrackWide), FMath::FloorToInt32(Foot.Y / TrackWide)));
	float Most = Worn ? WayWorn * *Worn : 0.f;
	if (const TArray<uint32>* Here = FloorsIn.Find(FIntPoint(FMath::FloorToInt32(Foot.X / FloorSquare), FMath::FloorToInt32(Foot.Y / FloorSquare))))
	{
		for (const uint32 Entity : *Here)
		{
			Most = FMath::Max(Most, Floors[Entity].Trodden(Foot));
		}
	}
	return Most;
}

void AFFLand::PaintTrodden(const FVector& Eyes, float Seconds)
{
	FeetIn -= Seconds;
	const FVector2D Here(Eyes);
	if (!Soil || !Feet)
	{
		return;
	}
	if (FeetNew.IsEmpty())
	{
		if (FeetIn > 0.f || (!FeetOld && FVector2D::Distance(Here, FeetAt) < FeetMoved))
		{
			return;
		}
		FeetIn = FeetEvery;
		FeetOld = false;
		FeetAt = Here;
		FeetNew.SetNumZeroed(FeetPoints * FeetPoints);
		Floors.GetKeys(FeetTodo);
		// The tracks first, all at once: there are few of them near.
		const FIntPoint Low(FMath::FloorToInt32(FeetAt.X / FeetPoint) - FeetPoints / 2, FMath::FloorToInt32(FeetAt.Y / FeetPoint) - FeetPoints / 2);
		for (const auto& [At, Wear] : Tracks)
		{
			const FIntPoint From(FMath::FloorToInt32(At.X * TrackWide / FeetPoint), FMath::FloorToInt32(At.Y * TrackWide / FeetPoint));
			const int32 Across = FMath::RoundToInt32(TrackWide / FeetPoint);
			for (int32 X = From.X; X < From.X + Across; ++X)
			{
				for (int32 Y = From.Y; Y < From.Y + Across; ++Y)
				{
					if (X >= Low.X && X < Low.X + FeetPoints && Y >= Low.Y && Y < Low.Y + FeetPoints)
					{
						FeetNew[(X & (FeetPoints - 1)) * FeetPoints + (Y & (FeetPoints - 1))] = uint8(WayWorn * Wear * 255.f);
					}
				}
			}
		}
	}
	const FIntPoint First(FMath::FloorToInt32(FeetAt.X / FeetPoint) - FeetPoints / 2, FMath::FloorToInt32(FeetAt.Y / FeetPoint) - FeetPoints / 2);
	const FBox2D All(FVector2D(First) * FeetPoint, FVector2D(First + FIntPoint(FeetPoints, FeetPoints)) * FeetPoint);
	const double Until = FPlatformTime::Seconds() + FeetBudget;
	while (FeetTodo.Num())
	{
		// Of a large factory a part in every frame. What has gone since is left out; it asked for a new picture.
		const FFloor* Floor = Floors.Find(FeetTodo.Pop(EAllowShrinking::No));
		if (!Floor)
		{
			continue;
		}
		const FBox2D Wide = Floor->Area.ExpandBy(FeetWide);
		if (!Wide.Intersect(All))
		{
			continue;
		}
		const int32 South = FMath::Max(FMath::FloorToInt32(Wide.Min.X / FeetPoint), First.X), North = FMath::Min(FMath::FloorToInt32(Wide.Max.X / FeetPoint), First.X + FeetPoints - 1);
		const int32 West = FMath::Max(FMath::FloorToInt32(Wide.Min.Y / FeetPoint), First.Y), East = FMath::Min(FMath::FloorToInt32(Wide.Max.Y / FeetPoint), First.Y + FeetPoints - 1);
		for (int32 X = South; X <= North; ++X)
		{
			for (int32 Y = West; Y <= East; ++Y)
			{
				const FVector2D Foot((X + .5) * FeetPoint, (Y + .5) * FeetPoint);
				uint8& Point = FeetNew[(X & (FeetPoints - 1)) * FeetPoints + (Y & (FeetPoints - 1))];
				// First as if the ground were high enough: looking up its height costs more.
				const float Much = Floor->Trodden(FVector(Foot, 1e9));
				if (Much * 255.f <= Point)
				{
					continue;
				}
				if (const TOptional<float> Up = HeightAt((Foot.X - Corner) / 100.0, (Foot.Y - Corner) / 100.0))
				{
					Point = FMath::Max(Point, uint8(Floor->Trodden(FVector(Foot, *Up * 100.0)) * 255.f));
				}
			}
		}
		if (FPlatformTime::Seconds() >= Until)
		{
			break;
		}
	}
	if (FeetTodo.Num())
	{
		return;
	}
	uint8* Points = static_cast<uint8*>(FMemory::Malloc(FeetNew.Num()));
	FMemory::Memcpy(Points, FeetNew.GetData(), FeetNew.Num());
	FeetNew.Reset();
	FUpdateTextureRegion2D* Whole = new FUpdateTextureRegion2D(0, 0, 0, 0, FeetPoints, FeetPoints);
	Feet->UpdateTextureRegions(0, 1, Whole, FeetPoints, 1, Points, [](uint8* Data, const FUpdateTextureRegion2D* Regions)
	{
		FMemory::Free(Data);
		delete Regions;
	});
	Soil->SetScalarParameterValue(TEXT("Trodden"), 1.f);
}

void AFFLand::LayDown(float Seconds)
{
	// Whoever holds something to build says so anew in every frame.
	FBox Wish = Link->Site;
	Link->Site.Init();
	if (Wish.IsValid)
	{
		// What is planned high above the ground leaves the grass alone.
		const FVector Middle = Wish.GetCenter();
		const TOptional<float> Up = HeightAt((Middle.X - Corner) / 100.0, (Middle.Y - Corner) / 100.0);
		Wish.IsValid = Up && Wish.Min.Z < *Up * 100.0 + FloorHigh;
	}
	SiteIn = Wish.IsValid ? SiteStays : SiteIn - Seconds;
	if (SiteIn <= 0.f && !SiteLies)
	{
		return;
	}
	if (Wish.IsValid)
	{
		const FBox2D To(FVector2D(Wish.Min), FVector2D(Wish.Max));
		// It glides along beside the last place, and is at once at one far away.
		const bool Glides = SiteLies && FVector2D::Distance(SiteAt.GetCenter(), To.GetCenter()) < 1000.0;
		SiteAt.Min = Glides ? FMath::Vector2DInterpTo(SiteAt.Min, To.Min, Seconds, SiteGlides) : To.Min;
		SiteAt.Max = Glides ? FMath::Vector2DInterpTo(SiteAt.Max, To.Max, Seconds, SiteGlides) : To.Max;
	}
	SiteLies = SiteIn > 0.f;
	if (Year)
	{
		// The other way round there is no such place: see Site in breeze.py.
		UKismetMaterialLibrary::SetVectorParameterValue(this, Year, TEXT("Site"), SiteLies
			? FLinearColor(float(SiteAt.Min.X), float(SiteAt.Min.Y), float(SiteAt.Max.X), float(SiteAt.Max.Y)) : FLinearColor(1e7f, 1e7f, -1e7f, -1e7f));
	}
}

void AFFLand::Plan(FIntPoint Middle)
{
	Around = Middle;
	const auto Away = [Middle](FIntPoint At) { return FMath::Max(FMath::Abs(At.X - Middle.X), FMath::Abs(At.Y - Middle.Y)); };
	const auto SquareAway = [Middle](FIntPoint At) { return FMath::Max(FFTileShape::SquareAway(At.X, Middle.X), FFTileShape::SquareAway(At.Y, Middle.Y)); };
	TArray<FIntPoint> Gone;
	for (const auto& [At, Tile] : Drawn)
	{
		// One tile more than is drawn anew, so that walking to and fro over a border costs nothing.
		if (SquareAway(At) > FFTileShape::Reach + 1)
		{
			Gone.Add(At);
		}
	}
	for (const FIntPoint At : Gone)
	{
		Forget(At);
	}
	for (auto One = Near.CreateIterator(); One; ++One)
	{
		if (Away(One.Key()) > 1)
		{
			One.RemoveCurrent();
		}
	}
	Todo.Reset();
	// Whole squares of the far land, or there would be gaps between it and the tiles.
	constexpr int32 Reach = FFTileShape::Reach + FFTileShape::Block - 1;
	for (int32 Row = FMath::Max(Middle.Y - Reach, 0); Row <= FMath::Min(Middle.Y + Reach, Tiles - 1); ++Row)
	{
		for (int32 Column = FMath::Max(Middle.X - Reach, 0); Column <= FMath::Min(Middle.X + Reach, Tiles - 1); ++Column)
		{
			const FIntPoint At(Column, Row);
			if (SquareAway(At) > FFTileShape::Reach)
			{
				continue;
			}
			const int32 Step = FFTileShape::StepAt(Away(At));
			const FTile* Tile = Drawn.Find(At);
			// What is finer than it has to be may stay until it is one tile further off.
			if (!Tile || Tile->Step > Step || Tile->Step < FFTileShape::StepAt(FMath::Max(Away(At) - 1, 0)))
			{
				Todo.Emplace(At, Step);
			}
		}
	}
	Todo.Sort([&Away](const TPair<FIntPoint, int32>& A, const TPair<FIntPoint, int32>& B) { return Away(A.Key) > Away(B.Key); });
}

const AFFLand::FRaw* AFFLand::Read(FIntPoint At)
{
	if (const FRaw* Found = Known.Find(At))
	{
		return Found;
	}
	if (At.X < 0 || At.Y < 0 || At.X >= Tiles || At.Y >= Tiles)
	{
		return nullptr;
	}
	const FfTile* Tile = Link->Library().tile(Link->Client(), uint32(At.X), uint32(At.Y));
	if (!Tile)
	{
		return nullptr;
	}
	if (Known.Num() >= Kept)
	{
		Known.Reset();
	}
	FRaw& Raw = Known.Add(At);
	Raw.Heights.Append(Tile->heights, FF_HEIGHTS * FF_HEIGHTS);
	Raw.Kinds.Append(Tile->ground, FF_HEIGHTS * FF_HEIGHTS);
	Raw.Water.Append(Tile->water, FF_WATERS * FF_WATERS);
	for (size_t k = 0; k < Tile->thing_count; ++k)
	{
		const FfThing& Thing = Tile->things[k];
		if (Bushes.IsValidIndex(Thing.kind) && Bushes[Thing.kind] >= 0)
		{
			Raw.Bushes.Add({Bushes[Thing.kind], float(Thing.z - Corner / 100.0 - double(At.Y) * FF_TILE), float(Thing.x - Corner / 100.0 - double(At.X) * FF_TILE),
				Thing.turn, Thing.scale, FIntPoint(FMath::RoundToInt32(Thing.x * 100.0), FMath::RoundToInt32(Thing.z * 100.0))});
			continue;
		}
		const FFFLandLook* Look = Sorts.IsValidIndex(Thing.kind) ? Looks->Things.Find(Sorts[Thing.kind]) : nullptr;
		if (Look && (Look->Follows == 1 || Look->Follows == 2))
		{
			Raw.Trees.Add({float(Thing.z - Corner / 100.0 - double(At.Y) * FF_TILE), float(Thing.x - Corner / 100.0 - double(At.X) * FF_TILE), Look->Follows == 2 ? 1.f : .8f});
		}
	}
	return &Raw;
}

TSharedPtr<AFFLand::FWhole> AFFLand::Whole(FIntPoint At, int32 Every)
{
	constexpr int32 N = FF_HEIGHTS, W = FFCover::Wide, M = FF_WATERS, V = FFCover::WideWaters;
	if (const TSharedPtr<FWhole>* Found = Near.Find(At))
	{
		return *Found;
	}
	const FRaw* Own = Read(At);
	if (!Own)
	{
		return nullptr;
	}
	TSharedPtr<FWhole> Out = MakeShared<FWhole>();
	Out->Kinds.SetNumZeroed(W * W);
	Out->Heights.SetNumZeroed(W * W);
	Out->Levels.SetNumZeroed(V * V);
	TArray<FFCover::Tree> Trees;
	for (const FOre& Ore : Ores)
	{
		const float North = float(Ore.North - double(At.Y) * FF_TILE), East = float(Ore.East - double(At.X) * FF_TILE);
		if (FMath::Max(FMath::Abs(North - FF_TILE / 2), FMath::Abs(East - FF_TILE / 2)) < FF_TILE / 2 + FFOre::Reach)
		{
			Out->Lodes.Add({North, East, Ore.Look->Ground});
		}
	}
	// First the tile itself, then the row that each neighbour adds. At the edge of the map the last one goes on.
	const auto Fill = [](auto& To, const auto& From, int32 Points, FIntPoint Side, FIntPoint Shift)
	{
		const int32 Broad = Points + 2;
		const auto Range = [Points](int32 Beside) { return Beside < 0 ? FIntPoint(-1, 0) : Beside > 0 ? FIntPoint(Points, Points + 1) : FIntPoint(0, Points); };
		const FIntPoint Rows = Range(Side.Y), Columns = Range(Side.X);
		for (int32 R = Rows.X; R < Rows.Y; ++R)
		{
			for (int32 C = Columns.X; C < Columns.Y; ++C)
			{
				// The neighbour's first row is this one's last.
				const int32 Row = R - Shift.Y * (Points - 1), Column = C - Shift.X * (Points - 1);
				To[(R + 1) * Broad + C + 1] = From[FMath::Clamp(Row, 0, Points - 1) * Points + FMath::Clamp(Column, 0, Points - 1)];
			}
		}
	};
	for (int32 Y = -1; Y <= 1; ++Y)
	{
		for (int32 X = -1; X <= 1; ++X)
		{
			// Reading a tile may throw out all others that are kept, so each one is used at once.
			const FIntPoint Side(X, Y);
			const FRaw* One = Read(At + Side);
			const bool Beyond = !One;
			if (Beyond && !(One = Read(At)))
			{
				return nullptr;
			}
			Fill(Out->Heights, One->Heights, N, Side, Beyond ? FIntPoint(0, 0) : Side);
			Fill(Out->Kinds, One->Kinds, N, Side, Beyond ? FIntPoint(0, 0) : Side);
			Fill(Out->Levels, One->Water, M, Side, Beyond ? FIntPoint(0, 0) : Side);
			if (Beyond)
			{
				continue;
			}
			for (const FFCover::Tree& Tree : One->Trees)
			{
				const float North = Tree.North + Y * FF_TILE, East = Tree.East + X * FF_TILE;
				if (FMath::Max(FMath::Abs(North - FF_TILE / 2), FMath::Abs(East - FF_TILE / 2)) < FF_TILE / 2 + FFCover::Shed)
				{
					Trees.Add({North, East, Tree.Dark});
				}
			}
		}
	}
	FFCover::Tile& Table = Out->Table;
	Table.Heights = Out->Heights.GetData();
	Table.Kinds = Out->Kinds.GetData();
	Table.Levels = Out->Levels.GetData();
	Table.Dry = FF_DRY + 1.f;
	Table.Trees = Trees.GetData();
	Table.TreeCount = size_t(Trees.Num());
	Table.North = Corner / 100.0 + double(At.Y) * FF_TILE;
	Table.East = Corner / 100.0 + double(At.X) * FF_TILE;
	Table.Where = Where;
	Table.Lodes = Out->Lodes.GetData();
	Table.LodeCount = size_t(Out->Lodes.Num());
	Table.Bushes = HasBushes;
	Out->Cover = FFCover::Of(Table, Every);
	Table.Trees = nullptr;
	Table.TreeCount = 0;
	if (Every == 1 && FMath::Max(FMath::Abs(At.X - Around.X), FMath::Abs(At.Y - Around.Y)) <= 1)
	{
		Near.Add(At, Out);
	}
	return Out;
}

bool AFFLand::Grow(const FVector& Eyes)
{
	using namespace FFGrowth;
	const double North = (Eyes.X - Corner) / 100.0, East = (Eyes.Y - Corner) / 100.0;
	// Metres from the eyes to the nearest point of a square.
	const auto Away = [North, East](const FIntVector& One)
	{
		const double Side = Square[One.Z], N = One.Y * Side, E = One.X * Side;
		return FMath::Sqrt(FMath::Square(FMath::Max3(N - North, North - N - Side, 0.0)) + FMath::Square(FMath::Max3(E - East, East - E - Side, 0.0)));
	};
	for (auto One = Grown.CreateIterator(); One; ++One)
	{
		// A little further than they are put up, so that a step back costs nothing.
		if (Away(One.Key()) > ReachOf(One.Key().Z) + 8.0)
		{
			for (const TWeakObjectPtr<UInstancedStaticMeshComponent>& Part : One.Value())
			{
				if (Part.IsValid())
				{
					Part->DestroyComponent();
				}
			}
			One.RemoveCurrent();
			return true;
		}
	}
	FIntVector Next(0, 0, -1);
	double Best = MAX_dbl;
	for (int32 Band = 0; Band < Bands; ++Band)
	{
		const double Side = Square[Band], Far = ReachOf(Band);
		const int32 All = FMath::RoundToInt32(double(Tiles) * FF_TILE / Side);
		for (int32 Row = FMath::Max(0, FMath::FloorToInt32((North - Far) / Side)); Row <= FMath::Min(All - 1, FMath::FloorToInt32((North + Far) / Side)); ++Row)
		{
			for (int32 Column = FMath::Max(0, FMath::FloorToInt32((East - Far) / Side)); Column <= FMath::Min(All - 1, FMath::FloorToInt32((East + Far) / Side)); ++Column)
			{
				const FIntVector One(Column, Row, Band);
				const double Here = Away(One);
				if (Here < Far && Here < Best && !Grown.Contains(One))
				{
					Best = Here;
					Next = One;
				}
			}
		}
	}
	TArray<TWeakObjectPtr<UInstancedStaticMeshComponent>> Old;
	ON_SCOPE_EXIT
	{
		for (const TWeakObjectPtr<UInstancedStaticMeshComponent>& Part : Old)
		{
			if (Part.IsValid())
			{
				Part->DestroyComponent();
			}
		}
	};
	if (Next.Z < 0)
	{
		// Nothing is missing. What is out of date goes when the new stands, so that no square is empty for a moment.
		if (Stale.IsEmpty())
		{
			return false;
		}
		// The nearest first: there somebody waits for the grass to go from what was just built.
		for (const FIntVector& One : Stale)
		{
			if (const double Here = Away(One) + One.Z; Here < Best)
			{
				Best = Here;
				Next = One;
			}
		}
		if (!Grown.RemoveAndCopyValue(Next, Old))
		{
			Stale.Remove(Next);
			return true;
		}
	}
	Stale.Remove(Next);
	TArray<TWeakObjectPtr<UInstancedStaticMeshComponent>>& Parts = Grown.Add(Next);
	const int32 Every = FMath::RoundToInt32(TileSide / Square[Next.Z]);
	const FIntPoint At(Next.X / Every, Next.Y / Every);
	const TSharedPtr<FWhole> Tile = Whole(At);
	if (!Tile)
	{
		return true;
	}
	std::vector<Sprout> Sprouts;
	FFGrowth::Grow(Tile->Table, Tile->Cover.data(), Next.Z, Next.Y % Every, Next.X % Every, Sprouts);
	// The bushes of the map stand among the plants that are seen from farthest, and like them give way to what is built.
	const size_t Sown = Sprouts.size();
	std::vector<bool> Empty;
	if (const FRaw* Own = HasBushes && Next.Z == Bands - 1 ? Read(At) : nullptr)
	{
		const float Side = Square[Next.Z], South = Next.Y % Every * Side, West = Next.X % Every * Side;
		for (const FRaw::FBush& One : Own->Bushes)
		{
			if (One.North >= South && One.North < South + Side && One.East >= West && One.East < West + Side)
			{
				Sprouts.push_back(Planted(Tile->Table, Tile->Cover.data(), One.Plant, One.North, One.East, One.Turn, One.Size));
				Empty.push_back(Felled.IsDown(One.Foot));
			}
		}
	}
	const FVector Foot(Corner + double(At.Y) * FF_TILE * 100, Corner + double(At.X) * FF_TILE * 100, 0.0);
	const FFFSpare Less = FFFSpare::Now();
	static const TArray<int32> Trash = []
	{
		TArray<int32> Out;
		for (const char* Name : OnTrodden)
		{
			Out.Add(INDEX_NONE);
			for (int32 i = 0; i < int32(UE_ARRAY_COUNT(Plants)); ++i)
			{
				Out.Last() = FCStringAnsi::Strcmp(Plants[i].Name, Name) ? Out.Last() : i;
			}
		}
		return Out;
	}();
	uint32 Number = 0;
	TMap<UStaticMesh*, FFFCopies> Shapes;
	for (size_t i = 0; i < Sprouts.size(); ++i)
	{
		const Sprout& One = Sprouts[i];
		const bool Bush = i >= Sown;
		const FString Name = UTF8_TO_TCHAR(Plants[One.Plant].Name);
		// Berries, nuts and dry sticks show on a bush until someone has picked it.
		const FFFGrowthLook* Look = Bush && !Empty[i - Sown] ? Looks->Growth.Find(FName(Name + TEXT("_full"))) : nullptr;
		// Turf is made for an eye above it. Whoever is small walks between its blades.
		Look = Look || FFPlace::Scale() <= 1.0 ? Look : Looks->Growth.Find(FName(Name + TEXT("_small")));
		Look = Look ? Look : Looks->Growth.Find(FName(Name));
		UStaticMesh* Shape = Look && Look->Shapes.Num() ? Look->Shapes[One.Pick % Look->Shapes.Num()].Get() : nullptr;
		if (!Shape || (Plants[One.Plant].Clutter && !Less.Clutter) || (Look->Flies && Less.Wind <= 0.f))
		{
			continue;
		}
		const FVector Place = Foot + FVector(One.X, One.Y, One.Z);
		// A bush is there to be picked, on slower computers too.
		if (!Bush && !Less.Keeps(Number++))
		{
			continue;
		}
		const float Bare = Trodden(Place);
		// What grows is shorter and thinner the nearer it stands to a machine or a wall; beneath, nothing does. No straight edge.
		const uint32 Chance = Bare > 0.f ? FFCover::Mix(uint32(FMath::FloorToInt32(Place.X * 2.0)), uint32(FMath::FloorToInt32(Place.Y * 2.0))) : 0;
		const bool Grows = Plants[One.Plant].Tint == AsGrass || Plants[One.Plant].Tint == AsLeaf;
		if (Bare >= .999f || (Grows && !Bush && Bare * 1.5f > .15f + float(Chance % 1000) / 1000.f))
		{
			// Here and there lies a stone in its place, or what falls off when people work.
			const uint32 Which = Chance / 1000;
			const int32 Lying = Bare < .999f && Less.Clutter && Which % Fewer == 0 ? Trash[Which / Fewer % UE_ARRAY_COUNT(OnTrodden)] : -1;
			if (Lying < 0)
			{
				continue;
			}
			const FFGrowth::Plant& What = Plants[Lying];
			const FFFGrowthLook* Thing = Looks->Growth.Find(FName(UTF8_TO_TCHAR(What.Name)));
			UStaticMesh* Its = Thing && Thing->Shapes.Num() ? Thing->Shapes[One.Pick % Thing->Shapes.Num()].Get() : nullptr;
			if (!Its)
			{
				continue;
			}
			const float Size = FMath::Lerp(What.Small, What.Large, float(Chance % 97) / 96.f);
			FFFCopies& Copies = Shapes.FindOrAdd(Its);
			Copies.Reach = float(ReachOf(Next.Z) * 100.0);
			Copies.Shadow = Thing->Shadow && Less.Shadows;
			Copies.Places.Emplace(FRotator(One.Pitch, One.Yaw, One.Roll), Place - FVector(0.0, 0.0, What.Sunk * Size * 100.0), FVector(Size * Less.Size()));
			Copies.Tints.Add(TintOf(Where, What.Tint == AsRock ? RockColour : 0, (Place.X - Corner) / 100.0, (Place.Y - Corner) / 100.0));
			continue;
		}
		// Where the grass has burnt, single stalks are left at the ragged edge, and they come back one by one.
		const float Burnt = Grows ? Fire.Black(Place) : 0.f;
		if (Burnt > 0.f && !Bush && Burnt * 1.7f > .2f + float(FFCover::Mix(uint32(FMath::FloorToInt32(Place.X)), uint32(FMath::FloorToInt32(Place.Y))) % 1000) / 1000.f)
		{
			continue;
		}
		FFFCopies& Copies = Shapes.FindOrAdd(Shape);
		Copies.Reach = float(ReachOf(Next.Z) * 100.0);
		Copies.Shadow = Look->Shadow && Less.Shadows;
		// Animals fly as far as they are drawn, or they would drop to the ground.
		Copies.Leafy = Look->Sway > 0.f;
		Copies.Sway = Look->Sway * 100.f * (Look->Flies ? 1.f : Less.Wind);
		Copies.Places.Emplace(FRotator(One.Pitch, One.Yaw, One.Roll), Place, FVector(One.Size * (Bush ? 1.0 : Less.Size()) * (Grows ? (1.f - .45f * Bare) * (1.f - .55f * Burnt) : 1.f)));
		Copies.Tints.Emplace(One.Tint[0], One.Tint[1], One.Tint[2]);
	}
	for (const auto& [Shape, Copies] : Shapes)
	{
		Parts.Add(Copies.PutUp(this, Shape));
	}
	return true;
}

double AFFLand::ReachOf(int32 Band) const
{
	return FFGrowth::Reach[Band] * FFFSpare::Now().Reach;
}

UMaterialInterface* AFFLand::WaterLook() const
{
	return FFFSpare::Now().PlainWater && Looks->PlainWater ? Looks->PlainWater : Looks->Water;
}

void AFFLand::Spare()
{
	for (const auto& [At, Parts] : Grown)
	{
		for (const TWeakObjectPtr<UInstancedStaticMeshComponent>& Part : Parts)
		{
			if (Part.IsValid())
			{
				Part->DestroyComponent();
			}
		}
	}
	Grown.Reset();
	FFFCopies::SwitchShades(this, FFFSpare::Now().SimpleShades);
	for (const auto& [At, Tile] : Drawn)
	{
		if (UStaticMeshComponent* Pool = Tile.Water.Get())
		{
			Pool->SetMaterial(0, WaterLook());
		}
	}
	for (const TWeakObjectPtr<UStaticMeshComponent>& Pool : Floods)
	{
		if (Pool.IsValid())
		{
			Pool->SetMaterial(0, WaterLook());
		}
	}
	// Whoever measures or films waits until it has grown again.
	Opening = true;
	FFReady::Wait(this, 1);
}

void AFFLand::Draw(FIntPoint At, int32 Step)
{
	const int32 Sampled = Step == FFTileShape::FarStep ? FFTileShape::FarKnown : 1;
	const TSharedPtr<FWhole> What = Whole(At, Sampled);
	if (!What)
	{
		return;
	}
	UStaticMeshComponent* Ground = Build(FFTileShape::Ground(What->Heights.GetData(), What->Cover.data(), Step, Sampled), At, Soil ? Soil.Get() : Looks->Ground.Get(), TEXT("Ground"));
	Ground->SetCastShadow(Step <= ShadowStep);
	FTile& Tile = Drawn.FindOrAdd(At);
	if (UStaticMeshComponent* Old = Tile.Ground.Get())
	{
		Old->DestroyComponent();
	}
	Tile.Ground = Ground;
	if (!Tile.Step && Looks->Water)
	{
		const FFTileShape::Shape Water = FFTileShape::Water(What->Levels.GetData(), What->Heights.GetData(), FF_DRY + 1.f, true);
		if (!Water.Triangles.empty())
		{
			UStaticMeshComponent* Pool = Build(Water, At, WaterLook(), TEXT("Water"));
			Pool->SetCastShadow(false);
			Tile.Water = Pool;
		}
	}
	Tile.Step = Step;
	ShowFar(At);
}

bool AFFLand::DrawFar()
{
	using namespace FFTileShape;
	if (DistantTodo.IsEmpty())
	{
		return false;
	}
	const FIntPoint One = DistantTodo.Last(), Side(DistantTiles % Block, DistantTiles / Block), At = One * Block + Side;
	if (const TSharedPtr<FWhole> What = Whole(At, FarKnown))
	{
		// Only the outside of the square hangs down.
		const uint32 Edges = (Side.Y == 0 ? 1 : 0) | (Side.X == Block - 1 ? 2 : 0) | (Side.Y == Block - 1 ? 4 : 0) | (Side.X == 0 ? 8 : 0);
		const float Broad = Cell * (Points - 1), North = Side.Y * Broad, East = Side.X * Broad;
		Join(DistantGround, Ground(What->Heights.GetData(), What->Cover.data(), FarStep, FarKnown, Edges), North, East);
		Join(DistantWater, Water(What->Levels.GetData(), What->Heights.GetData(), FF_DRY + 1.f, false), North, East);
	}
	if (++DistantTiles < Block * Block)
	{
		return true;
	}
	FTile& Made = Distant.Add(One);
	if (!DistantGround.Triangles.empty())
	{
		UStaticMeshComponent* Land = Build(DistantGround, One * Block, Soil ? Soil.Get() : Looks->Ground.Get(), TEXT("Ground"));
		Land->SetCastShadow(false);
		Made.Ground = Land;
	}
	// From so far nobody sees into the water: the plain skin does.
	if (UMaterialInterface* Skin = Looks->PlainWater ? Looks->PlainWater : Looks->Water; Skin && !DistantWater.Triangles.empty())
	{
		UStaticMeshComponent* Pool = Build(DistantWater, One * Block, Skin, TEXT("Water"));
		Pool->SetCastShadow(false);
		Made.Water = Pool;
	}
	DistantGround = DistantWater = {};
	DistantTiles = 0;
	DistantTodo.Pop(EAllowShrinking::No);
	ShowFar(One * Block);
	return true;
}

void AFFLand::ShowFar(FIntPoint Tile)
{
	using namespace FFTileShape;
	const FIntPoint One = Tile / Block;
	const FTile* Made = Distant.Find(One);
	if (!Made)
	{
		return;
	}
	bool Missing = false;
	for (int32 I = 0; I < Block * Block && !Missing; ++I)
	{
		const FIntPoint At = One * Block + FIntPoint(I % Block, I / Block);
		Missing = At.X < Tiles && At.Y < Tiles && !Drawn.Contains(At);
	}
	for (UStaticMeshComponent* Part : {Made->Ground.Get(), Made->Water.Get()})
	{
		if (Part)
		{
			Part->SetVisibility(Missing);
		}
	}
}

TOptional<float> AFFLand::HeightAt(double North, double East)
{
	const FIntPoint At(FMath::FloorToInt32(East / FF_TILE), FMath::FloorToInt32(North / FF_TILE));
	const FRaw* Raw = Read(At);
	if (!Raw)
	{
		return {};
	}
	const float Y = float(North - double(At.Y) * FF_TILE) / FFCover::Cell, X = float(East - double(At.X) * FF_TILE) / FFCover::Cell;
	const int32 R = FMath::Clamp(FMath::FloorToInt32(Y), 0, FF_HEIGHTS - 2), C = FMath::Clamp(FMath::FloorToInt32(X), 0, FF_HEIGHTS - 2);
	const float* From = &Raw->Heights[R * FF_HEIGHTS + C];
	const float V = Y - R, U = X - C, A = From[0], B = From[1], D = From[FF_HEIGHTS], E = From[FF_HEIGHTS + 1];
	return U >= V ? A + (B - A) * U + (E - B) * V : A + (D - A) * V + (E - D) * U;
}

bool AFFLand::Mine()
{
	const FFFLandLook* Look = Looks->Things.Find(OreSort);
	if (!Look || Look->Shapes.IsEmpty() || NextOre >= Ores.Num())
	{
		return false;
	}
	const FOre& Ore = Ores[NextOre++];
	if (Ore.Look->Ground.Of != FFOre::Nothing)
	{
		return true;
	}
	for (int32 i = 0; i < FFOre::LedgesOf(Ore.Purity); ++i)
	{
		const FFOre::Ledge One = FFOre::LedgeAt(i, Ore.Number);
		const double North = Ore.North + One.North, East = Ore.East + One.East;
		const TOptional<float> Here = HeightAt(North, East), Ahead = HeightAt(North + 1, East), Aside = HeightAt(North, East + 1);
		if (!Here || !Ahead || !Aside)
		{
			continue;
		}
		float Pitch, Roll;
		FFGrowth::Lean(*Ahead - *Here, *Aside - *Here, One.Yaw, 1.f, Pitch, Roll);
		const double Size = Look->Size * One.Size;
		const FVector Place(Corner + North * 100, Corner + East * 100, *Here * 100 - Look->Sunk * Size);
		const FIntPoint Square(FMath::FloorToInt32(Place.X / FFFCopies::Square), FMath::FloorToInt32(Place.Y / FFFCopies::Square));
		FGroup& Group = Groups.FindOrAdd(MakeTuple(-1, int32(One.Pick % uint32(Look->Shapes.Num())), Square));
		Group.Places.Emplace(FRotator(FMath::RadiansToDegrees(Pitch), One.Yaw, FMath::RadiansToDegrees(Roll)), Place, FVector(Size));
		const float* Colour = Ore.Look->Ground.Colour;
		Group.Tints.Emplace(Colour[0], Colour[1], Colour[2]);
	}
	return true;
}

bool AFFLand::Plant(const FVector& Eyes, double Within)
{
	if (NextTile < Tiles * Tiles)
	{
		for (int32 i = 0; i < PlantedAtOnce && NextTile < Tiles * Tiles; ++i, ++NextTile)
		{
			const FfTile* Tile = Link->Library().tile(Link->Client(), uint32(NextTile % Tiles), uint32(NextTile / Tiles));
			for (size_t k = 0; Tile && k < Tile->thing_count; ++k)
			{
				const FfThing& Thing = Tile->things[k];
				const FFFLandLook* Look = Sorts.IsValidIndex(Thing.kind) ? Looks->Things.Find(Sorts[Thing.kind]) : nullptr;
				if (!Look || Look->Shapes.IsEmpty())
				{
					continue;
				}
				const double Size = Look->Size * Thing.scale;
				const FFPlace::Cm Foot = FFPlace::FromLand(Thing.x, Thing.y, Thing.z);
				const FVector Place(Foot.X, Foot.Y, Foot.Z - Look->Sunk * Size);
				const FIntPoint Square(FMath::FloorToInt32(Place.X / FFFCopies::Square), FMath::FloorToInt32(Place.Y / FFFCopies::Square));
				// The same shape every time, whatever is drawn first.
				const int32 Which = int32((NextTile + k) % Look->Shapes.Num());
				FGroup& Group = Groups.FindOrAdd(MakeTuple(int32(Thing.kind), Which, Square));
				Group.Places.Emplace(FRotator(0.0, Thing.turn * 360.0, 0.0), Place, FVector(Size));
				Group.Tints.Add(TintOf(Where, Look->Follows, Thing.z, Thing.x));
			}
		}
		return true;
	}
	if (Mine())
	{
		return true;
	}
	const auto Away = [&Eyes](const FGroupKey& One)
	{
		const FVector2D Low = FVector2D(One.Get<2>()) * FFFCopies::Square;
		return FMath::Sqrt(FBox2D(Low, Low + FVector2D(FFFCopies::Square, FFFCopies::Square)).ComputeSquaredDistanceToPoint(FVector2D(Eyes)));
	};
	const FIntPoint Here(FMath::FloorToInt32(Eyes.X / FFFCopies::Square), FMath::FloorToInt32(Eyes.Y / FFFCopies::Square));
	if (Groups.Num() && Here != OrderedFor)
	{
		OrderedFor = Here;
		Groups.GetKeys(Order);
		Order.Sort([&Away](const FGroupKey& A, const FGroupKey& B) { return Away(A) > Away(B); });
	}
	if (Order.IsEmpty() || Away(Order.Last()) > Within)
	{
		return false;
	}
	const FGroupKey Key = Order.Pop(EAllowShrinking::No);
	FGroup Group;
	Groups.RemoveAndCopyValue(Key, Group);
	const auto [Sort, Which, Square] = Key;
	if (UStaticMesh* Shape = Looks->Things[Sort < 0 ? OreSort : Sorts[Sort]].Shapes[Which])
	{
		FFFCopies Copies;
		Copies.Places = MoveTemp(Group.Places);
		Copies.Tints = MoveTemp(Group.Tints);
		Copies.Shade = Looks->Shades.FindRef(Shape).Get();
		const float Sway = Looks->Things[Sort < 0 ? OreSort : Sorts[Sort]].Sway;
		Copies.Leafy = Sway > 0.f;
		Copies.Sway = Sway * 100.f * FFFSpare::Now().Wind;
		UInstancedStaticMeshComponent* Throws = nullptr;
		UInstancedStaticMeshComponent* Shown = Copies.PutUp(this, Shape, &Throws);
		if (Sort >= 0)
		{
			const FFFLandLook& Look = Looks->Things[Sorts[Sort]];
			Felled.Stand(Square, Shown, Throws, Look.Follows == RockColour, Look.Size);
		}
	}
	return true;
}

#else

// The library in use has no land yet.
bool AFFLand::Find() { return false; }
void AFFLand::Tick(float Seconds) { Super::Tick(Seconds); TellSeason(Seconds); }
void AFFLand::Plan(FIntPoint) {}
void AFFLand::Draw(FIntPoint, int32) {}
bool AFFLand::DrawFar() { return false; }
void AFFLand::ShowFar(FIntPoint) {}
const AFFLand::FRaw* AFFLand::Read(FIntPoint) { return nullptr; }
bool AFFLand::Plant(const FVector&, double) { return false; }
void AFFLand::OnFrame(const FfFrame&) {}
void AFFLand::Regrow(const FBox2D&) {}
float AFFLand::Trodden(const FVector&) const { return 0.f; }
void AFFLand::PaintTrodden(const FVector&, float) {}
void AFFLand::ReadTracks(float) {}
void AFFLand::LayDown(float) {}
bool AFFLand::Mine() { return false; }
TOptional<float> AFFLand::HeightAt(double, double) { return {}; }
bool AFFLand::Grow(const FVector&) { return false; }
double AFFLand::ReachOf(int32) const { return 0.0; }
UMaterialInterface* AFFLand::WaterLook() const { return nullptr; }
void AFFLand::Spare() {}
TSharedPtr<AFFLand::FWhole> AFFLand::Whole(FIntPoint, int32) { return nullptr; }

#endif

void AFFLand::Forget(FIntPoint At)
{
	FTile Tile;
	if (Drawn.RemoveAndCopyValue(At, Tile))
	{
		for (UStaticMeshComponent* One : {Tile.Ground.Get(), Tile.Water.Get()})
		{
			if (One)
			{
				One->DestroyComponent();
			}
		}
		ShowFar(At);
	}
}

UStaticMeshComponent* AFFLand::Build(const FFTileShape::Shape& Shape, FIntPoint At, UMaterialInterface* Material, const TCHAR* Slot)
{
	FMeshDescription Mesh;
	FStaticMeshAttributes Table(Mesh);
	Table.Register();
	const int32 Corners = int32(Shape.Corners.size()), Triangles = int32(Shape.Triangles.size() / 3);
	Table.GetVertexInstanceUVs().SetNumChannels(4);
	Mesh.ReserveNewVertices(Corners);
	Mesh.ReserveNewVertexInstances(Corners);
	Mesh.ReserveNewTriangles(Triangles);
	auto Places = Table.GetVertexPositions();
	auto Normals = Table.GetVertexInstanceNormals();
	auto Tangents = Table.GetVertexInstanceTangents();
	auto Signs = Table.GetVertexInstanceBinormalSigns();
	auto Colours = Table.GetVertexInstanceColors();
	auto Pictures = Table.GetVertexInstanceUVs();
	for (const FFTileShape::Corner& One : Shape.Corners)
	{
		const FVertexID Point = Mesh.CreateVertex();
		Places[Point] = FVector3f(One.X, One.Y, One.Z);
		const FVertexInstanceID Use = Mesh.CreateVertexInstance(Point);
		const FVector3f Up(One.Nx, One.Ny, One.Nz);
		Normals[Use] = Up;
		Tangents[Use] = (FVector3f(1.f, 0.f, 0.f) - Up * Up.X).GetSafeNormal();
		Signs[Use] = 1.f;
		// Unreal stores the colours of corners bent as for a screen; this bends them back, so that the numbers arrive as they are.
		Colours[Use] = FVector4f(FLinearColor::FromSRGBColor(FColor(
			uint8(One.Lies[0] * 255.f + .5f), uint8(One.Lies[1] * 255.f + .5f), uint8(One.Lies[2] * 255.f + .5f), uint8(One.Lies[3] * 255.f + .5f))));
		Pictures.Set(Use, 0, FVector2f(One.Y / 100.f, -One.X / 100.f));
		Pictures.Set(Use, 1, FVector2f(One.Lies[FFCover::Cliff], One.Lies[FFCover::White]));
		Pictures.Set(Use, 2, FVector2f(One.Tint[0], One.Tint[1]));
		Pictures.Set(Use, 3, FVector2f(One.Tint[2], 0.f));
	}
	const FPolygonGroupID Group = Mesh.CreatePolygonGroup();
	Table.GetPolygonGroupMaterialSlotNames()[Group] = Slot;
	for (int32 i = 0; i < Triangles; ++i)
	{
		const FVertexInstanceID Uses[] = {
			FVertexInstanceID(int32(Shape.Triangles[3 * i])), FVertexInstanceID(int32(Shape.Triangles[3 * i + 1])), FVertexInstanceID(int32(Shape.Triangles[3 * i + 2]))};
		Mesh.CreateTriangle(Group, Uses);
	}

	UStaticMeshComponent* Part = NewObject<UStaticMeshComponent>(this);
	UStaticMesh* Model = NewObject<UStaticMesh>(Part, NAME_None, RF_Transient);
	FStaticMaterial Look(Material, Slot);
#if WITH_EDITORONLY_DATA
	Look.ImportedMaterialSlotName = Slot;
#endif
	// How large a picture lies on it (a metre for each step); the engine asks for that before it draws, and else keeps pictures coarse.
	Look.UVChannelData = FMeshUVChannelInfo(100.f);
	Model->GetStaticMaterials().Add(Look);
	UStaticMesh::FBuildMeshDescriptionsParams How;
	How.bMarkPackageDirty = false;
	How.bBuildSimpleCollision = false;
	How.bCommitMeshDescription = false;
	How.bFastBuild = true;
	Model->BuildFromMeshDescriptions({&Mesh}, How);

	Part->SetMobility(EComponentMobility::Movable);
	Part->SetStaticMesh(Model);
	Part->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Part->SetCanEverAffectNavigation(false);
	Part->SetupAttachment(RootComponent);
	const double Wide = FFTileShape::Cell * (FFTileShape::Points - 1);
	Part->SetRelativeLocation(FVector(Corner + At.Y * Wide, Corner + At.X * Wide, FCString::Strcmp(Slot, TEXT("Water")) == 0 ? Rise : 0.0));
	Part->RegisterComponent();
	return Part;
}
