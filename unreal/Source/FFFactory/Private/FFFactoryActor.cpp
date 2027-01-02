#include "FFFactory.h"

#include "Algo/AnyOf.h"
#include "Components/InstancedStaticMeshComponent.h"
#include "Components/PointLightComponent.h"
#include "Engine/GameInstance.h"
#include "Engine/StaticMesh.h"
#include "Engine/World.h"
#include "FFFactoryModels.h"
#include "FFFactorySample.h"
#include "FFLinkSubsystem.h"
#include "GameFramework/PlayerController.h"
#include "Kismet/KismetMaterialLibrary.h"
#include "Materials/MaterialParameterCollection.h"
#include "Misc/CommandLine.h"
#include "ff_draw.h"

DEFINE_LOG_CATEGORY_STATIC(LogFFFactory, Log, All);

DECLARE_STATS_GROUP(TEXT("FFFactory"), STATGROUP_FFFactory, STATCAT_Advanced);
DECLARE_CYCLE_STAT(TEXT("Batches"), STAT_FFFactoryBatches, STATGROUP_FFFactory);
DECLARE_CYCLE_STAT(TEXT("Goods"), STAT_FFFactoryGoods, STATGROUP_FFFactory);
DECLARE_DWORD_COUNTER_STAT(TEXT("Goods shown"), STAT_FFFactoryGoodsShown, STATGROUP_FFFactory);
DECLARE_DWORD_COUNTER_STAT(TEXT("Batches changed"), STAT_FFFactoryChanged, STATGROUP_FFFactory);

static TAutoConsoleVariable<int32> ShadowReach(TEXT("ff.Factory.MovingShadows"), 40,
	TEXT("Up to how many metres the parts of machines move in their shadows too."), ECVF_Scalability);
static TAutoConsoleVariable<int32> GoodsShadowReach(TEXT("ff.Factory.GoodsShadows"), 20,
	TEXT("Up to how many metres goods on belts throw a shadow."), ECVF_Scalability);
static TAutoConsoleVariable<int32> FireShadows(TEXT("ff.Factory.FireShadows"), 4,
	TEXT("So many of the nearest fires throw shadows. The others light up only what is close to them."), ECVF_Scalability);

namespace
{
/** As in crates/drawing. */
constexpr double SquareSide = 6400.0;
/** Part of the distance that Make/factory.py gives each level of detail (SCREEN_SIZES). The newest machines have up to
 *  100,000 triangles close by and 9,000 on the next level, more than anybody sees from so far away. */
constexpr float LevelsWithin = .55f;
/** So many squares each way are drawn together when they are far, */
constexpr int32 FarSquares = 4;
/** and about so many copies of those are given again in one picture, unless something would be missing or there twice. */
constexpr int32 FarAtOnce = 10000;
/** A near square becomes far only this much further away. */
constexpr double FarAgain = 2000.0;
/** Parts of machines stand still beyond this, and fires and smoke are not drawn. */
constexpr int32 MovesWithin = 20000;
constexpr int32 EffectsWithin = 25000;
constexpr float LightsWithin = 6000.f;
/** The eye goes so far, in cm, before it is asked again which shadows move. */
constexpr double ShadowStep = 800.0;
constexpr int32 RoomStep = 256;
constexpr int32 MovedStep = 16;

/** Names in /Game/Made/Effects. */
const TPair<uint32, const TCHAR*> EffectNames[] = {{FF_DRAW_FIRE, TEXT("fire")}, {FF_DRAW_SMOKE, TEXT("smoke")},
	{FF_DRAW_STEAM, TEXT("steam")}, {FF_DRAW_SPARKS, TEXT("sparks")}, {FF_DRAW_DUST, TEXT("dust")}};

bool IsEffect(uint32 Kind)
{
	return Algo::AnyOf(EffectNames, [Kind](const TPair<uint32, const TCHAR*>& Each) { return Each.Key == Kind; });
}

/** Metres east, up, north to centimetres north, east, up, from the root of a view and in its size. */
FVector Place(const float* At)
{
	return FFPlace::Vector(FFPlace::FromLand(At[0], At[1], At[2]));
}

/** In the world. */
FVector InWorld(const FFFSizedView& In, const float* At)
{
	return In.Root->GetComponentTransform().TransformPosition(Place(At));
}

void TakeAway(TObjectPtr<UInstancedStaticMeshComponent>& Copies)
{
	if (Copies)
	{
		Copies->DestroyComponent();
		Copies = nullptr;
	}
}

uint64 KeyOf(uint32 Kind, uint32 Model, int32 East, int32 North)
{
	return uint64(Kind) << 60 | uint64(Model & 0xffff) << 44 | uint64(East & 0x3fffff) << 22 | uint64(North & 0x3fffff);
}

/** The large square that a square belongs to, by the same kind of number. */
uint64 FarKeyOf(uint64 Key, const FIntPoint& Square)
{
	return KeyOf(uint32(Key >> 60), uint32(Key >> 44) & 0xffff, FMath::FloorToInt32(double(Square.Y) / FarSquares), FMath::FloorToInt32(double(Square.X) / FarSquares));
}

FVector CornerOf(const FIntPoint& Square)
{
	return FVector(Square.X * SquareSide, Square.Y * SquareSide, 0.0);
}

/** Centimetres over the ground to the nearest place in a square. */
double AwayFrom(const FIntPoint& Square, const FVector& From)
{
	const FVector2D Low(Square.X * SquareSide, Square.Y * SquareSide);
	return FMath::Sqrt(FBox2D(Low, Low + FVector2D(SquareSide, SquareSide)).ComputeSquaredDistanceToPoint(FVector2D(From)));
}

/** Four numbers for each copy from First on. */
void SetNumbers(UInstancedStaticMeshComponent& Copies, int32 First, const TArray<float>& Numbers, bool bLast)
{
	const int32 Count = Numbers.Num() / 4;
	for (int32 i = 0; i < Count; ++i)
	{
		Copies.SetCustomData(First + i, MakeArrayView(&Numbers[i * 4], 4), bLast && i + 1 == Count);
	}
}

FQuat Facing(float Turn, float Rise)
{
	return FRotator(FMath::RadiansToDegrees(Rise), FMath::RadiansToDegrees(Turn), 0.0).Quaternion();
}

const FTransform NoCopy(FQuat::Identity, FVector::ZeroVector, FVector::ZeroVector);
}

