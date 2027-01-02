#include "FFHands.h"

#include "Algo/Reverse.h"
#include "Components/InstancedStaticMeshComponent.h"
#include "Components/PostProcessComponent.h"
#include "Engine/StaticMesh.h"
#include "FFKeys.h"
#include "FFLinkSubsystem.h"
#include "Materials/MaterialInterface.h"
#include "Misc/ConfigCacheIni.h"

namespace
{
	const FLinearColor Good(1.7f, 1.45f, 1.1f, 0.75f);
	const FLinearColor Bad(1.9f, 0.2f, 0.1f, 0.75f);
	const FLinearColor Going(1.9f, 0.42f, 0.1f, 0.75f);
	const FLinearColor Coming(1.7f, 1.45f, 1.1f, 0.3f);
	const FLinearColor Into(1.7f, 1.45f, 1.1f, 0.95f);
	const FLinearColor GoingOut(2.0f, 0.85f, 0.12f, 0.95f);
	const FLinearColor Caught(2.0f, 1.7f, 0.5f, 0.95f);

	/// How the edges of a thing are drawn. The same numbers are in M_Outline, unreal/Make/player.py.
	enum EMark
	{
		MarkGood = 1,
		MarkBad = 2,
		/// Seen also on what stands there.
		MarkGoing = 3,
		MarkComing = 4,
		/// Only where nothing stands yet.
		MarkRising = 5,
		/// As MarkGoing, for what will be copied.
		MarkCopied = 6,
	};

	/// cm.
	constexpr double Thin = 1.2;
	constexpr double Thick = 2.4;
	/// Seconds in which the sketch does most of its way to a new place.
	constexpr double Glide = 0.045;
	/// Farther than this it jumps.
	constexpr double GlideMost = 400.0;
	constexpr double SaidFor = 1.2;

	/// So many things stand there as they will look. The rest of a large plan is drawn as lines.
	constexpr int32 ModelsMost = 200;
	/// The same for what waits to be built.
	constexpr size_t ModelsComing = 24;
	/// More copies of one model than this are drawn from its second level, and more than that from its third.
	constexpr int32 NearCopies = 6;
	constexpr int32 MiddleCopies = 40;
	/// The height of a lift's foot, below its tower.
	constexpr double LiftFoot = 200.0;

	/// A number key that stays down this long puts what was in hand on that number.
	constexpr double PinAfter = 0.4;
	const TCHAR* const KeptBar = TEXT("FactoryFighter.Bar");
	/// So long the outline of what was placed stays: by then everything has built itself, see RISES in crates/drawing.
	constexpr double RisesFor = 7.0;
	/** Whoever looks at what was just placed sees it build itself: the next outline comes once they look or walk
	 *  further than this (cosine of 3 degrees, centimetres). */
	constexpr double WatchesWithin = 0.9986, WatchesNear = 60.0;
	constexpr int32 RisingMost = 8;
	/// A refused click: how long the sketch shakes, how often it swings and how far in cm.
	constexpr double ShakeFor = 0.2;
	constexpr double ShakeSwings = 3.0;
	constexpr double ShakeFar = 7.0;

	/// The number keys 1 to 9 and 0. They start empty.
	constexpr int32 BarSlots = 10;

	FString Why(int32 Reason)
	{
		switch (Reason)
		{
		case FF_TOO_FAR: return TEXT("Too far away");
		case FF_BLOCKED: return TEXT("Something is in the way");
		case FF_PORT_TAKEN: return TEXT("Already connected");
		case FF_WRONG_PORT: return TEXT("These two don't fit together");
		case FF_TOO_LONG: return TEXT("Too long for one piece");
		case FF_TOO_STEEP: return TEXT("Too steep");
		case FF_NOT_ENOUGH_ITEMS: return TEXT("Not enough materials");
		case FF_NO_ROOM: return TEXT("No room in the bag");
		case FF_NOT_UNLOCKED: return TEXT("Not discovered yet");
		case FF_TURNS_BACK: return TEXT("It would run back over itself");
		case FF_NOT_POSSIBLE_HERE: return TEXT("Needs something to stand on");
		case FF_NOT_YOURS: return TEXT("Belongs to another team");
		default: return TEXT("Not possible here");
		}
	}

	/// The key of an action as it is set now.
	FString Key(const TCHAR* Action)
	{
		return FFKeys::Of(Action).GetDisplayName(false).ToString();
	}

	uint32 ListOf(const FString& Kind)
	{
		return Kind == TEXT("machine") ? FF_MACHINE
			: Kind == TEXT("structure") ? FF_STRUCTURE
			: Kind == TEXT("line") || Kind == TEXT("junction") ? FF_TRANSPORT
			: Kind == TEXT("remove") ? FF_REMOVER
			: Kind == TEXT("copy") ? FF_COPIER : FF_NOTHING;
	}

	/// What the menus call a tool or a weapon on a number. Older versions leave such a number empty.
	const TCHAR* const Goods = TEXT("item");

	/// What is built. The hands hold it; goods are held by the server's word, which the menus ask for.
	bool IsPlaced(const FString& Kind)
	{
		return Kind == TEXT("machine") || Kind == TEXT("structure") || Kind == TEXT("line") || Kind == TEXT("junction");
	}

	bool IsLine(uint32 Sort)
	{
		return Sort == FF_BELT || Sort == FF_LIFT || Sort == FF_PIPE || Sort == FF_SHAFT;
	}

	FfPoint Point(const FVector& V)
	{
		// The other way round than FFPlace::FromMetres.
		return {FFPlace::Metres(V.Y), FFPlace::Metres(V.Z), FFPlace::Metres(V.X)};
	}

	FRotator Quarters(uint32 Turn)
	{
		return FRotator(0.0, 90.0 * Turn, 0.0);
	}

	/// Where a sketch stands. Inside it everything is in centimetres of what is built: in a world with a scale the whole
	/// sketch is drawn smaller, its lines too.
	FTransform Stand(const FVector& At, const FRotator& Turn = FRotator::ZeroRotator)
	{
		return FTransform(Turn, At, FVector(FFPlace::Built()));
	}

	/// A length or a place counted from the middle of a thing, in centimetres of what is built.
	FVector Own(const FfPos& From)
	{
		return FFPlace::Vector(From) * FFPlace::Scale();
	}

	/// Half of what a thing fills, before turning.
	FVector Half(const FfPos& Extent)
	{
		return Own(Extent) / 2.0;
	}

	void NeverInTheWay(UInstancedStaticMeshComponent& Copies)
	{
		Copies.SetMobility(EComponentMobility::Movable);
		Copies.SetCastShadow(false);
		Copies.SetCollisionEnabled(ECollisionEnabled::NoCollision);
		Copies.bAffectDynamicIndirectLighting = false;
		Copies.bAffectDistanceFieldLighting = false;
	}

	/// Adds a place to a list of numbers, to see later whether anything changed.
	void NoteDown(TArray<float>& Numbers, const FTransform& Where)
	{
		const FVector3f At(Where.GetLocation()), Size(Where.GetScale3D());
		const FQuat4f Turn(Where.GetRotation());
		Numbers.Append({At.X, At.Y, At.Z, Size.X, Turn.X, Turn.Y, Turn.Z, Turn.W});
	}

	/// Stands where it is told, whatever the hands do.
	void StandAlone(UInstancedStaticMeshComponent& Copies, USceneComponent* Parent)
	{
		Copies.SetupAttachment(Parent);
		Copies.SetUsingAbsoluteLocation(true);
		Copies.SetUsingAbsoluteRotation(true);
		Copies.SetUsingAbsoluteScale(true);
	}
}

void AFFHands::FSketch::Rod(const FVector& From, const FVector& To, double Width)
{
	const FVector Along = To - From;
	const double Length = Along.Size();
	if (Length < 0.1)
	{
		return;
	}
	// The engine's cube is 1 m wide. A little longer, so that corners close.
	Rods.Emplace(FRotationMatrix::MakeFromX(Along).ToQuat(), (From + To) / 2.0, FVector(Length + Width, Width, Width) / 100.0);
	Numbers.Append({Colour.R, Colour.G, Colour.B, Colour.A});
}

void AFFHands::FSketch::Box(const FTransform& Where, const FVector& Size)
{
	// `Where` is the middle of the floor.
	const auto Corner = [&](int32 I)
	{
		return Where.TransformPosition(FVector(I & 1 ? Size.X : -Size.X, I & 2 ? Size.Y : -Size.Y, I & 4 ? 2.0 * Size.Z : 0.0));
	};
	for (int32 I = 0; I < 8; ++I)
	{
		for (const int32 Side : {1, 2, 4})
		{
			if (!(I & Side))
			{
				// What touches the floor is stronger: it tells where the thing stands.
				Rod(Corner(I), Corner(I | Side), !(I & 4) && Side != 4 ? Thick : Thin);
			}
		}
	}
}

void AFFHands::FSketch::Thing(const FTransform& Where, const FVector& Size, UStaticMesh* Model)
{
	if (Model)
	{
		Models.Add({Model, Where});
		return;
	}
	Box(Where, Size);
}