AFFFactory::AFFFactory()
{
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.bStartWithTickEnabled = false;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
	RootComponent->SetMobility(EComponentMobility::Movable);
}

void AFFFactory::BeginPlay()
{
	Super::BeginPlay();
	Models = LoadObject<UFFFactoryModels>(nullptr, TEXT("/Game/Made/Factory/Models.Models"), nullptr, LOAD_NoWarn);
	if (!Models)
	{
		UE_LOG(LogFFFactory, Warning, TEXT("No machines and belts: run unreal/make.py models assets"));
		return;
	}
	for (const TPair<uint32, const TCHAR*>& Each : EffectNames)
	{
		const FString Path = FString::Printf(TEXT("/Game/Made/Effects/%s.%s"), Each.Value, Each.Value);
		if (UStaticMesh* Mesh = LoadObject<UStaticMesh>(nullptr, *Path, nullptr, LOAD_NoWarn))
		{
			Effects.Add(Each.Key, Mesh);
		}
		else
		{
			UE_LOG(LogFFFactory, Warning, TEXT("No %s from machines: run unreal/make.py models assets"), Each.Value);
		}
	}
	Snowed = LoadObject<UMaterialParameterCollection>(nullptr, TEXT("/Game/Made/Factory/Weather.Weather"), nullptr, LOAD_NoWarn);
	Air = LoadObject<UMaterialParameterCollection>(nullptr, TEXT("/Game/Made/Effects/Air.Air"), nullptr, LOAD_NoWarn);
	TellShapes();
	if (FCString::Stristr(FCommandLine::Get(), TEXT("-FFFactorySample")))
	{
		SetActorTickEnabled(true);
		return;
	}
#ifdef FF_CLIENT_DRAWS
	if (UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>())
	{
		if (Link->Client() && Link->Library().draw_models(Link->Client(), TCHAR_TO_UTF8(*Models->Marks)) != FF_OK)
		{
			UE_LOG(LogFFFactory, Error, TEXT("The client core can't read the marks of the models."));
			return;
		}
		Listening = Link->OnFrame.AddUObject(this, &AFFFactory::OnFrame);
	}
#endif
}

void AFFFactory::TellShapes() const
{
	UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	if (!Link)
	{
		return;
	}
	Link->Shapes.Reset();
	TArray<FString> Lines;
	Models->Marks.ParseIntoArrayLines(Lines);
	int32 Number = 0;
	for (const FString& Line : Lines)
	{
		TArray<FString> Words;
		if (Line.ParseIntoArrayWS(Words) > 1 && Words[0] == TEXT("model"))
		{
			if (Models->Models.IsValidIndex(Number) && Models->Models[Number])
			{
				Link->Shapes.Add(Words[1], Models->Models[Number]);
			}
			++Number;
		}
	}
}

void AFFFactory::EndPlay(const EEndPlayReason::Type Reason)
{
	if (UFFLinkSubsystem* Link = GetGameInstance() ? GetGameInstance()->GetSubsystem<UFFLinkSubsystem>() : nullptr)
	{
		Link->OnFrame.Remove(Listening);
	}
	Super::EndPlay(Reason);
}

void AFFFactory::OnFrame(const FfFrame&)
{
#ifdef FF_CLIENT_DRAWS
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	if (const FfDraw* Draw = Link->Library().draw(Link->Client()))
	{
		Show(*Draw, Eye());
	}
	if (const FfWeather* Sky = Link->Weather(); Sky && Snowed)
	{
		// As what falls turns to snow, see FFEffects.
		UKismetMaterialLibrary::SetScalarParameterValue(this, Snowed, TEXT("Snow"), FMath::SmoothStep(0.1f, 0.5f, Sky->snow));
	}
	while (const char* Name = Link->Library().draw_missing(Link->Client()))
	{
		UE_LOG(LogFFFactory, Warning, TEXT("%s was built and has no model."), UTF8_TO_TCHAR(Name));
	}
#endif
}

void AFFFactory::Tick(float DeltaTime)
{
	Super::Tick(DeltaTime);
	SampleTime += DeltaTime;
	const FFFactorySample Sample(Models->Marks, SampleTime, DeltaTime);
	Show(Sample.Draw, Eye());
}

FVector AFFFactory::Eye() const
{
	FVector At = FVector::ZeroVector;
	FRotator Way;
	if (const APlayerController* Player = GetWorld()->GetFirstPlayerController())
	{
		Player->GetPlayerViewPoint(At, Way);
	}
	return At;
}

FString AFFFactory::ItemName(uint32 Item) const
{
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	if (!Link || !Link->Client() || IsActorTickEnabled())
	{
		return Item == 0 ? TEXT("iron_ore") : TEXT("iron_bar");
	}
	char Name[128] = {};
	Link->Library().name(Link->Client(), FF_ITEM, Item, Name, sizeof(Name));
	return UTF8_TO_TCHAR(Name);
}

void AFFFactory::Show(const FfDraw& Draw, const FVector& From)
{
	SetClock(Draw.clock);
	Seen = From;
	if (UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>(); Link && Link->Horses.Within > 0.0)
	{
		Link->Horses.Near.Reset();
		Link->Horses.Skiffs.Reset();
	}
	ShowList(Built, Draw);
	if (Draw.land)
	{
		ShowList(Land, *Draw.land);
	}
	else if (Land.Scale != 0)
	{
		Drop(Land);
		Land.Scale = 0;
	}
	ShowLights(From, Draw.clock);
}

void AFFFactory::Drop(FFFSizedView& In)
{
	for (TPair<uint64, FFFBatchView>& Each : In.Batches)
	{
		TakeAway(Each.Value.Copies);
	}
	for (TPair<uint64, FFFFarView>& Each : In.Fars)
	{
		TakeAway(Each.Value.Copies);
	}
	for (TPair<uint64, FFFPileView>& Each : In.Piles)
	{
		TakeAway(Each.Value.Copies);
	}
	for (TPair<uint32, FFFMovedView>& Each : In.Moved)
	{
		TakeAway(Each.Value.Copies);
	}
	In.Batches.Reset();
	In.Fars.Reset();
	In.Piles.Reset();
	In.Moved.Reset();
	In.Burning.Reset();
	In.bNewBatches = true;
}

void AFFFactory::ShowList(FFFSizedView& In, const FfDraw& Draw)
{
	const int32 Scale = FMath::Max(1, Draw.scale);
	const FIntPoint Origin(Draw.north, Draw.east);
	if (Scale != In.Scale || Origin != In.Origin)
	{
		Drop(In);
		In.Scale = Scale;
		In.Origin = Origin;
		if (!In.Root)
		{
			In.Root = NewObject<USceneComponent>(this);
			In.Root->SetMobility(EComponentMobility::Movable);
			In.Root->SetupAttachment(RootComponent);
			In.Root->RegisterComponent();
		}
		In.Root->SetRelativeTransform(FTransform(FQuat::Identity, CornerOf(Origin) / Scale, FVector(1.0 / Scale)));
	}
	In.Seen = (Seen - In.Root->GetComponentLocation()) * Scale;
	{
		SCOPE_CYCLE_COUNTER(STAT_FFFactoryBatches);
		INC_DWORD_STAT_BY(STAT_FFFactoryChanged, Draw.batch_count);
		for (size_t i = 0; i < Draw.batch_count; ++i)
		{
			ShowBatch(In, Draw.batches[i], Draw.rows + Draw.batches[i].first);
		}
	}
	SortByDistance(In);
	int32 Filled = 0;
	bool bNumbers = false;
	for (TPair<uint64, FFFFarView>& Each : In.Fars)
	{
		const FFFFarView::ENeeds Needs = Each.Value.Needs;
		// Whether a far machine runs is hardly seen: one group in a picture is enough for that.
		if (Needs == FFFFarView::ENeeds::PlacesNow || (Needs == FFFFarView::ENeeds::Places && Filled < FarAtOnce) || (Needs == FFFFarView::ENeeds::Numbers && !bNumbers))
		{
			bNumbers |= Needs == FFFFarView::ENeeds::Numbers;
			FillFar(In, Each.Key, Each.Value);
			Filled += Each.Value.Copies ? Each.Value.Copies->GetInstanceCount() : 0;
		}
	}
	ShowGoods(In, Draw);
	ShowMoved(In, Draw);
}