void AFFHands::FSketch::Line(TConstArrayView<FVector> Points, uint32 Sort, UStaticMesh* Model)
{
	const double Side = Sort == FF_BELT || Sort == FF_LIFT ? 45.0 : Sort == FF_PIPE ? 22.0 : 8.0;
	// Pieces that meet in a level bend are cut slanted there, or a corner would stay open: see `slant` in
	// crates/drawing/src/belt.rs. In cm along for each cm to the right.
	const auto Slant = [&Points](int32 At) -> float
	{
		if (At <= 0 || At + 1 >= Points.Num())
		{
			return 0.f;
		}
		const FVector2D From = FVector2D(Points[At] - Points[At - 1]).GetSafeNormal(), To = FVector2D(Points[At + 1] - Points[At]).GetSafeNormal();
		return float(FMath::Clamp(FMath::Tan(FMath::Atan2(FVector2D::CrossProduct(From, To), FVector2D::DotProduct(From, To)) / 2.0), -1.0, 1.0));
	};
	for (int32 I = 1; I < Points.Num(); ++I)
	{
		const FVector Along = Points[I] - Points[I - 1];
		const double Length = Along.Size();
		if (Length < 1.0)
		{
			continue;
		}
		const FVector Way = Along / Length;
		const FVector Across = (FMath::Abs(Way.Z) > 0.99 ? FVector::RightVector : FVector::CrossProduct(FVector::UpVector, Way).GetSafeNormal()) * Side;
		if (Model)
		{
			// The model is a piece of 1 m, and its place the middle of where it begins.
			const int32 Pieces = FMath::Max(1, FMath::RoundToInt32(Length / 100.0));
			const FQuat Turn = Way.Rotation().Quaternion();
			for (int32 Piece = 0; Piece < Pieces; ++Piece)
			{
				Models.Add({Model, FTransform(Turn, Points[I - 1] + Along * (double(Piece) / Pieces), FVector(Length / (100.0 * Pieces), 1.0, 1.0)),
					{Piece == 0 ? Slant(I - 1) : 0.f, Piece == Pieces - 1 ? -Slant(I) : 0.f}});
			}
			continue;
		}
		Rod(Points[I - 1] + Across, Points[I] + Across, Thick);
		Rod(Points[I - 1] - Across, Points[I] - Across, Thick);
		const int32 Ties = FMath::Max(1, FMath::RoundToInt32(Length / 50.0));
		for (int32 Tie = 0; Tie <= Ties; ++Tie)
		{
			const FVector At = Points[I - 1] + Along * (double(Tie) / Ties);
			Rod(At - Across, At + Across, Thin);
		}
	}
}

void AFFHands::FSketch::Arrow(const FVector& From, const FVector& Way)
{
	const FVector Tip = From + Way * 60.0;
	const FVector Side = FVector::CrossProduct(FMath::Abs(Way.Z) > 0.9 ? FVector::ForwardVector : FVector::UpVector, Way) * 16.0;
	Rod(From, Tip, Thick);
	Rod(Tip, Tip - Way * 20.0 + Side, Thick);
	Rod(Tip, Tip - Way * 20.0 - Side, Thick);
}

void AFFHands::FSketch::Ring(const FVector& Middle)
{
	constexpr int32 Sides = 12;
	const auto At = [&Middle](int32 I)
	{
		const double Angle = UE_DOUBLE_TWO_PI * I / Sides;
		return Middle + FVector(FMath::Cos(Angle), FMath::Sin(Angle), 0.0) * 55.0;
	};
	for (int32 I = 0; I < Sides; ++I)
	{
		Rod(At(I), At(I + 1), Thick);
	}
}

AFFHands::AFFHands()
{
	PrimaryActorTick.bCanEverTick = false;
	Rods = CreateDefaultSubobject<UInstancedStaticMeshComponent>(TEXT("Rods"));
	RootComponent = Rods;
	Planned = CreateDefaultSubobject<UInstancedStaticMeshComponent>(TEXT("Planned"));
	StandAlone(*Planned, Rods);
	for (UInstancedStaticMeshComponent* One : {Rods.Get(), Planned.Get()})
	{
		NeverInTheWay(*One);
		One->SetNumCustomDataFloats(4);
		One->SetVisibility(false);
	}
	Lines = CreateDefaultSubobject<UPostProcessComponent>(TEXT("Lines"));
	Lines->SetupAttachment(Rods);
	Lines->bUnbound = true;
	Lines->bEnabled = false;
	Now.Slots.SetNum(BarSlots);
}

void AFFHands::BeginPlay()
{
	Super::BeginPlay();
	UMaterialInterface* Line = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Made/Player/M_Line.M_Line"), nullptr, LOAD_NoWarn);
	if (!Line)
	{
		UE_LOG(LogFFLink, Error, TEXT("M_Line is missing: run unreal/make.py assets player. Nothing shows where something will be built."));
		return;
	}
	UStaticMesh* Cube = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Cube.Cube"));
	for (UInstancedStaticMeshComponent* One : {Rods.Get(), Planned.Get()})
	{
		One->SetStaticMesh(Cube);
		One->SetMaterial(0, Line);
	}
	UMaterialInterface* Edges = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Made/Player/M_Outline.M_Outline"), nullptr, LOAD_NoWarn);
	Ghost = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Made/Player/M_Ghost.M_Ghost"), nullptr, LOAD_NoWarn);
	if (!Edges || !Ghost)
	{
		Ghost = nullptr;
		UE_LOG(LogFFLink, Warning, TEXT("M_Outline or M_Ghost is missing: run unreal/make.py assets player. What will be built shows as boxes."));
		return;
	}
	Lines->Settings.AddBlendable(Edges, 1.f);
}

UStaticMesh* AFFHands::Shape(const FString& Name) const
{
	const TObjectPtr<UStaticMesh>* Found = Ghost && Shapes ? Shapes->Find(Name) : nullptr;
	return Found ? Found->Get() : nullptr;
}

UStaticMesh* AFFHands::Shape(const FfBuildable* Kind) const
{
	return Kind ? Shape(FString(UTF8_TO_TCHAR(Kind->key))) : nullptr;
}

void AFFHands::DrawLine(FSketch& Sketch, TConstArrayView<FVector> Points, const FfBuildable* Kind, bool bAsLines) const
{
	const bool bModels = !bAsLines && Sketch.Models.Num() < ModelsMost;
	if (!Kind || Kind->sort != FF_LIFT)
	{
		Sketch.Line(Points, Kind ? Kind->sort : FF_BELT, bModels ? Shape(Kind) : nullptr);
		return;
	}
	// A tower with a foot and a head, as crates/drawing/src/lift.rs builds it.
	const FString Name = UTF8_TO_TCHAR(Kind->key);
	const auto End = [&](const TCHAR* Which)
	{
		UStaticMesh* Own = Shape(Name + Which);
		return Own ? Own : Shape(FString(TEXT("lift_1")) + Which);
	};
	UStaticMesh* const Tower = Shape(Kind);
	UStaticMesh* const Foot = End(TEXT("_foot"));
	UStaticMesh* const Head = End(TEXT("_head"));
	if (!bModels || !Tower || !Foot || !Head || Points.Num() < 2)
	{
		Sketch.Line(Points, Kind->sort);
		return;
	}
	TArray<FVector> Up(Points);
	if (Up.Last().Z < Up[0].Z)
	{
		Algo::Reverse(Up);
	}
	// The way to its foot, seen from above.
	const double Low = Up[0].Z;
	const FVector Top = Up.Last();
	TArray<FVector> Plan;
	for (const FVector& Point : Up)
	{
		const FVector Level(Point.X, Point.Y, Low);
		if (Plan.IsEmpty() || FVector::Dist(Plan.Last(), Level) > 5.0)
		{
			Plan.Add(Level);
		}
	}
	const FVector Step = Plan.Num() > 1 ? Plan.Last() - Plan.Last(1) : FVector::ZeroVector;
	const FVector Along = Plan.Num() > 1 ? Step.GetSafeNormal() : FVector::ForwardVector;
	// Its openings are 1 m above its floors and 1 m from its middle.
	const FVector Floor = FVector(Top.X, Top.Y, Low - 100.0) - Along * 100.0;
	const FQuat Turn = Along.Rotation().Quaternion();
	const double Rise = Top.Z - Low - LiftFoot;
	const int32 Pieces = FMath::Max(FMath::RoundToInt32(Rise / 100.0), Rise > 5.0 ? 1 : 0);
	Sketch.Thing(FTransform(Turn, Floor), FVector(100.0, 50.0, 0.0), Foot);
	Sketch.Models.Add({Head, FTransform(Turn, FVector(Floor.X, Floor.Y, Top.Z - 100.0))});
	const FQuat Upright = FRotator(90.0, Along.Rotation().Yaw, 0.0).Quaternion();
	for (int32 Piece = 0; Piece < Pieces; ++Piece)
	{
		Sketch.Models.Add({Tower, FTransform(Upright, Floor + FVector(0.0, 0.0, LiftFoot + Rise * Piece / Pieces), FVector(Rise / (100.0 * Pieces), 1.0, 1.0))});
	}
	if (Step.Size() > 195.0)
	{
		Plan.Last() = Floor - Along * 100.0 + FVector(0.0, 0.0, 100.0);
		UStaticMesh* Belt = Shape(Name.Replace(TEXT("lift"), TEXT("belt")));
		Sketch.Line(Plan, FF_BELT, Belt ? Belt : Shape(FString(TEXT("belt_1"))));
	}
}

const FfBuildable* AFFHands::Buildable(uint32 List, int32 Id) const
{
	const FfBuildable* const* Found = Kinds.Find({List, Id});
	return Found ? *Found : nullptr;
}

TPair<FString, FString> AFFHands::Words(uint32 List, int32 Id) const
{
	if (List == FF_REMOVER)
	{
		return {TEXT("remove"), FString()};
	}
	if (List == FF_COPIER || List == FF_SECTION)
	{
		return {List == FF_COPIER ? TEXT("copy") : TEXT("section"), FString()};
	}
	const FfBuildable* Kind = Buildable(List, Id);
	if (!Kind)
	{
		return {};
	}
	const TCHAR* Word = List == FF_MACHINE ? TEXT("machine")
		: List == FF_STRUCTURE ? TEXT("structure")
		: IsLine(Kind->sort) ? TEXT("line") : TEXT("junction");
	return {Word, UTF8_TO_TCHAR(Kind->key)};
}

void AFFHands::Hold(UFFLinkSubsystem& Game, const FString& Kind, const FString& Id)
{
	if (FfClient* Client = Game.Client())
	{
		const uint32 List = ListOf(Kind);
		const bool bThing = List != FF_NOTHING && List != FF_REMOVER && List != FF_COPIER;
		Game.Library().hold(Client, List, bThing ? Game.Library().find(Client, List, TCHAR_TO_UTF8(*Id)) : 0);
	}
}

void AFFHands::ReadBar(UFFLinkSubsystem& Game)
{
	for (int32 I = 0; I < BarSlots; ++I)
	{
		Now.Slots[I] = {};
		FString Text, Kind, Id;
		// The file can hold anything, and a thing can be gone in this version.
		if (!GConfig->GetString(KeptBar, *FString::Printf(TEXT("Slot%d"), I), Text, GGameUserSettingsIni)
			|| !Text.Split(TEXT(":"), &Kind, &Id) || !(IsPlaced(Kind) || Kind == Goods))
		{
			continue;
		}
		if (Kind == Goods)
		{
			Now.Slots[I] = {Kind, Id};
			continue;
		}
		const uint32 List = ListOf(Kind);
		const TPair<FString, FString> Found = Words(List, Game.Library().find(Game.Client(), List, TCHAR_TO_UTF8(*Id)));
		if (Found.Key == Kind && Found.Value == Id)
		{
			Now.Slots[I] = Found;
		}
	}
}

void AFFHands::PutOnBar(int32 Slot, const TPair<FString, FString>& Thing)
{
	Now.Slots[Slot] = Thing;
	GConfig->SetString(KeptBar, *FString::Printf(TEXT("Slot%d"), Slot), *(Thing.Key + TEXT(":") + Thing.Value), GGameUserSettingsIni);
	GConfig->Flush(false, GGameUserSettingsIni);
}

void AFFHands::Pick(UFFLinkSubsystem& Game, const FString& Kind, const FString& Id)
{
	Hold(Game, Kind, Id);
	// Before the first frame the bar is not read yet, and writing would overwrite what is kept.
	if (!IsPlaced(Kind) || KindsOf != Game.Client())
	{
		return;
	}
	const TPair<FString, FString> Thing{Kind, Id};
	const int32 Free = Now.Slots.IndexOfByPredicate([](const TPair<FString, FString>& Slot) { return Slot.Key.IsEmpty(); });
	if (Free != INDEX_NONE && !Now.Slots.Contains(Thing))
	{
		const FFFHandsShown Before = Now;
		PutOnBar(Free, Thing);
		if (!(Now == Before))
		{
			OnShown.Broadcast(Now);
		}
	}
}

void AFFHands::Lay(int32 Slot, const FString& Kind, const FString& Id)
{
	// Before the first frame the bar is not read yet.
	if (KindsOf && Now.Slots.IsValidIndex(Slot))
	{
		PutOnBar(Slot, {Kind, Id});
		OnShown.Broadcast(Now);
	}
}

void AFFHands::Pin(UFFLinkSubsystem& Game, uint32 SlotsHeld)
{
	if (!(SlotsHeld & (1u << Pinning)))
	{
		Pinning = INDEX_NONE;
		return;
	}
	if (Clock - PinningSince < PinAfter)
	{
		return;
	}
	if (IsPlaced(HeldBefore.Key))
	{
		PutOnBar(Pinning, HeldBefore);
		// The key went down as a tap would: back to what was in hand.
		Hold(Game, HeldBefore.Key, HeldBefore.Value);
		Say(FString::Printf(TEXT("On key %d now"), (Pinning + 1) % 10), false);
	}
	Pinning = INDEX_NONE;
}

void AFFHands::Remember(UFFLinkSubsystem& Game, const FfFrame& Frame)
{
	if (KindsOf != Game.Client())
	{
		KindsOf = Game.Client();
		Kinds.Empty();
		Standing.Empty();
		Dug = -1;
		if (const FfCatalogue* All = Game.Library().catalogue(Game.Client()))
		{
			for (const FfBuildable& Kind : MakeArrayView(All->buildables, All->buildable_count))
			{
				Kinds.Add({Kind.list, Kind.id}, &Kind);
			}
		}
		ReadBar(Game);
	}
	for (const uint32 Entity : MakeArrayView(Frame.gone, Frame.gone_count))
	{
		Standing.Remove(Entity);
	}
	for (const FfBuilt& Built : MakeArrayView(Frame.built, Frame.built_count))
	{
		FStanding& One = Standing.Add(Built.entity, {Built.list, Built.id, Built.turn, FFPlace::Vector(Built.pos), {}});
		for (const FfPos& Place : MakeArrayView(Built.points, Built.point_count))
		{
			One.Points.Add(FFPlace::Vector(Place));
		}
	}
	Parcels.Reset();
	for (const FfParcel& Parcel : MakeArrayView(Frame.parcels, Frame.parcel_count))
	{
		Parcels.Add(Parcel.entity);
	}
	for (const FfNote& Note : MakeArrayView(Frame.notes, Frame.note_count))
	{
		if (Note.what == FF_REFUSED)
		{
			const TCHAR* Home = nullptr;
			if (HomeWish != 0 && Note.number == HomeWish)
			{
				Home = Note.why == FF_NOT_POSSIBLE_HERE ? TEXT("The stone only calls raiders: once in a raid, and not with a key part")
					: Note.why == FF_NO_SUCH_THING ? TEXT("Your team has no Homing Stone at home")
					: Note.why == FF_BUSY ? TEXT("Stand still, with your sword put away")
					: nullptr;
			}
			// Pressing again while the stone is at work changes nothing and needs no word.
			if (!(Home && Note.why == FF_BUSY && HomeAt > Clock))
			{
				Say(Home ? FString(Home) : Why(Note.why), true);
			}
		}
		else if (Note.what == FF_HOMING_BEGUN)
		{
			HomeAt = Clock + Note.amount;
			SaidUntil = Clock;
		}
		else if (Note.what == FF_HOMING_BROKEN)
		{
			HomeAt = 0.0;
			Say(TEXT("The way home broke off"), true);
		}
		else if (Note.what == FF_CAME_HOME)
		{
			HomeAt = 0.0;
			Say(TEXT("Home"), false);
		}
		// All other news stands in the list of the menus: crates/menus/src/screens/news.rs.
	}
}

void AFFHands::Follow(UFFLinkSubsystem& Game, const FVector& Eyes, const FVector& Way, const FFFFingers& Fingers, double Seconds, bool bAway)
{
	const FfFrame* Frame = Game.Frame();
	if (!Frame)
	{
		return;
	}
	Clock += Seconds;
	Shapes = &Game.Shapes;
	const FFFHandsShown Before = Now;
	Remember(Game, *Frame);
	DigLine = Digging(Game, *Frame);

	if (!bAway && Now.Slots.IsValidIndex(Fingers.Slot))
	{
		// A tap acts at once. What was in hand is kept in mind, in case the key stays down.
		Pinning = Fingers.Slot;
		PinningSince = Clock;
		HeldBefore = Now.Held;
		const TPair<FString, FString> Slot = Now.Slots[Fingers.Slot];
		if (!Slot.Key.IsEmpty())
		{
			// Goods come into the hand by the menus, and a drawn weapon goes away for what is built.
			OnUse.Broadcast(TEXT("slot"), uint32(Fingers.Slot));
		}
		if (IsPlaced(Slot.Key))
		{
			const uint32 List = ListOf(Slot.Key);
			Game.Library().swap(Game.Client(), List, Game.Library().find(Game.Client(), List, TCHAR_TO_UTF8(*Slot.Value)));
		}
	}
	if (Pinning != INDEX_NONE)
	{
		Pin(Game, bAway ? 0 : Fingers.SlotsHeld);
	}
	ShakeSide = FVector::CrossProduct(FVector::UpVector, Way).GetSafeNormal();
	EyesNow = Eyes;
	WayNow = Way;

	FfFingers Down = {};
	Down.size = sizeof(Down);
	Down.held = Fingers.Held;
	Down.pressed = Fingers.Pressed;
	if (bWatches)
	{
		// What the hands propose says nothing here: right after a placing they propose nothing for a moment.
		bWatches = !Fingers.Pressed && !Fingers.Raise && Now.Held == WatchedHeld && (Way | WatchedWay) > WatchesWithin
			&& FVector::Dist(Eyes, WatchedFrom) < WatchesNear * FFPlace::Built();
		if (!bWatches)
		{
			// Nobody places what they can't see: this click only brings the outline back.
			Down.pressed &= ~uint32(FF_KEY_PLACE);
		}
	}
	Down.raise = Fingers.Raise;
	Down.seconds = Seconds;
	Down.away = bAway;
	const FfPoint From = Point(Eyes), Towards = Point(Way);
	const FfHands* Hands = Game.Library().hands(Game.Client(), &From, &Towards, &Down);
	if (!Hands)
	{
		return;
	}
	Now.Held = Words(Hands->list, Hands->id);
	Now.TakingAway = Hands->removing;
	Feel(*Hands);
	Tell(Game, *Hands, bAway);
	if (Hands->use_would == FF_USE_GATHER)
	{
		Dug = Hands->gathers;
	}
	Help(Game, *Frame, *Hands);
	Draw(*Hands, Seconds);
	EndRising();
	Lines->bEnabled = !(Held.Copies.IsEmpty() && ToCome.Copies.IsEmpty() && ToGo.Copies.IsEmpty() && Rising.IsEmpty());
	if (!(Now == Before))
	{
		OnShown.Broadcast(Now);
	}
}