void AFFFactory::SetClock(float Clock)
{
	if (Models->Clock)
	{
		UKismetMaterialLibrary::SetScalarParameterValue(this, Models->Clock, TEXT("Time"), Clock);
		UKismetMaterialLibrary::SetScalarParameterValue(this, Models->Clock, TEXT("Before"), LastClock);
	}
	if (Air)
	{
		UKismetMaterialLibrary::SetScalarParameterValue(this, Air, TEXT("Time"), Clock);
	}
	LastClock = Clock;
}

void AFFFactory::SortByDistance(FFFSizedView& In)
{
	const FVector& From = In.Seen;
	const FIntPoint Here(FMath::FloorToInt32(From.X / ShadowStep), FMath::FloorToInt32(From.Y / ShadowStep));
	const int32 Within = ShadowReach.GetValueOnGameThread();
	if (Here == In.ShadowsFor && Within == In.ShadowsWithin && !In.bNewBatches)
	{
		return;
	}
	In.ShadowsFor = Here;
	In.ShadowsWithin = Within;
	In.bNewBatches = false;
	for (TPair<uint64, FFFBatchView>& Each : In.Batches)
	{
		FFFBatchView& View = Each.Value;
		if (const bool bFar = IsFar(View, From); bFar != View.bFar)
		{
			View.bFar = bFar;
			FFFFarView& Far = In.Fars.FindOrAdd(FarKeyOf(Each.Key, View.Square));
			Far.Ask(FFFFarView::ENeeds::PlacesNow);
			if (bFar)
			{
				Far.Squares.Add(Each.Key);
				View.Copies->DestroyComponent();
				View.Copies = nullptr;
			}
			else
			{
				Far.Squares.Remove(Each.Key);
				PutUp(In, Each.Key, View);
			}
		}
		if (!View.Copies || !View.Copies->CastShadow)
		{
			continue;
		}
		// Belts, pipes and legs keep their outline while they run.
		const bool bMoves = View.bMachine && AwayFrom(View.Square, From) < Within * 100.0;
		if (bMoves != View.bShadowMoves)
		{
			View.bShadowMoves = bMoves;
			View.Copies->ShadowCacheInvalidationBehavior = bMoves ? EShadowCacheInvalidationBehavior::Auto : EShadowCacheInvalidationBehavior::Rigid;
			View.Copies->MarkRenderStateDirty();
		}
	}
}

bool AFFFactory::IsFar(const FFFBatchView& View, const FVector& From) const
{
	// Effects are gone soon after anyway.
	return !View.bEffect && AwayFrom(View.Square, From) > MovesWithin + (View.bFar ? 0.0 : FarAgain);
}

void AFFFactory::PutUp(FFFSizedView& In, uint64 Key, FFFBatchView& View)
{
	UStaticMesh* Mesh = MeshOf(uint32(Key >> 60), uint32(Key >> 44) & 0xffff);
	View.Copies = NewCopies(In, Mesh, CornerOf(View.Square), 4);
	View.Copies->SetLODDistanceScale(LevelsWithin);
	View.Copies->SetWorldPositionOffsetDisableDistance(View.bEffect ? 0 : MovesWithin / In.Scale);
	if (View.bEffect)
	{
		View.Copies->SetCastShadow(false);
		View.Copies->SetCullDistances(EffectsWithin * 9 / 10 / In.Scale, EffectsWithin / In.Scale);
	}
	View.bShadowMoves = true;
	View.Copies->AddInstances(View.Places, false, false, false);
	SetNumbers(*View.Copies, 0, View.Numbers, true);
}