void AFFHands::Feel(const FfHands& Hands)
{
	for (const FfFelt& Felt : MakeArrayView(Hands.felt, Hands.felt_count))
	{
		switch (Felt.what)
		{
		case FF_FELT_USES:
			// A parcel is looked into like a chest.
			if (Parcels.Contains(Felt.entity))
			{
				Opened = Felt.entity;
				OpenedAt = Clock;
				bScreenCame = false;
				OnUse.Broadcast(TEXT("chest"), Felt.entity);
			}
			else if (const FStanding* One = Standing.Find(Felt.entity))
			{
				const FfBuildable* Kind = Buildable(One->List, One->Id);
				// These are junctions, but have something to set or to tell.
				if (Kind && (One->List == FF_MACHINE || (One->List == FF_TRANSPORT && (Kind->sort == FF_SORTER || Kind->sort == FF_CLUTCH || Kind->sort == FF_PUMP || Kind->sort >= FF_SIGNAL_LEVER))))
				{
					Opened = Felt.entity;
					OpenedAt = Clock;
					bScreenCame = false;
					OnUse.Broadcast(Kind->sort == FF_STORAGE ? TEXT("chest") : TEXT("machine"), Felt.entity);
				}
				// Under this floor is a cellar of the own team. No hand reaches out: that would tell who looks on.
				else if (One->List == FF_STRUCTURE && Hands.use_would == FF_USE_OPEN)
				{
					OnUse.Broadcast(TEXT("chest"), Felt.entity);
				}
			}
			else
			{
				// What isn't built is a horse or a hand cart: its bags open like a chest.
				Opened = Felt.entity;
				OpenedAt = Clock;
				bScreenCame = false;
				OnUse.Broadcast(TEXT("chest"), Felt.entity);
			}
			break;
		case FF_FELT_REFUSES:
			Say(Why(Felt.why), true);
			ShookAt = Clock;
			break;
		case FF_FELT_STRIKES:
			StartRising();
			break;
		case FF_FELT_FINE:
			Say(Felt.on ? TEXT("Fine grid") : TEXT("Normal grid"), false);
			break;
		case FF_FELT_ONLY_SAME:
			Say(Felt.on ? TEXT("Only the same kind") : TEXT("Everything"), false);
			break;
		case FF_FELT_COPIED:
			Say(FString::Printf(TEXT("%u copied  ·  click to build it again"), Felt.on), false);
			break;
		case FF_FELT_PICKED_UP:
			Say(FString::Printf(TEXT("Picked up %u  ·  click where it should stand"), Felt.on), false);
			break;
		case FF_FELT_UNDONE:
			Say(Felt.on ? TEXT("Taken back") : TEXT("Nothing to take back"), !Felt.on);
			break;
		case FF_FELT_REDONE:
			Say(Felt.on ? TEXT("Done again") : TEXT("Nothing to do again"), !Felt.on);
			break;
		default:
			break;
		}
	}
}

void AFFHands::Tell(UFFLinkSubsystem& Game, const FfHands& Hands, bool bAway)
{
	// The screen comes a moment after the hand has reached out, or not at all.
	bScreenCame |= bAway;
	if (!bAway && (bScreenCame || Clock - OpenedAt > 0.5))
	{
		Opened = 0;
	}
	FFFDoing& Doing = Game.Doing;
	Doing.What = Opened ? FFFDoing::EWhat::Uses
		: Hands.list == FF_NOTHING ? FFFDoing::EWhat::Nothing
		: Hands.list == FF_REMOVER ? FFFDoing::EWhat::TakesAway
								   : FFFDoing::EWhat::Builds;
	Doing.Kind = Now.Held.Key;
	Doing.Id = Now.Held.Value;
	Doing.Progress = Hands.removing;
	Doing.Entity = Opened;
	for (const FfFelt& Felt : MakeArrayView(Hands.felt, Hands.felt_count))
	{
		Doing.Strikes += Felt.what == FF_FELT_STRIKES ? 1 : 0;
		Doing.Touches += Felt.what == FF_FELT_USES ? 1 : 0;
	}
}

void AFFHands::GoHome(UFFLinkSubsystem& Game)
{
	FfWish Wish = {};
	Wish.size = sizeof(Wish);
	Wish.what = FF_USE_HOMING_STONE;
	HomeWish = Game.Send(Wish);
}

void AFFHands::CallHorse(UFFLinkSubsystem& Game)
{
	FfWish Wish = {};
	Wish.size = sizeof(Wish);
	Wish.what = FF_CALL_HORSE;
	Game.Send(Wish);
}

void AFFHands::Flask(UFFLinkSubsystem& Game, uint32 How)
{
	FfWish Wish = {};
	Wish.size = sizeof(Wish);
	Wish.what = FF_FLASK;
	Wish.on = How;
	Game.Send(Wish);
}

void AFFHands::GearKey(UFFLinkSubsystem& Game, uint32 Which)
{
	FfWish Wish = {};
	Wish.size = sizeof(Wish);
	Wish.what = FF_GEAR_KEY;
	Wish.on = Which;
	Game.Send(Wish);
}

void AFFHands::UseSkill(UFFLinkSubsystem& Game)
{
	FfWish Wish = {};
	Wish.size = sizeof(Wish);
	Wish.what = FF_USE_SKILL;
	Game.Send(Wish);
}

FString AFFHands::Gathering(UFFLinkSubsystem& Game, const FfHands& Hands) const
{
	const FfCatalogue* All = Game.Library().catalogue(Game.Client());
	const auto Name = [All](int32 Item)
	{
		return All && Item >= 0 && Item < int32(All->item_count) ? FString(UTF8_TO_TCHAR(All->items[Item].name)) : FString();
	};
	const FString Press = FString::Printf(TEXT("%s or %s"), *Key(TEXT("build_place")), *Key(TEXT("interact")));
	const FString Gets = Name(Hands.gathers);
	const FString Lacks = Name(Hands.lacks_tool);
	// Without the right tool only sticks or loose stones come off: say which tool is missing, not only what one gets.
	return Lacks.IsEmpty() ? FString::Printf(TEXT("Hold %s  gather %s"), *Press, *Gets)
		: FString::Printf(TEXT("Hold %s  break off %s  ·  for more you need: %s"), *Press, *Gets, *Lacks);
}

FString AFFHands::Digging(UFFLinkSubsystem& Game, const FfFrame& Frame) const
{
	const FfCatalogue* All = Game.Library().catalogue(Game.Client());
	const bool bGathers = Frame.me.doing == FF_GATHERING || Frame.me.doing == FF_CHOPPING || Frame.me.doing == FF_MINING;
	if (!bGathers || !All || Dug < 0 || Dug >= int32(All->item_count))
	{
		return FString();
	}
	uint32 InBag = 0;
	for (const FfStack& Stack : MakeArrayView(Frame.slots, Frame.slot_count))
	{
		InBag += Stack.item == Dug ? Stack.amount : 0;
	}
	return FString::Printf(TEXT("Gathering %s  ·  %u in the bag  ·  let go to stop"), UTF8_TO_TCHAR(All->items[Dug].name), InBag);
}

void AFFHands::Say(const FString& Text, bool bBad)
{
	Now.Hint = Text;
	Now.bHintIsBad = bBad;
	SaidUntil = Clock + SaidFor;
}

FString AFFHands::Lacking(UFFLinkSubsystem& Game, const FfFrame& Frame, const FfLook& Look) const
{
	const FfCatalogue* All = Game.Library().catalogue(Game.Client());
	if (!All || Look.cost_count == 0)
	{
		return FString();
	}
	// Of all that is planned, only what the bag lacks.
	TArray<FString> Parts;
	for (const FfStack& Cost : MakeArrayView(Look.cost, Look.cost_count))
	{
		if (Cost.item < 0 || Cost.item >= int32(All->item_count))
		{
			continue;
		}
		uint32 InBag = 0;
		for (const FfStack& Stack : MakeArrayView(Frame.slots, Frame.slot_count))
		{
			InBag += Stack.item == Cost.item ? Stack.amount : 0;
		}
		if (InBag < Cost.amount)
		{
			Parts.Add(FString::Printf(TEXT("%s %u %u"), UTF8_TO_TCHAR(All->items[Cost.item].key), Cost.amount, InBag));
		}
	}
	if (Parts.IsEmpty())
	{
		return FString();
	}
	// The menus draw these goods as pictures, see `needed` in crates/menus/src/screens/hud.rs.
	return TEXT("needs: ") + FString::Join(Parts, TEXT(" "));
}

void AFFHands::Help(UFFLinkSubsystem& Game, const FfFrame& Frame, const FfHands& Hands)
{
	if (Clock < SaidUntil)
	{
		return;
	}
	const FfLook& Look = *Hands.look;
	Now.Hint.Reset();
	Now.bHintIsBad = false;
	if (HomeAt > Clock)
	{
		Now.Hint = FString::Printf(TEXT("Going home in %d s  ·  stand still"), FMath::CeilToInt32(HomeAt - Clock));
		return;
	}
	if (Hands.use_would == FF_USE_FETCH)
	{
		Now.Hint = FString::Printf(TEXT("%s  take what this needs"), *Key(TEXT("interact")));
		return;
	}
	const int32 Left = int32(Hands.left_count + Hands.going_count);
	if ((Hands.list == FF_NOTHING || Hands.list == FF_SECTION) && Left > 0 && Hands.left_why != FF_OK)
	{
		Now.Hint = FString::Printf(TEXT("%d still to come  ·  %s"), Left, *Why(Hands.left_why));
		if (Hands.list == FF_NOTHING)
		{
			Now.Hint += FString::Printf(TEXT("  ·  %s leaves them"), *Key(TEXT("build_cancel")));
		}
		return;
	}
	if (Hands.list == FF_COPIER)
	{
		Now.Hint = Look.marked_count > 0
			? FString::Printf(TEXT("Copies %d  ·  %s add  ·  %s move  ·  %s take away"),
				int32(Look.marked_count), *Key(TEXT("build_many")), *Key(TEXT("build_pick")), *Key(TEXT("build_remove")))
			: TEXT("Click or pull over what to copy");
		return;
	}
	if (Hands.list == FF_NOTHING)
	{
		if (!DigLine.IsEmpty())
		{
			Now.Hint = DigLine;
			return;
		}
		// An outline tells what it still needs.
		if (Hands.use_would == FF_USE_FIT && Look.why == FF_NOT_ENOUGH_ITEMS)
		{
			Now.Hint = Lacking(Game, Frame, Look);
			Now.bHintIsBad = true;
			return;
		}
		if (Hands.use_would == FF_USE_GATHER)
		{
			Now.Hint = Gathering(Game, Hands);
			return;
		}
		if (Hands.use_would == FF_USE_PICK_FIND)
		{
			Now.Hint = FString::Printf(TEXT("%s or %s  pick it up"), *Key(TEXT("build_place")), *Key(TEXT("interact")));
			return;
		}
		const TCHAR* Use = Hands.use_would == FF_USE_OPEN ? TEXT("open")
			: Hands.use_would == FF_USE_GET_ON ? TEXT("get on  ·  click: what it carries")
			: Hands.use_would == FF_USE_GET_OFF ? TEXT("get off")
			: Hands.use_would == FF_USE_HEEL ? TEXT("come with me  ·  click: what it carries")
			: Hands.use_would == FF_USE_STAY ? TEXT("stay here  ·  click: what it carries")
			: Hands.use_would == FF_USE_WIND ? TEXT("wind it up  ·  click: what it carries")
			: Hands.use_would == FF_USE_STEAL ? TEXT("take the key part")
			: Hands.use_would == FF_USE_STRIKE ? TEXT("strike")
			: Hands.use_would == FF_USE_DROP ? TEXT("put the key part down")
			: Hands.use_would == FF_USE_PICK_UP ? TEXT("take up the key part")
			: Hands.use_would == FF_USE_BEAT ? TEXT("work on it with your raid tool")
			: Hands.use_would == FF_USE_CLIMB ? TEXT("climb over")
			: Hands.use_would == FF_USE_FIT ? TEXT("hold: fit the parts")
			: Hands.use_would == FF_USE_HAMMER ? TEXT("hammer it together")
			: Hands.use_would == FF_USE_HEAVE ? TEXT("hold: heave it up")
			: Hands.use_would == FF_USE_HEAVE_BEAST ? TEXT("hold: heave it up with the horse or cart")
			: Hands.use_would == FF_USE_HEAVE_CRANE ? TEXT("hold: heave it up with the crane")
			: Hands.use_would == FF_USE_HEAVE_TOGETHER ? TEXT("heave together")
			: Hands.use_would == FF_USE_BANDAGE ? TEXT("treat their wounds  ·  stand still")
			: Hands.use_would == FF_USE_FLOOD ? TEXT("open the gate")
			: Hands.use_would == FF_USE_DRIVE ? TEXT("let the logs go down the river")
			: Hands.use_would == FF_USE_QUENCH ? TEXT("throw cold water")
			: Hands.use_would == FF_USE_ROB ? TEXT("rob the cart")
			: Hands.use_would == FF_USE_REPAIR ? TEXT("mend")
			: Hands.use_would == FF_USE_DECOY ? TEXT("put in the false key part")
			: Hands.use_would == FF_USE_LEAVE ? TEXT("leave  ·  stand still")
			: Hands.use_would == FF_USE_CAGE_DOWN ? TEXT("ride the cage down")
			: Hands.use_would == FF_USE_CAGE_UP ? TEXT("ride the cage up")
			: Hands.use_would == FF_USE_TEACH ? TEXT("show it a round of work")
			: Hands.use_would == FF_USE_LEARNT ? TEXT("that is the whole round")
			: Hands.use_would == FF_USE_LEAD ? TEXT("offer a bale of fodder")
			: Hands.use_would == FF_USE_TAME ? TEXT("offer 5 bales of fodder")
			: Hands.use_would == FF_USE_TURN_HOUR ? TEXT("hold: early night")
			: Hands.use_would == FF_USE_HOUR_RESTS ? TEXT("the great clock rests")
			: Hands.use_would == FF_USE_DRINK ? TEXT("drink from the water")
			: Hands.use_would == FF_USE_GIVE ? TEXT("hand over the goods")
			: Hands.use_would == FF_USE_CRANK ? TEXT("hold: turn the crank")
			: Hands.use_would == FF_USE_LOOT ? TEXT("take what is in the chest")
			: Hands.use_would == FF_USE_TAKE ? TEXT("take the goods off the belt")
			: Hands.use_would == FF_USE_KNOCK ? TEXT("knock on the floor")
			: Hands.use_would == FF_USE_DIG ? TEXT("dig a hidden cellar")
			: Hands.use_would == FF_USE_WIND_GUARD ? TEXT("wind it up")
			: Hands.use_would == FF_USE_LET_GO ? TEXT("let go of the spider")
			: Hands.use_would == FF_USE_CATCH ? TEXT("catch the clockwork spider")
			: Hands.use_would == FF_USE_TAKE_APART ? TEXT("take the spider apart")
			: Hands.use_would == FF_USE_PICK_UP_SPIDER ? TEXT("take the clockwork spider back")
			: nullptr;
		if (Use)
		{
			Now.Hint = FString::Printf(TEXT("%s  %s"), *Key(TEXT("interact")), Use);
			if (Hands.use_would == FF_USE_TURN_HOUR)
			{
				Now.Hint += FString::Printf(TEXT("  ·  %s, hold: a storm"), *Key(TEXT("build_raise")));
			}
			return;
		}
		return;
	}
	if (Hands.list == FF_REMOVER)
	{
		Now.Hint = TEXT("Hold the button to take away");
		if (Look.marked_count > 1)
		{
			Now.Hint += FString::Printf(TEXT("  ·  %d"), int32(Look.marked_count));
		}
		else if (Look.marked_count == 0)
		{
			Now.Hint += TEXT("  ·  pull to mark an area");
		}
		Now.Hint += FString::Printf(TEXT("  ·  %s picks more  ·  %s done"), *Key(TEXT("build_many")), *Key(TEXT("build_remove")));
		return;
	}
	if (Look.ghost == FF_NO_GHOST)
	{
		return;
	}
	if (Look.why != FF_OK)
	{
		const FString Missing = Look.why == FF_NOT_ENOUGH_ITEMS ? Lacking(Game, Frame, Look) : FString();
		Now.Hint = Missing.IsEmpty() ? Why(Look.why) : Missing;
		if (Look.why == FF_TOO_STEEP && Look.steep_mm)
		{
			// The mark in the sketch shows where.
			const double By = FMath::Abs(Look.steep_mm) / 1000.0, Most = FMath::Abs(Look.steep_most_mm) / 1000.0;
			Now.Hint = Look.steep_mm > 0
				? FString::Printf(TEXT("Too steep: at the mark the ground rises %.1f m into it, %.1f m at most"), By, Most)
				: FString::Printf(TEXT("Too steep: at the mark the ground lies %.1f m below it, %.1f m at most"), By, Most);
		}
		if (Look.why == FF_TURNS_BACK && Look.bend == 2)
		{
			Now.Hint = TEXT("It would run back over itself at the mark. The small ring shows the nearest end that works");
		}
		else if (Look.why == FF_TURNS_BACK && Look.bend)
		{
			Now.Hint = TEXT("It would run back over itself at the mark");
		}
		if (Look.why == FF_BLOCKED && Look.leans == 1)
		{
			Now.Hint = TEXT("A tree or rock stands here");
		}
		Now.bHintIsBad = true;
	}
	else if (Look.leans)
	{
		Now.Hint = Look.leans == 1
			? TEXT("This clears the tree or rock in its place, and you get nothing for it")
			: TEXT("Anyone can take the tree or rock beside it. A stump stays");
	}
	else if (Look.ghost == FF_GHOST_LINE)
	{
		if (Look.point_count < 2)
		{
			Now.Hint = TEXT("Click an opening to start");
			return;
		}
		if (Look.ready && !Look.from.entity)
		{
			// Over a belt that stands: it is laid anew.
			Now.Hint = FString::Printf(TEXT("Click to replace this one  ·  %s the whole line"), *Key(TEXT("build_many")));
			return;
		}
		double Length = 0.0;
		for (size_t I = 1; I < Look.point_count; ++I)
		{
			Length += FVector::Dist(FFPlace::Vector(Look.points[I - 1]), FFPlace::Vector(Look.points[I]));
		}
		Now.Hint = FString::Printf(TEXT("%s  ·  %.0f m"),
			Look.ready ? TEXT("Click to connect") : TEXT("Click an opening or a corner"), FFPlace::Metres(Length));
		const FfBuildable* Line = Buildable(Look.list, Look.id);
		if (Line && (Line->sort == FF_BELT || Line->sort == FF_LIFT) && Line->per_minute)
		{
			Now.Hint += FString::Printf(TEXT("  ·  carries %u a minute"), Line->per_minute);
		}
		if (Look.ready)
		{
			Now.Hint += FString::Printf(TEXT("  ·  %s the whole row"), *Key(TEXT("build_many")));
		}
	}
	else if (Look.ghost == FF_GHOST_MARK && Hands.list == FF_TRANSPORT && Look.point_count == 2)
	{
		Now.Hint = FString::Printf(TEXT("Let go to lay %d anew"), int32(Look.marked_count));
	}
	else if (Look.ghost == FF_GHOST_MARK)
	{
		// Belts that are laid anew, or machines that are set like the one in hand.
		Now.Hint = FString::Printf(TEXT("Click to change %d  ·  %s all"),
			int32(Look.marked_count), *Key(TEXT("build_many")));
	}
	else if (Hands.kept)
	{
		Now.Hint = FString::Printf(TEXT("Arrows and %s / %s move it  ·  %s lets go"),
			*Key(TEXT("build_raise")), *Key(TEXT("build_lower")), *Key(TEXT("build_lock")));
	}
	else if (Look.point_count > 1)
	{
		Now.Hint = FString::Printf(TEXT("%d pieces%s"), int32(Look.point_count),
			Look.list == FF_STRUCTURE ? TEXT("") : TEXT("  ·  Wheel: closer or farther apart"));
	}
	else if (Look.ghost == FF_GHOST_SECTION && Look.marked_count > 0)
	{
		// What is being moved, with the lines that hang on it. A line that finds no way is taken down.
		int32 Hanging = 0;
		for (const uint32 Entity : MakeArrayView(Look.marked, Look.marked_count))
		{
			const FStanding* One = Standing.Find(Entity);
			Hanging += One && One->Points.Num() > 1 ? 1 : 0;
		}
		for (const FfPiece& Piece : MakeArrayView(Look.pieces, Look.piece_count))
		{
			Hanging -= Piece.point_count > 1 ? 1 : 0;
		}
		Now.Hint = FString::Printf(TEXT("Click to set it down  ·  %s turn  ·  %s leave it"),
			*Key(TEXT("build_rotate")), *Key(TEXT("build_cancel")));
		if (Hanging > 0)
		{
			Now.Hint += FString::Printf(TEXT("  ·  %d can't come along"), Hanging);
		}
	}
	else if (Look.ghost == FF_GHOST_SECTION && Hands.list == FF_TRANSPORT && Now.Held.Key == TEXT("line"))
	{
		Now.Hint = FString::Printf(TEXT("Click to connect %d at once  ·  let go of %s for only one"),
			int32(Look.piece_count), *Key(TEXT("build_many")));
	}
	else if (Look.ghost == FF_GHOST_SECTION && Hands.list != FF_SECTION)
	{
		Now.Hint = FString::Printf(TEXT("%d pieces, what fits joins by itself  ·  %s: only the thing  ·  Pull for a row, wheel for the room between"),
			int32(Look.piece_count), *Key(TEXT("build_many")));
	}
	else if (Look.ghost == FF_GHOST_SECTION)
	{
		Now.Hint = FString::Printf(TEXT("%d pieces  ·  Pull to repeat it  ·  %s turn  ·  %s keep in place  ·  Wheel height"),
			int32(Look.piece_count), *Key(TEXT("build_rotate")), *Key(TEXT("build_lock")));
	}
	else
	{
		Now.Hint = FString::Printf(TEXT("%s turn  ·  %s keep in place  ·  Wheel height  ·  %s fine grid"),
			*Key(TEXT("build_rotate")), *Key(TEXT("build_lock")), *Key(TEXT("build_grid")));
	}
}