void AFFFactory::FillFar(FFFSizedView& In, uint64 Key, FFFFarView& View)
{
	const bool bPlaces = View.Needs != FFFFarView::ENeeds::Numbers;
	View.Needs = FFFFarView::ENeeds::Nothing;
	TArray<FTransform> Places;
	FVector Corner = FVector::ZeroVector;
	for (const uint64 One : View.Squares)
	{
		const FFFBatchView& Square = In.Batches[One];
		if (Places.IsEmpty())
		{
			Corner = CornerOf(FIntPoint(FMath::FloorToInt32(double(Square.Square.X) / FarSquares), FMath::FloorToInt32(double(Square.Square.Y) / FarSquares)) * FarSquares);
		}
		const FVector Beside = CornerOf(Square.Square) - Corner;
		for (const FTransform& At : Square.Places)
		{
			Places.Emplace_GetRef(At).AddToTranslation(Beside);
		}
	}
	if (Places.IsEmpty())
	{
		if (View.Copies)
		{
			View.Copies->DestroyComponent();
			View.Copies = nullptr;
		}
		return;
	}
	if (!View.Copies)
	{
		View.Copies = NewCopies(In, MeshOf(uint32(Key >> 60), uint32(Key >> 44) & 0xffff), Corner, 4);
		View.Copies->SetLODDistanceScale(LevelsWithin);
		// Nothing moves so far away, so it need not be drawn once more for its movement.
		View.Copies->ShadowCacheInvalidationBehavior = EShadowCacheInvalidationBehavior::Rigid;
		View.Copies->SetEvaluateWorldPositionOffset(false);
	}
	if (bPlaces && View.Copies->GetInstanceCount() == Places.Num())
	{
		View.Copies->BatchUpdateInstancesTransforms(0, Places, false, true, true);
	}
	else if (bPlaces)
	{
		View.Copies->ClearInstances();
		View.Copies->AddInstances(Places, false, false, false);
	}
	int32 First = 0;
	for (const uint64 One : View.Squares)
	{
		const FFFBatchView& Square = In.Batches[One];
		SetNumbers(*View.Copies, First, Square.Numbers, First + Square.Places.Num() == Places.Num());
		First += Square.Places.Num();
	}
}

UStaticMesh* AFFFactory::MeshOf(uint32 Kind, uint32 Model) const
{
	if (IsEffect(Kind))
	{
		return Effects.FindRef(Kind);
	}
	return Models->Models.IsValidIndex(Model) ? Models->Models[Model].Get() : nullptr;
}

UInstancedStaticMeshComponent* AFFFactory::NewCopies(FFFSizedView& In, UStaticMesh* Mesh, const FVector& At, int32 Numbers)
{
	UInstancedStaticMeshComponent* Copies = NewObject<UInstancedStaticMeshComponent>(this);
	Copies->SetMobility(EComponentMobility::Movable);
	Copies->SetStaticMesh(Mesh);
	Copies->SetNumCustomDataFloats(Numbers);
	// The game asks the client core what is where. With collision, changing copies costs many times more.
	Copies->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Copies->SetGenerateOverlapEvents(false);
	Copies->SetCanEverAffectNavigation(false);
	// For bounced light Unreal would draw every copy near by once more from its sides, always in full detail: 20 to 25 ms
	// in a large factory. What is on the screen gives and takes bounced light all the same.
	Copies->bAffectDynamicIndirectLighting = false;
	Copies->bAffectDistanceFieldLighting = false;
	// Every copy has its own level of detail, so one square can hold near and far machines.
	Copies->bUseGpuLodSelection = true;
	// For the materials that measure in the world, see `finer` in Make/common.py.
	Copies->SetDefaultCustomPrimitiveDataFloat(0, In.Scale);
	Copies->SetupAttachment(In.Root);
	Copies->SetRelativeLocation(At);
	Copies->RegisterComponent();
	return Copies;
}

void AFFFactory::ShowBatch(FFFSizedView& In, const FfBatch& Batch, const FfRow* Rows)
{
	if (Batch.kind == FF_DRAW_LIGHT)
	{
		TArray<FVector>& Fires = In.Burning.FindOrAdd(FIntPoint(Batch.east, Batch.north));
		Fires.Reset();
		for (uint32 i = 0; i < Batch.count; ++i)
		{
			if (Rows[i].data[2] == FF_DRAW_RUNNING && Rows[i].length > 0.f)
			{
				Fires.Add(Place(Rows[i].at));
			}
		}
		return;
	}

	const uint64 Key = KeyOf(Batch.kind, Batch.model, Batch.east, Batch.north);
	const FIntPoint Square(Batch.north, Batch.east);
	if (Batch.count == 0)
	{
		FFFBatchView Gone;
		if (In.Batches.RemoveAndCopyValue(Key, Gone))
		{
			if (Gone.Copies)
			{
				Gone.Copies->DestroyComponent();
			}
			if (Gone.bFar)
			{
				FFFFarView& Far = In.Fars.FindChecked(FarKeyOf(Key, Square));
				Far.Squares.Remove(Key);
				Far.Ask(FFFFarView::ENeeds::Places);
			}
		}
		return;
	}
	const bool bNew = !In.Batches.Contains(Key);
	if (bNew && !MeshOf(Batch.kind, Batch.model))
	{
		return;
	}
	FFFBatchView& View = In.Batches.FindOrAdd(Key);
	if (bNew)
	{
		View.Square = Square;
		View.bMachine = Batch.kind == FF_DRAW_MACHINE;
		View.bEffect = IsEffect(Batch.kind);
		View.bFar = IsFar(View, In.Seen);
		if (View.bFar)
		{
			In.Fars.FindOrAdd(FarKeyOf(Key, Square)).Squares.Add(Key);
		}
		In.bNewBatches = true;
	}
	const bool bSameCount = View.Places.Num() == static_cast<int32>(Batch.count);
	const bool bPlaces = bNew || Batch.moved || !bSameCount;
	if (bPlaces)
	{
		const FVector Corner = CornerOf(Square);
		View.Places.Reset(Batch.count);
		for (uint32 i = 0; i < Batch.count; ++i)
		{
			const FfRow& Row = Rows[i];
			// Fire and smoke rise straight up, whichever way the machine faces.
			const FQuat Turn = View.bEffect ? FQuat::Identity : Facing(Row.turn, Row.rise);
			const FVector Whole = View.bEffect ? FVector(Row.length)
				: Batch.kind == FF_DRAW_LEG ? FVector(1.0, 1.0, Row.length) : FVector(Row.length, 1.0, 1.0);
			const FVector Size = Row.length > 0.f ? Whole : FVector::ZeroVector;
			View.Places.Emplace(Turn, Place(Row.at) - Corner, Size);
		}
	}
	View.Numbers.Reset(Batch.count * 4);
	for (uint32 i = 0; i < Batch.count; ++i)
	{
		View.Numbers.Append(Rows[i].data, 4);
	}
	if (View.bFar)
	{
		In.Fars.FindChecked(FarKeyOf(Key, Square)).Ask(bPlaces ? FFFFarView::ENeeds::Places : FFFFarView::ENeeds::Numbers);
		return;
	}
	if (!View.Copies)
	{
		PutUp(In, Key, View);
		return;
	}
	if (bPlaces && bSameCount)
	{
		View.Copies->BatchUpdateInstancesTransforms(0, View.Places, false, true, true);
	}
	else if (bPlaces)
	{
		View.Copies->ClearInstances();
		View.Copies->AddInstances(View.Places, false, false, false);
	}
	SetNumbers(*View.Copies, 0, View.Numbers, true);
}

void AFFFactory::ShowGoods(FFFSizedView& In, const FfDraw& Draw)
{
	SCOPE_CYCLE_COUNTER(STAT_FFFactoryGoods);
	INC_DWORD_STAT_BY(STAT_FFFactoryGoodsShown, Draw.good_count);
	const double Within = FMath::Square(GoodsShadowReach.GetValueOnGameThread() * 100.0);
	TArray<const FfGood*> Sides[2];
	for (size_t p = 0; p < Draw.pile_count; ++p)
	{
		const FfPile& Pile = Draw.piles[p];
		Sides[0].Reset();
		Sides[1].Reset();
		for (uint32 i = 0; i < Pile.count; ++i)
		{
			const FfGood& Good = Draw.goods[Pile.first + i];
			Sides[FVector::DistSquared(Place(Good.at), In.Seen) < Within].Add(&Good);
		}
		ShowPile(In, Pile.item, false, Sides[0]);
		ShowPile(In, Pile.item, true, Sides[1]);
	}
}