void AFFHands::DrawPorts(FSketch& Sketch, const FfBuildable& Kind) const
{
	for (const FfOpening& Port : MakeArrayView(Kind.ports, Kind.port_count))
	{
		const FVector At = Own(Port.pos);
		const FVector Way = FFPlace::Vector(Port.way).GetSafeNormal();
		Sketch.Colour = Port.out ? GoingOut : Into;
		Sketch.Arrow(Port.out ? At + Way * 8.0 : At + Way * 68.0, Port.out ? Way : -Way);
	}
}

void AFFHands::DrawStanding(FSketch& Sketch, const FStanding& One) const
{
	const FfBuildable* Kind = Buildable(One.List, One.Id);
	if (!Kind)
	{
		return;
	}
	UStaticMesh* Model = Sketch.Models.Num() < ModelsMost ? Shape(Kind) : nullptr;
	if (One.Points.Num() > 1)
	{
		DrawLine(Sketch, One.Points, Kind, !Model);
	}
	else if (Model)
	{
		Sketch.Models.Add({Model, FTransform(Quarters(One.Turn), One.Place)});
	}
	else
	{
		// A finger wider than the thing itself, or the lines would lie inside its walls.
		Sketch.Box(FTransform(Quarters(One.Turn), One.Place), Half(Kind->extent) + 2.0);
	}
}

void AFFHands::DrawPieces(FSketch& Sketch, TConstArrayView<FfPiece> Pieces, const FTransform& Place, bool bAsLines) const
{
	for (const FfPiece& Piece : Pieces)
	{
		const FfBuildable* Kind = Buildable(Piece.list, Piece.id);
		UStaticMesh* Model = bAsLines || Sketch.Models.Num() >= ModelsMost ? nullptr : Shape(Kind);
		if (Piece.point_count > 1)
		{
			TArray<FVector> Points;
			for (const FfPos& Corner : MakeArrayView(Piece.points, Piece.point_count))
			{
				Points.Add(Place.InverseTransformPosition(FFPlace::Vector(Corner)).GridSnap(0.1));
			}
			DrawLine(Sketch, Points, Kind, bAsLines);
		}
		else
		{
			const FQuat Turn = Place.InverseTransformRotation(Quarters(Piece.turn).Quaternion());
			Sketch.Thing(FTransform(Turn, Place.InverseTransformPosition(FFPlace::Vector(Piece.pos)).GridSnap(0.1)), Half(Piece.extent), Model);
		}
	}
}

void AFFHands::DrawWay(FSketch& Sketch, TConstArrayView<FVector> Points, const FfLook& Look, const FfBuildable* Kind) const
{
	// A shaft turns, but nothing runs along it. Before an opening is caught there is no saying which way it goes.
	const FStanding* Start = Look.from.entity ? Standing.Find(Look.from.entity) : nullptr;
	const FfBuildable* From = Start ? Buildable(Start->List, Start->Id) : nullptr;
	if (!Kind || Kind->sort == FF_SHAFT || !From || Look.from.port >= From->port_count)
	{
		return;
	}
	// Goods run from an exit. A line begun at an entrance is filled from its other end.
	DrawArrows(Sketch, Points, !From->ports[Look.from.port].out);
}

void AFFHands::DrawArrows(FSketch& Sketch, TConstArrayView<FVector> Points, bool bBack) const
{
	// Builder's centimetres between two arrows, and the most there are.
	constexpr double Apart = 300.0;
	constexpr int32 Most = 12;
	double Whole = 0.0;
	for (int32 I = 1; I < Points.Num(); ++I)
	{
		Whole += FVector::Dist(Points[I - 1], Points[I]);
	}
	const int32 Count = FMath::Clamp(FMath::RoundToInt32(Whole / Apart), Whole > 1.0 ? 1 : 0, Most);
	double Passed = 0.0;
	int32 Next = 0;
	for (int32 I = 1; I < Points.Num() && Next < Count; ++I)
	{
		const double Long = FVector::Dist(Points[I - 1], Points[I]);
		const FVector Way = (Points[I] - Points[I - 1]).GetSafeNormal() * (bBack ? -1.0 : 1.0);
		for (double At = Whole * (Next + 0.5) / Count; Next < Count && At <= Passed + Long; At = Whole * (Next + 0.5) / Count)
		{
			const FVector On = FMath::Lerp(Points[I - 1], Points[I], Long > 0.0 ? (At - Passed) / Long : 0.0);
			Sketch.Arrow(On - Way * 30.0 + FVector(0.0, 0.0, 45.0), Way);
			++Next;
		}
		Passed += Long;
	}
}

void AFFHands::DrawLooked(FSketch& Sketch, const FfLook& Look, FTransform& Place) const
{
	// Which way a belt or pipe that stands runs, and which openings of a splitter or sorter give and take.
	const FStanding* One = Look.entity ? Standing.Find(Look.entity) : nullptr;
	const FfBuildable* Kind = One ? Buildable(One->List, One->Id) : nullptr;
	if (!Kind)
	{
		return;
	}
	Sketch.Colour = Good;
	if (One->Points.Num() > 1)
	{
		if (Kind->sort == FF_BELT || Kind->sort == FF_LIFT || Kind->sort == FF_PIPE)
		{
			Place = Stand(One->Points[0]);
			DrawArrows(Sketch, One->From(One->Points[0]).Points, false);
		}
	}
	else if (Kind->sort == FF_SPLITTER || Kind->sort == FF_MERGER || Kind->sort == FF_SORTER)
	{
		Place = Stand(One->Place, Quarters(One->Turn));
		DrawPorts(Sketch, *Kind);
	}
}

void AFFHands::DrawFooting(FSketch& Sketch, const FfLook& Look, const FTransform& Place) const
{
	// The openings before it had colours of their own.
	Sketch.Colour = Look.why == FF_OK ? Good : Bad;
	const FQuat Upright = Place.InverseTransformRotation(FQuat::Identity);
	for (const FfFoot& Foot : MakeArrayView(Look.feet, Look.foot_count))
	{
		// The same two models, and the same height between them, as in crates/client-lib/src/feet.rs.
		const bool bPost = Foot.high_mm >= 500;
		const FVector At = Place.InverseTransformPosition(FFPlace::Vector(Foot.pos)).GridSnap(0.1);
		const double High = Foot.high_mm / 10.0;
		UStaticMesh* Model = Sketch.Models.Num() < ModelsMost ? Shape(FString(bPost ? TEXT("machine_post") : TEXT("machine_foot"))) : nullptr;
		if (Model)
		{
			Sketch.Models.Add({Model, FTransform(Upright, At, FVector(1.0, 1.0, High / (bPost ? 100.0 : 25.0)))});
		}
		else
		{
			Sketch.Rod(At, At + FVector(0.0, 0.0, High), Thick);
		}
	}
	if (Look.why == FF_TOO_STEEP && Look.steep_mm)
	{
		// From the worst place of the land to the underside.
		const FVector At = Place.InverseTransformPosition(FFPlace::Vector(Look.steep)).GridSnap(0.1);
		Sketch.Ring(At);
		Sketch.Rod(At, At - FVector(0.0, 0.0, Look.steep_mm / 10.0), 2.0 * Thick);
	}
	if (Look.why == FF_TURNS_BACK && Look.bend)
	{
		// A post at the corner that can't be built, and a ring where the line could end.
		const FVector At = Place.InverseTransformPosition(FFPlace::Vector(Look.bend_at)).GridSnap(0.1);
		Sketch.Ring(At);
		Sketch.Rod(At, At + FVector(0.0, 0.0, 100.0), 2.0 * Thick);
		if (Look.bend == 2)
		{
			Sketch.Ring(Place.InverseTransformPosition(FFPlace::Vector(Look.bend_end)).GridSnap(0.1));
		}
	}
}

void AFFHands::Draw(const FfHands& Hands, double Seconds)
{
	const FfLook& Look = *Hands.look;
	FSketch Sketch;
	Sketch.Colour = Look.ghost == FF_GHOST_MARK && Hands.list == FF_REMOVER ? Going
		: Hands.list == FF_COPIER || Look.why == FF_OK ? Good : Bad;
	const int32 Mark = Look.ghost == FF_GHOST_MARK ? (Hands.list == FF_REMOVER ? MarkGoing : MarkCopied) : Look.why == FF_OK || Hands.list == FF_COPIER ? MarkGood : MarkBad;
	FTransform Place = FTransform::Identity;
	bool bGlides = false;
	const FfBuildable* Kind = Buildable(Look.list, Look.id);

	if (Look.ghost == FF_NO_GHOST && Hands.list == FF_NOTHING)
	{
		DrawLooked(Sketch, Look, Place);
	}

	switch (Look.ghost)
	{
	case FF_GHOST_BLOCK:
		// A sketch in its own space, so that moving and turning it makes nothing anew.
		Place = Stand(FFPlace::Vector(Look.pos), Quarters(Look.turn));
		bGlides = true;
		for (const FfPos& Piece : MakeArrayView(Look.points, Look.point_count))
		{
			Sketch.Thing(FTransform(Place.InverseTransformPosition(FFPlace::Vector(Piece)).GridSnap(0.1)), Half(Look.extent),
				Sketch.Models.Num() < ModelsMost ? Shape(Kind) : nullptr);
		}
		if (Kind)
		{
			DrawPorts(Sketch, *Kind);
		}
		// What stands in its way is boxed in the same red.
		for (const uint32 Entity : MakeArrayView(Look.marked, Look.marked_count))
		{
			const FStanding* One = Standing.Find(Entity);
			const FfBuildable* Blocker = One && One->Points.Num() <= 1 ? Buildable(One->List, One->Id) : nullptr;
			if (Blocker)
			{
				const FQuat Turn = Place.InverseTransformRotation(Quarters(One->Turn).Quaternion());
				Sketch.Box(FTransform(Turn, Place.InverseTransformPosition(One->Place).GridSnap(0.1)), Half(Blocker->extent) + 2.0);
			}
		}
		break;
	case FF_GHOST_LINE:
	{
		TArray<FVector> Points;
		for (const FfPos& Corner : MakeArrayView(Look.points, Look.point_count))
		{
			Points.Add(FFPlace::Vector(Corner));
		}
		if (Points.IsEmpty())
		{
			break;
		}
		// Relative to its start: single numbers are not exact enough so far from the middle.
		Place = Stand(Points[0]);
		for (int32 I = Points.Num() - 1; I >= 0; --I)
		{
			Points[I] = (Points[I] - Points[0]) * FFPlace::Scale();
		}
		DrawLine(Sketch, Points, Kind, false);
		DrawWay(Sketch, Points, Look, Kind);
		Sketch.Colour = Caught;
		if (Look.from.entity || Points.Num() == 1)
		{
			Sketch.Ring(Points[0]);
		}
		if (Look.to.entity)
		{
			Sketch.Ring(Points.Last());
		}
		break;
	}
	case FF_GHOST_SECTION:
		Place = Stand(FFPlace::Vector(Look.pos), Quarters(Look.turn));
		bGlides = true;
		DrawPieces(Sketch, MakeArrayView(Look.pieces, Look.piece_count), Place, false);
		break;
	case FF_GHOST_MARK:
		if (Look.point_count == 2)
		{
			// The area pulled open so far, a hand above the ground.
			const FVector A = FFPlace::Vector(Look.points[0]), B = (FFPlace::Vector(Look.points[1]) - A) * FFPlace::Scale();
			Place = Stand(A);
			const FVector Corners[] = {{0.0, 0.0, 10.0}, {B.X, 0.0, 10.0}, {B.X, B.Y, 10.0}, {0.0, B.Y, 10.0}};
			for (int32 I = 0; I < 4; ++I)
			{
				Sketch.Rod(Corners[I], Corners[(I + 1) % 4], Thick);
			}
		}
		for (const uint32 Entity : MakeArrayView(Look.marked, Look.marked_count))
		{
			if (const FStanding* One = Standing.Find(Entity))
			{
				if (Sketch.IsEmpty())
				{
					Place = Stand(One->Place);
				}
				DrawStanding(Sketch, One->From(Place.GetLocation()));
			}
		}
		break;
	default:
		break;
	}

	DrawFooting(Sketch, Look, Place);

	// Grass gives way to it. Not to lines: the box around one would lay down half a meadow.
	if (UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>())
	{
		const auto Fill = [Link](const FfPos& At, const FfPos& Extent, uint32 Turn)
		{
			// The place is the middle of its floor.
			const FVector Side = Half(Extent);
			Link->Site += FBox(FVector(-Side.X, -Side.Y, 0.0), FVector(Side.X, Side.Y, 2.0 * Side.Z)).TransformBy(Stand(FFPlace::Vector(At), Quarters(Turn)));
		};
		if (Look.ghost == FF_GHOST_BLOCK)
		{
			for (const FfPos& Piece : MakeArrayView(Look.points, Look.point_count))
			{
				Fill(Piece, Look.extent, Look.turn);
			}
		}
		else if (Look.ghost == FF_GHOST_SECTION)
		{
			for (const FfPiece& Piece : MakeArrayView(Look.pieces, Look.piece_count))
			{
				if (!Piece.point_count)
				{
					Fill(Piece.pos, Piece.extent, Piece.turn);
				}
			}
		}
	}

	// Kept, because the click that places it comes in a later frame. Lines stand at once.
	const bool bWouldPlace = Look.ready && Look.why == FF_OK && (Look.ghost == FF_GHOST_BLOCK || Look.ghost == FF_GHOST_SECTION);
	LastGhost = bWouldPlace ? Sketch : FSketch();
	LastPlace = Place;

	if (bWatches)
	{
		Sketch = FSketch();
	}

	DrawPlanned(Hands);

	const double Shaken = (Clock - ShookAt) / ShakeFor;
	if (Shaken < 1.0)
	{
		const double Aside = ShakeFar * (1.0 - Shaken) * FMath::Sin(Shaken * ShakeSwings * UE_DOUBLE_PI);
		const FVector Off = Place.InverseTransformVectorNoScale(ShakeSide) * Aside;
		for (FTransform& Rod : Sketch.Rods)
		{
			Rod.AddToTranslation(Off);
		}
		for (FSketch::FModel& Model : Sketch.Models)
		{
			Model.Where.AddToTranslation(Off);
		}
	}

	const bool bWas = bVisible;
	bVisible = !Sketch.IsEmpty();
	if (bVisible != bWas)
	{
		Rods->SetVisibility(bVisible);
	}
	if (!bVisible)
	{
		Clear(Held);
		return;
	}

	const FTransform Old = GetActorTransform();
	SetActorScale3D(Place.GetScale3D());
	if (bGlides && bWas && FVector::Dist(Old.GetLocation(), Place.GetLocation()) < GlideMost * FFPlace::Built())
	{
		const double Part = 1.0 - FMath::Exp(-Seconds / Glide);
		SetActorLocationAndRotation(FMath::Lerp(Old.GetLocation(), Place.GetLocation(), Part),
			FQuat::Slerp(Old.GetRotation(), Place.GetRotation(), Part));
	}
	else
	{
		SetActorLocationAndRotation(Place.GetLocation(), Place.GetRotation());
	}

	Put(*Rods, Sketch, Drawn);
	PutModels(Held, Sketch.Models, Mark, nullptr);
}