void AFFFactory::ShowPile(FFFSizedView& In, uint32 Item, bool bShadow, TConstArrayView<const FfGood*> Goods)
{
	const int32 Count = Goods.Num();
	FFFPileView& View = In.Piles.FindOrAdd(uint64(Item) << 1 | uint64(bShadow));
	if (Count == 0 && View.Used == 0)
	{
		return;
	}
	if (!View.Copies)
	{
		const TObjectPtr<UStaticMesh>* Found = Models->Goods.Find(ItemName(Item));
		UStaticMesh* Mesh = Found ? Found->Get() : nullptr;
		if (!Mesh)
		{
			if (!Unknown.Contains(Item))
			{
				Unknown.Add(Item);
				UE_LOG(LogFFFactory, Warning, TEXT("%s lies on a belt and has no model."), *ItemName(Item));
			}
			return;
		}
		View.Copies = NewCopies(In, Mesh, FVector::ZeroVector, 1);
		View.Copies->SetCastShadow(bShadow);
	}
	if (Count > View.Now.Num())
	{
		const int32 Room = FMath::DivideAndRoundUp(Count * 3 / 2, RoomStep) * RoomStep;
		View.Now.Init(NoCopy, Room);
		View.Before.Init(NoCopy, Room);
		View.Hot.Init(0.f, Room);
		View.Copies->ClearInstances();
		View.Copies->AddInstances(View.Now, false, false, false);
		// Only after the copies are there, or it is forgotten again.
		View.Copies->SetHasPerInstancePrevTransforms(true);
	}
	for (int32 i = 0; i < Count; ++i)
	{
		const FfGood& Good = *Goods[i];
		const FQuat Turn = Facing(Good.turn, Good.rise);
		View.Now[i] = FTransform(Turn, Place(Good.at));
		View.Before[i] = FTransform(Turn, Place(Good.before));
		if (FMath::Abs(View.Hot[i] - Good.hot) > 0.02f)
		{
			View.Hot[i] = Good.hot;
			View.Copies->SetCustomDataValue(i, 0, Good.hot, false);
		}
	}
	for (int32 i = Count; i < View.Used; ++i)
	{
		View.Now[i] = View.Before[i] = NoCopy;
	}
	View.Used = Count;
	View.Copies->BatchUpdateInstancesTransforms(0, View.Now, View.Before, false, true, false);
}

bool AFFFactory::IsCalled(uint32 Model, const TCHAR* Name) const
{
	const UStaticMesh* Mesh = Models->Models.IsValidIndex(Model) ? Models->Models[Model].Get() : nullptr;
	return Mesh && Mesh->GetName().Contains(Name);
}

void AFFFactory::ShowMoved(FFFSizedView& In, const FfDraw& Draw)
{
	for (TPair<uint32, FFFMovedView>& Each : In.Moved)
	{
		Each.Value.Count = 0;
	}
	UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	FFFHorses* Horses = Link && Link->Horses.Within > 0.0 ? &Link->Horses : nullptr;
	const auto Near = [this, Horses, &In](const FfMoved& One, const TCHAR* Name)
	{
		return Horses && IsCalled(One.model, Name) && FVector::DistSquared(InWorld(In, One.at), Seen) < FMath::Square(Horses->Within);
	};
	// FFPeople draws those near the eyes with bones.
	const auto Elsewhere = [&Near](const FfMoved& One) { return Near(One, TEXT("riding_horse")); };
	for (size_t i = 0; i < Draw.moved_count; ++i)
	{
		const FfMoved& Is = Draw.moved[i];
		if (Elsewhere(Is))
		{
			// The horse of a cart comes right before it, under the same number.
			const bool bCart = i + 1 < Draw.moved_count && Draw.moved[i + 1].entity == Is.entity;
			Horses->Near.Add({Is.entity, InWorld(In, Is.at), FMath::RadiansToDegrees(double(Is.turn)), bCart});
			continue;
		}
		if (Near(Is, TEXT("skiff")))
		{
			// As the material turns them, see factory_parts/motion.hlsl.
			Horses->Skiffs.Add(Is.entity, {InWorld(In, Is.at), FMath::RadiansToDegrees(double(Is.turn)), FMath::Frac(Is.data[0] + Is.data[1] * Draw.clock), Is.data[1]});
		}
		++In.Moved.FindOrAdd(Is.model).Count;
	}
	for (TPair<uint32, FFFMovedView>& Each : In.Moved)
	{
		FFFMovedView& View = Each.Value;
		if (!View.Copies)
		{
			UStaticMesh* Mesh = Models->Models.IsValidIndex(Each.Key) ? Models->Models[Each.Key].Get() : nullptr;
			if (!Mesh)
			{
				View.Count = 0;
				continue;
			}
			View.Copies = NewCopies(In, Mesh, FVector::ZeroVector, 4);
		}
		if (View.Count > View.Now.Num())
		{
			const int32 Room = FMath::DivideAndRoundUp(View.Count * 3 / 2, MovedStep) * MovedStep;
			View.Now.Init(NoCopy, Room);
			View.Before.Init(NoCopy, Room);
			View.Copies->ClearInstances();
			View.Copies->AddInstances(View.Now, false, false, false);
			View.Copies->SetHasPerInstancePrevTransforms(true);
		}
		// From here on it counts up again while the copies are filled in.
		View.Count = 0;
	}
	for (size_t i = 0; i < Draw.moved_count; ++i)
	{
		const FfMoved& Is = Draw.moved[i];
		if (Elsewhere(Is))
		{
			continue;
		}
		FFFMovedView& View = In.Moved[Is.model];
		if (View.Copies)
		{
			View.Now[View.Count] = FTransform(Facing(Is.turn, Is.rise), Place(Is.at));
			View.Before[View.Count] = FTransform(Facing(Is.turn_before, Is.rise_before), Place(Is.before));
			View.Copies->SetCustomData(View.Count, MakeArrayView(Is.data, 4), false);
			++View.Count;
		}
	}
	for (TPair<uint32, FFFMovedView>& Each : In.Moved)
	{
		FFFMovedView& View = Each.Value;
		if (!View.Copies || (View.Count == 0 && View.Used == 0))
		{
			continue;
		}
		for (int32 i = View.Count; i < View.Used; ++i)
		{
			View.Now[i] = View.Before[i] = NoCopy;
		}
		View.Used = View.Count;
		View.Copies->BatchUpdateInstancesTransforms(0, View.Now, View.Before, false, true, false);
	}
}