void AFFHands::DrawPlanned(const FfHands& Hands)
{
	const FfLook& Look = *Hands.look;
	// What is being moved is still where it was: it lights up there until it is set down.
	TConstArrayView<uint32> Moving;
	if (Look.ghost == FF_GHOST_SECTION)
	{
		Moving = MakeArrayView(Look.marked, Look.marked_count);
	}
	const TConstArrayView<uint32> Leaving = MakeArrayView(Hands.going, Hands.going_count);
	FSketch Sketch;
	FTransform Place = FTransform::Identity;
	if (Hands.left_count > 0)
	{
		Place = Stand(FFPlace::Vector(Hands.left[0].pos));
		Sketch.Colour = Coming;
		// The next ones only: drawing hundreds anew in every frame costs too much.
		DrawPieces(Sketch, MakeArrayView(Hands.left, FMath::Min<size_t>(Hands.left_count, 100)), Place, Hands.left_count > ModelsComing);
	}
	TArray<FSketch::FModel> Next = MoveTemp(Sketch.Models);
	Sketch.Models.Reset();
	const bool bAnyNext = !Next.IsEmpty();
	Sketch.Colour = Going;
	for (const TConstArrayView<uint32> Those : {Leaving, Moving})
	{
		for (const uint32 Entity : Those)
		{
			if (const FStanding* One = Standing.Find(Entity))
			{
				if (Sketch.IsEmpty() && !bAnyNext)
				{
					Place = Stand(One->Place);
				}
				DrawStanding(Sketch, One->From(Place.GetLocation()));
			}
		}
	}
	PutModels(ToCome, Next, MarkComing, &Place);
	PutModels(ToGo, Sketch.Models, MarkGoing, &Place);
	Planned->SetVisibility(!Sketch.Rods.IsEmpty());
	if (!Sketch.Rods.IsEmpty())
	{
		Planned->SetWorldLocation(Place.GetLocation());
		Planned->SetWorldScale3D(Place.GetScale3D());
		Put(*Planned, Sketch, DrawnPlanned);
	}
}

void AFFHands::Put(UInstancedStaticMeshComponent& Copies, const FSketch& Sketch, TArray<float>& Before)
{
	TArray<float> Same = Sketch.Numbers;
	for (const FTransform& Rod : Sketch.Rods)
	{
		NoteDown(Same, Rod);
	}
	if (Same == Before)
	{
		return;
	}
	Before = MoveTemp(Same);
	Copies.ClearInstances();
	Copies.AddInstances(Sketch.Rods, false);
	for (int32 I = 0; I < Sketch.Rods.Num(); ++I)
	{
		Copies.SetCustomData(I, MakeArrayView(&Sketch.Numbers[I * 4], 4), I == Sketch.Rods.Num() - 1);
	}
}

void AFFHands::Clear(FFFOutline& Which)
{
	for (const TPair<TObjectPtr<UStaticMesh>, TObjectPtr<UInstancedStaticMeshComponent>>& One : Which.Copies)
	{
		if (One.Value)
		{
			One.Value->DestroyComponent();
		}
	}
	Which = FFFOutline();
}

void AFFHands::PutModels(FFFOutline& Lit, TConstArrayView<FSketch::FModel> Models, int32 Mark, const FTransform* Stays)
{
	if (!Ghost || Models.IsEmpty())
	{
		Clear(Lit);
		return;
	}
	TArray<float> Same;
	TArray<const UStaticMesh*> Which;
	if (Stays)
	{
		NoteDown(Same, *Stays);
	}
	for (const FSketch::FModel& Model : Models)
	{
		Which.Add(Model.Mesh);
		NoteDown(Same, Model.Where);
		Same.Append(Model.Slants, 2);
	}
	if (Mark != Lit.Mark)
	{
		Lit.Mark = Mark;
		for (const TPair<TObjectPtr<UStaticMesh>, TObjectPtr<UInstancedStaticMeshComponent>>& One : Lit.Copies)
		{
			One.Value->SetCustomDepthStencilValue(Mark);
		}
	}
	if (Same == Lit.Drawn && Which == Lit.Shapes)
	{
		return;
	}
	Lit.Drawn = MoveTemp(Same);
	Lit.Shapes = MoveTemp(Which);
	TMap<UStaticMesh*, TArray<FTransform>> Places;
	TMap<UStaticMesh*, TArray<float>> Slants;
	for (const FSketch::FModel& Model : Models)
	{
		Places.FindOrAdd(Model.Mesh).Add(Model.Where);
		Slants.FindOrAdd(Model.Mesh).Append(Model.Slants, 2);
	}
	// Another thing in hand has other models: those of the last one go.
	for (auto Old = Lit.Copies.CreateIterator(); Old; ++Old)
	{
		if (!Places.Contains(Old.Key().Get()))
		{
			Old.Value()->DestroyComponent();
			Old.RemoveCurrent();
		}
	}
	for (const TPair<UStaticMesh*, TArray<FTransform>>& Of : Places)
	{
		TObjectPtr<UInstancedStaticMeshComponent>& Copies = Lit.Copies.FindOrAdd(Of.Key);
		if (!Copies)
		{
			Copies = NewObject<UInstancedStaticMeshComponent>(this);
			if (Stays)
			{
				StandAlone(*Copies, Rods);
			}
			else
			{
				Copies->SetupAttachment(Rods);
			}
			NeverInTheWay(*Copies);
			Copies->SetNumCustomDataFloats(2);
			Copies->SetStaticMesh(Of.Key);
			for (int32 Slot = 0; Slot < Copies->GetNumMaterials(); ++Slot)
			{
				Copies->SetMaterial(Slot, Ghost);
			}
			// Only M_Outline sees them.
			Copies->SetRenderInMainPass(false);
			Copies->SetRenderInDepthPass(false);
			Copies->SetRenderCustomDepth(true);
			Copies->SetCustomDepthStencilValue(Mark);
			Copies->RegisterComponent();
		}
		if (Stays)
		{
			Copies->SetWorldTransform(*Stays);
		}
		// Of many copies the finest parts can't be seen.
		const int32 Level = Of.Value.Num() <= NearCopies ? 0 : Of.Value.Num() <= MiddleCopies ? 2 : 3;
		Copies->SetForcedLodModel(FMath::Min(Level, Of.Key->GetNumLODs()));
		Copies->ClearInstances();
		Copies->AddInstances(Of.Value, false);
		for (int32 I = 0; I < Of.Value.Num(); ++I)
		{
			Copies->SetCustomData(I, MakeArrayView(&Slants[Of.Key][I * 2], 2), I == Of.Value.Num() - 1);
		}
	}
}

void AFFHands::StartRising()
{
	if (LastGhost.Models.IsEmpty())
	{
		return;
	}
	if (Rising.Num() >= RisingMost)
	{
		Clear(Rising[0]);
		Rising.RemoveAt(0);
	}
	FFFOutline& New = Rising.AddDefaulted_GetRef();
	PutModels(New, LastGhost.Models, MarkRising, &LastPlace);
	New.Until = Clock + RisesFor;
	bWatches = true;
	WatchedHeld = Now.Held;
	WatchedFrom = EyesNow;
	WatchedWay = WayNow;
	// One outline for one placing.
	LastGhost = FSketch();
}

void AFFHands::EndRising()
{
	for (int32 I = Rising.Num() - 1; I >= 0; --I)
	{
		if (Rising[I].Until <= Clock)
		{
			Clear(Rising[I]);
			Rising.RemoveAt(I);
		}
	}
}