void AFFFactory::ShowLights(const FVector& From, float Clock)
{
	struct FNear
	{
		/** In the size of its fire, as it looks. */
		float Far;
		FVector At;
		int32 Scale;
	};
	TArray<FNear> Near;
	for (const FFFSizedView* In : {&Built, &Land})
	{
		for (const TPair<FIntPoint, TArray<FVector>>& Square : In->Burning)
		{
			const FVector2D Middle((Square.Key.Y + 0.5) * SquareSide, (Square.Key.X + 0.5) * SquareSide);
			if (FVector2D::Distance(Middle, FVector2D(In->Seen)) > LightsWithin + SquareSide)
			{
				continue;
			}
			for (const FVector& At : Square.Value)
			{
				const float Far = FVector::Dist(At, In->Seen);
				if (Far < LightsWithin)
				{
					Near.Add({Far, In->Root->GetComponentTransform().TransformPosition(At), In->Scale});
				}
			}
		}
	}
	Near.Sort([](const FNear& A, const FNear& B) { return A.Far < B.Far; });
	std::vector<FFFires::Lights::Fire> Told;
	Told.reserve(Near.Num());
	for (const FNear& Each : Near)
	{
		// In millimetres of the land; 16 km each way and 65 m up before two could be taken for one.
		const auto Whole = [](double Cm, uint64 Most) { return uint64(FMath::RoundToInt64(Cm * 10.0)) & Most; };
		Told.push_back({Whole(Each.At.X, 0xffffff) << 40 | Whole(Each.At.Y, 0xffffff) << 16 | Whole(Each.At.Z, 0xffff), Each.Far});
	}
	const std::vector<FFFires::Lit>& Given = Shining.Give(Told, size_t(FMath::Max(MostLights, 0)), size_t(FMath::Max(FireShadows.GetValueOnGameThread(), 0)), LightsWithin);
	while (Lights.Num() < int32(Given.size()))
	{
		UPointLightComponent* Light = NewObject<UPointLightComponent>(this);
		Light->SetMobility(EComponentMobility::Movable);
		Light->SetCastShadows(false);
		Light->SetLightColor(FLinearColor(1.f, 0.42f, 0.13f));
		Light->SetIntensityUnits(ELightUnits::Candelas);
		Light->SetupAttachment(RootComponent);
		Light->RegisterComponent();
		Lights.Add(Light);
	}
	for (int32 i = 0; i < Lights.Num(); ++i)
	{
		const FFFires::Lit Is = Given[i];
		UPointLightComponent& Light = *Lights[i];
		Light.SetVisibility(Is.Fire >= 0);
		if (Is.Fire < 0)
		{
			continue;
		}
		const FNear& Fire = Near[Is.Fire];
		const float Flicker = 0.85f + 0.15f * FMath::Sin(Clock * 9.f + i * 2.4f) * FMath::Cos(Clock * 23.f + i);
		// Only what is new: a light that stays as it is keeps its shadows.
		if (!Light.GetComponentLocation().Equals(Fire.At, 0.01))
		{
			Light.SetWorldLocation(Fire.At);
		}
		Light.SetCastShadows(Is.bShadows);
		// A small fire lights up what is near it as brightly as a large one, and no more than that.
		Light.SetAttenuationRadius(Is.Within / Fire.Scale);
		Light.SetIntensity(40.f * Is.Strength * Flicker / FMath::Square(float(Fire.Scale)));
	}
}
