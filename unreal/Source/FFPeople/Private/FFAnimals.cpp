#include "FFAnimals.h"

#include "Camera/PlayerCameraManager.h"
#include "Components/SkeletalMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/GameInstance.h"
#include "Engine/SkeletalMesh.h"
#include "Engine/StaticMesh.h"
#include "FFAnimalMoves.h"
#include "FFBeast.h"
#include "FFInside.h"
#include "FFLibrary.h"
#include "FFLinkSubsystem.h"
#include "FFPersonBody.h"
#include "FFPlace.h"
#include "Kismet/GameplayStatics.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "UObject/ConstructorHelpers.h"

using FFAnimal::Kind;

namespace
{
	/// Further from the eyes than this, in centimetres, a yard stands still and unseen.
	constexpr double Seen = 9000.0;
	/// So near, in centimetres, an animal that stands lifts its head and looks at who comes.
	constexpr double Notices = 2200.0;
	/// So near a wolf that stops is about to bite.
	constexpr double Bites = 210.0;
	/// Game that is gone while it was nearer than this was shot; further off it only left our sight (80 m).
	constexpr double Shot = 6500.0;
	/// Seconds that it lies there, and of these the last ones in which it sinks away.
	constexpr float Lies = 9.f, Sinks = 2.f;
	/// Nearer to the eyes than this, in centimetres, horses are drawn here. Further off a copy will do.
	constexpr double HorsesWithin = 12000.0;
	/// The hips of a rider above the ground when the horse stands, in metres.
	constexpr float Saddle = 1.67f;
	/// The left ring of the riding horse's bit, at rest.
	constexpr FFPerson::Vec Bit{0.102f, 1.537f, 1.498f};
	/// So far from the land, in metres, somebody stands on something built or swims.
	constexpr float OffLand = 0.4f;
	/// Without the pack: length, width and height in centimetres, and colour, as FFBeast counts the kinds.
	struct FPlain { FVector Size; FLinearColor Colour; };
	const FPlain Plain[] = {
		{{150.0, 45.0, 130.0}, {.32f, .17f, .06f}}, {{150.0, 45.0, 120.0}, {.32f, .17f, .06f}}, {{120.0, 45.0, 80.0}, {.08f, .05f, .035f}}, {{45.0, 18.0, 28.0}, {.45f, .36f, .24f}},
		{{110.0, 50.0, 80.0}, {.62f, .58f, .48f}}, {{100.0, 32.0, 65.0}, {.30f, .18f, .08f}}, {{55.0, 26.0, 50.0}, {.40f, .37f, .33f}},
		{{230.0, 65.0, 160.0}, {.13f, .05f, .02f}}, {{230.0, 70.0, 160.0}, {.05f, .025f, .015f}},
		{{140.0, 36.0, 90.0}, {.20f, .19f, .17f}}, {{105.0, 28.0, 90.0}, {.30f, .20f, .09f}},
		{{115.0, 45.0, 85.0}, {.36f, .32f, .27f}}, {{55.0, 26.0, 50.0}, {.40f, .37f, .33f}}};
	static_assert(UE_ARRAY_COUNT(Plain) == int32(FFBeast::Kind::Many));

	int32 InYard(Kind What) { return int32(What == Kind::Sheep ? FFBeast::Kind::Sheep : What == Kind::Goose ? FFBeast::Kind::Goose : FFBeast::Kind::Dog); }
}

struct AFFAnimals::FBeast
{
	UPrimitiveComponent* Body = nullptr;
	/// Null while a plain ball stands for it.
	TUniquePtr<FFBeast::Beast> Moves;
	int32 Kind = 0;
	double Size = 1.0;
	float Here = 0.f, Waited = 0.f;
	/// The eyes of a clockwork, which its body keeps. They go out with its spring.
	UMaterialInstanceDynamic* Lamps = nullptr;
	bool bDark = false;
	/// On its wings, off the land.
	bool bFlies = false;
};

struct AFFAnimals::FWild
{
	FBeast Beast;
	FVector At = FVector::ZeroVector;
	FVector2D Speed = FVector2D::ZeroVector; // cm a second
	double Yaw = 0.0;
	FFAnimal::Aside Beside;
	bool bAlert = false;
	bool bHound = false;
	/// Where a hound has come from; 0 for the game.
	uint32 Kennel = 0;
	/// Seconds since it was shot, or below 0.
	float Gone = -1.f;
};

struct AFFAnimals::FYard
{
	Kind What = Kind::Sheep;
	FVector Middle;
	double Half = 0.0; // metres
	bool bShown = false;
	/// It belongs to a village or farmstead of the land, where nobody made the ground level.
	bool bOpen = false;
	TArray<FBeast> All;
};

struct AFFAnimals::FInside
{
	const void* Of = nullptr;
	bool bLearned = false;
	/// Whether the animals of the villages were put on their land.
	bool bSettled = false;
	TMap<int32, TPair<Kind, double>> Kinds; // machine id to its animals and half its side in metres
	TMap<uint32, FYard> Yards;              // by entity
	TMap<uint32, FWild> Wild;               // by the number of the animal
	TArray<FWild> Shot;
	TMap<uint32, FBeast> Horses;            // by entity, of the horse or its cart
	TMap<uint32, FBeast> Clockworks;        // by entity
	/// Of each kind; the animals keep pointing at the frames, so these never move.
	FFBeast::Frame Frames[int32(FFBeast::Kind::Many)];
	FFFPersonSuit Suits[int32(FFBeast::Kind::Many)];
	/// The bones of the mesh that carry wings: they grow out of the body, which has folded ones.
	TArray<int32> Wings[int32(FFBeast::Kind::Many)];
};

AFFAnimals::AFFAnimals()
{
	PrimaryActorTick.bCanEverTick = true;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
	static ConstructorHelpers::FObjectFinder<UStaticMesh> S(TEXT("/Engine/BasicShapes/Sphere.Sphere"));
	Ball = S.Object;
}

void AFFAnimals::BeginPlay()
{
	Super::BeginPlay();
	In = MakeShared<FInside>();
	Load();
	if (UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>())
	{
		// Without the models FFFactory goes on drawing them.
		const bool bHorses = Meshes[int32(FFBeast::Kind::RidingHorse)] && Meshes[int32(FFBeast::Kind::CartHorse)];
		Link->Horses = {};
		Link->Horses.Within = bHorses ? HorsesWithin : 0.0;
		Listening = Link->OnFrame.AddUObject(this, &AFFAnimals::OnFrame);
	}
}

void AFFAnimals::EndPlay(const EEndPlayReason::Type Why)
{
	if (UFFLinkSubsystem* Link = GetGameInstance() ? GetGameInstance()->GetSubsystem<UFFLinkSubsystem>() : nullptr)
	{
		Link->OnFrame.Remove(Listening);
		Link->Horses = {};
	}
	Super::EndPlay(Why);
}

/// What was built is only there for one frame, so it is heard here and not while drawing.
void AFFAnimals::OnFrame(const FfFrame& Frame)
{
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	if (In->Of != Link->Client())
	{
		for (TPair<uint32, FYard>& One : In->Yards)
		{
			Empty(One.Value);
		}
		In->Yards.Reset();
		for (TPair<uint32, FWild>& One : In->Wild)
		{
			Remove(One.Value.Beast);
		}
		In->Wild.Reset();
		for (FWild& One : In->Shot)
		{
			Remove(One.Beast);
		}
		In->Shot.Reset();
		for (TPair<uint32, FBeast>& One : In->Horses)
		{
			Remove(One.Value);
		}
		In->Horses.Reset();
		In->Kinds.Reset();
		In->bLearned = false;
		In->bSettled = false;
		In->Of = Link->Client();
	}
	if (!In->bLearned && Link->Library().catalogue)
	{
		if (const FfCatalogue* All = Link->Library().catalogue(Link->Client()))
		{
			for (size_t I = 0; I < All->buildable_count; ++I)
			{
				const FfBuildable& Is = All->buildables[I];
				if (Is.list != FF_MACHINE)
				{
					continue;
				}
				const FString Key = UTF8_TO_TCHAR(Is.key);
				if (Key == TEXT("pasture")) { In->Kinds.Add(Is.id, {Kind::Sheep, Is.extent.x / 2000.0}); }
				if (Key == TEXT("goose_pen")) { In->Kinds.Add(Is.id, {Kind::Goose, Is.extent.x / 2000.0}); }
				if (Key == TEXT("kennel")) { In->Kinds.Add(Is.id, {Kind::Dog, Is.extent.x / 2000.0}); }
				In->bLearned = true;
			}
		}
	}
	if (!In->bSettled && Link->Library().catalogue && Link->Library().catalogue(Link->Client()))
	{
		In->bSettled = true;
		Settle();
	}
	for (size_t I = 0; I < Frame.gone_count; ++I)
	{
		if (FYard* Yard = In->Yards.Find(Frame.gone[I]))
		{
			Empty(*Yard);
			In->Yards.Remove(Frame.gone[I]);
		}
	}
	for (size_t I = 0; I < Frame.built_count; ++I)
	{
		const FfBuilt& Is = Frame.built[I];
		const TPair<Kind, double>* Has = Is.list == FF_MACHINE ? In->Kinds.Find(Is.id) : nullptr;
		if (!Has)
		{
			continue;
		}
		FYard& Yard = In->Yards.FindOrAdd(Is.entity);
		Yard.What = Has->Key;
		Yard.Half = Has->Value;
		const FFPlace::Cm At = FFPlace::FromMillimetres(Is.pos.x, Is.pos.y, Is.pos.z);
		Yard.Middle = FVector(At.X, At.Y, At.Z);
	}
}

/// The geese, sheep and dogs of the villages, the town and the farmsteads: everybody has the same, and they are nobody's.
void AFFAnimals::Settle()
{
	// Between the houses of `world/places_blocks.py`, and north of a farmstead of `world/small_places.py`, in metres.
	struct FPen { uint32 Where; Kind What; double East, North, Half; };
	static const FPen Pens[] = {
		{0, Kind::Goose, -14.0, 2.7, 2.2}, {0, Kind::Sheep, 14.4, 2.9, 3.2}, {0, Kind::Dog, 5.4, 14.6, 2.2},
		{1, Kind::Goose, -8.0, -4.0, 1.9}, {1, Kind::Dog, 0.0, 24.5, 2.2},
		{2, Kind::Sheep, 0.0, 18.5, 3.6}, {2, Kind::Goose, 18.0, 0.0, 2.6}, {2, Kind::Dog, 0.0, -17.0, 2.0}};
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	TArray<FfSettlement> Places;
	Places.SetNumZeroed(int32(Link->Library().settlements(Link->Client(), nullptr, 0)));
	Link->Library().settlements(Link->Client(), Places.GetData(), size_t(Places.Num()));
	// Above the number of anything that is built.
	uint32 Number = 0xF0000000u;
	for (const FfSettlement& Is : Places)
	{
		for (const FPen& Pen : Pens)
		{
			++Number;
			if (Pen.Where != Is.town)
			{
				continue;
			}
			FYard& Yard = In->Yards.FindOrAdd(Number);
			Yard.What = Pen.What;
			Yard.Half = Pen.Half;
			Yard.bOpen = true;
			const FFPlace::Cm At = FFPlace::FromMetres(Is.x / 1000.0 + Pen.East, 0.0, Is.z / 1000.0 + Pen.North);
			Yard.Middle = FVector(At.X, At.Y, 0.0);
		}
	}
}

/// The models of the pack, as far as they are there.
void AFFAnimals::Load()
{
	for (int32 Kind = 0; Kind < int32(FFBeast::Kind::Many); ++Kind)
	{
		const FString Name = FString::Printf(TEXT("SK_beast_%s"), UTF8_TO_TCHAR(FFBeast::Names[Kind]));
		USkeletalMesh* Mesh = LoadObject<USkeletalMesh>(nullptr, *FString::Printf(TEXT("/Game/Made/People/%s.%s"), *Name, *Name), nullptr, LOAD_NoWarn | LOAD_Quiet);
		if (Mesh)
		{
			const FReferenceSkeleton& Skeleton = Mesh->GetRefSkeleton();
			TArray<FTransform> Whole = Skeleton.GetRefBonePose();
			std::vector<FFBeast::Bone> Bones;
			FFPerson::Moves Rest;
			TArray<int32> Ours;
			for (int32 I = 0; I < Whole.Num(); ++I)
			{
				const int32 Above = Skeleton.GetParentIndex(I);
				if (Above != INDEX_NONE)
				{
					Whole[I] = Whole[I] * Whole[Above];
				}
				const std::string Bone = FFBoneName(Skeleton, I);
				Ours.Add(INDEX_NONE);
				if (Bone.rfind("wing_", 0) == 0 || Bone.rfind("tip_", 0) == 0)
				{
					In->Wings[Kind].Add(I);
				}
				if (FFBeast::Knows(Bone))
				{
					const FVector At = Whole[I].GetLocation() / 100.0;
					const FFPerson::Vec Place{float(At.X), float(At.Z), float(At.Y)};
					Ours[I] = int32(Bones.size());
					Bones.push_back({Bone, Above == INDEX_NONE ? -1 : Ours[Above], Place});
					FFPerson::Moves::Bone Named;
					Named.Name = Bone;
					Rest.Bones.push_back(Named);
					Rest.Rest.push_back({{}, Place});
				}
			}
			if (!In->Frames[Kind].Read(Bones) || !In->Suits[Kind].Load(Rest, *Mesh))
			{
				UE_LOG(LogFFPeople, Warning, TEXT("%s has other bones than ours; a plain shape stands for it"), *Name);
				Mesh = nullptr;
			}
		}
		else
		{
			UE_LOG(LogFFPeople, Warning, TEXT("%s is missing; a plain shape stands for it. Run unreal/make.py models assets with the newest pack `people-1`"), *Name);
		}
		Meshes.Add(Mesh);
	}
}

void AFFAnimals::Make(FBeast& Beast, int32 Kind, uint32 Seed, double Size)
{
	Beast.Kind = Kind;
	Beast.Size = Size;
	if (USkeletalMesh* Mesh = Meshes[Kind])
	{
		USkeletalMeshComponent* Body = NewObject<USkeletalMeshComponent>(this);
		Body->SetSkeletalMeshAsset(Mesh);
		Body->SetAnimInstanceClass(UFFPersonBody::StaticClass());
		Body->VisibilityBasedAnimTickOption = EVisibilityBasedAnimTickOption::OnlyTickPoseWhenRendered;
		Body->bComponentUseFixedSkelBounds = true;
		Body->SetBoundsScale(1.6f);
		// First we say how the bones are, then Unreal takes them.
		Body->AddTickPrerequisiteActor(this);
		Beast.Body = Body;
		Beast.Moves = MakeUnique<FFBeast::Beast>(In->Frames[Kind], FFBeast::Kind(Kind), Seed);
	}
	else
	{
		UStaticMeshComponent* Body = NewObject<UStaticMeshComponent>(this);
		Body->SetStaticMesh(Ball);
		Beast.Body = Body;
	}
	Beast.Body->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Beast.Body->SetupAttachment(RootComponent);
	// The basic shapes are 100 cm across.
	Beast.Body->SetRelativeScale3D(Beast.Moves ? FVector(Size) : Plain[Kind].Size * Size / 100.0);
	Beast.Body->RegisterComponent();
	if (!Beast.Moves)
	{
		if (UMaterialInstanceDynamic* Paint = Beast.Body->CreateAndSetMaterialInstanceDynamic(0))
		{
			Paint->SetVectorParameterValue(TEXT("Color"), Plain[Kind].Colour);
		}
	}
	Parts.Add(Beast.Body);
}

void AFFAnimals::Remove(FBeast& Beast)
{
	if (Beast.Body)
	{
		Parts.RemoveSwap(Beast.Body);
		Beast.Body->DestroyComponent();
		Beast.Body = nullptr;
	}
}

void AFFAnimals::Move(FBeast& Beast, const FVector& At, double Yaw, float Time, float Graze, bool bAlert, double LookAt, bool bFalls, bool bOnLand, float Rest, float Growls, bool bWound)
{
	if (!Beast.Moves)
	{
		Beast.Body->SetWorldLocationAndRotation(At + FVector(0.0, 0.0, Plain[Beast.Kind].Size.Z * Beast.Size / 2.0), FRotator(0.0, Yaw, bFalls ? 90.0 : 0.0));
		return;
	}
	Beast.Body->SetWorldLocationAndRotation(At, FFPersonSpace::Facing(Yaw));
	Beast.Here += Time;
	Beast.Waited += Time;
	// Whom nobody sees needs no pose. Unreal says it a moment late, so those who just came get one.
	if (Beast.Here >= 0.5f && !Beast.Body->WasRecentlyRendered(0.2f))
	{
		return;
	}
	// Unreal's X, Z and Y are x, y and z of the poses. A small one is a large one seen from further off.
	const double Size = Beast.Size;
	FFBeast::Seen Now;
	Now.X = At.X / 100.0 / Size;
	Now.Y = At.Z / 100.0 / Size;
	Now.Z = At.Y / 100.0 / Size;
	Now.Yaw = FFPerson::Wrap(float(FMath::DegreesToRadians(90.0 - Yaw)));
	Now.Seconds = Beast.Waited;
	Now.Graze = Graze;
	Now.bAlert = bAlert;
	Now.LookAt = FFPerson::Wrap(float(FMath::DegreesToRadians(Yaw - LookAt)));
	Now.bFalls = bFalls;
	Now.Rest = Rest;
	Now.Growls = Growls;
	Now.bWound = bWound;
	Beast.Waited = 0.f;
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	const auto Land = [Link, Size](double North, double East)
	{
		return float(Link->Library().height(Link->Client(), FMath::RoundToInt32(East * Size * 1000.0), FMath::RoundToInt32(North * Size * 1000.0)) / 1000.0 / Size);
	};
	Now.bFlies = Beast.bFlies;
	const bool bLand = bOnLand && !Beast.bFlies && FMath::Abs(Land(Now.X, Now.Z) - Now.Y) < OffLand;
	Beast.Moves->Step(Now, bLand ? FFBeast::Ground(Land) : FFBeast::Ground());
	if (UFFPersonBody* Drawn = Cast<UFFPersonBody>(CastChecked<USkeletalMeshComponent>(Beast.Body)->GetAnimInstance()))
	{
		In->Suits[Beast.Kind].Fill(Beast.Moves->Now, Drawn->Bones);
		for (const int32 Wing : In->Wings[Beast.Kind])
		{
			Drawn->Bones[Wing].SetScale3D(FVector(FMath::Max(0.001f, Beast.Moves->Spread)));
		}
	}
}

void AFFAnimals::Fill(FYard& Yard)
{
	Yard.All.SetNum(FFAnimal::Of(Yard.What).Count);
	for (int32 Index = 0; Index < Yard.All.Num(); ++Index)
	{
		// No two of the same size.
		Make(Yard.All[Index], InYard(Yard.What), uint32(Index) + uint32(Yard.Middle.X), 0.92 + 0.14 * FFAnimal::Chance(uint32(Index), uint32(Yard.What), 7));
	}
}

void AFFAnimals::Empty(FYard& Yard)
{
	for (FBeast& Beast : Yard.All)
	{
		Remove(Beast);
	}
	Yard.All.Reset();
}

/// The number of the built kennel that is nearest to a place, or 0.
uint32 AFFAnimals::NearestKennel(const FVector& At) const
{
	uint32 Best = 0;
	double Least = 0.0;
	for (const TPair<uint32, FYard>& One : In->Yards)
	{
		const double Away = FVector::DistSquared2D(One.Value.Middle, At);
		if (One.Value.What == Kind::Dog && !One.Value.bOpen && (Best == 0 || Away < Least))
		{
			Best = One.Key;
			Least = Away;
		}
	}
	return Best;
}

/// The game is where the server says it is; which way it looks follows from its way.
void AFFAnimals::DrawWild(const FfFrame& Frame, const FVector& Eyes, float Time)
{
	const auto Yaw = [](const FVector2D& Way) { return FMath::RadiansToDegrees(FMath::Atan2(Way.Y, Way.X)); };
	// What lives in one country only, by its kind (crates/animals/src/wild.rs).
	constexpr uint8 Goose = 5, Goat = 6, Stag = 7, Sheep = 8, Horse = 9;
	// An older pack has their tame cousins only.
	const auto Has = [this](FFBeast::Kind Best, FFBeast::Kind Else) { return Meshes[int32(Best)] ? Best : Else; };
	TSet<uint32> There;
	for (size_t I = 0; I < Frame.animal_count; ++I)
	{
		const FfAnimal& Is = Frame.animals[I];
		There.Add(Is.id);
		FWild& One = In->Wild.FindOrAdd(Is.id);
		const FFPlace::Cm Cm = FFPlace::FromMetres(Is.feet.x, Is.feet.y, Is.feet.z);
		One.Beside.Step(Cm.Y / 100.0, Cm.X / 100.0, Is.fleeing ? 18.0 : 5.0, Time);
		const FVector At(Cm.X + One.Beside.North * 100.0, Cm.Y + One.Beside.East * 100.0, Cm.Z);
		if (!One.Beast.Body)
		{
			// Of fifteen in a row six deer are a herd and three boar a family (crates/world/src/wild.rs): one stag, and young ones.
			const uint32 Place = Is.id % 15;
			const bool bYoung = Is.kind < 3 && (Place == 6 || Place == 11 || Place == 12);
			const bool bHound = Is.kind == 4;
			const FFBeast::Kind Which = Is.kind == 1 ? FFBeast::Kind::Boar : Is.kind == 2 ? FFBeast::Kind::Hare : Is.kind == 3 ? FFBeast::Kind::Wolf : bHound ? FFBeast::Kind::Dog : Is.kind == Goose ? Has(FFBeast::Kind::WildGoose, FFBeast::Kind::Goose) : Is.kind == Goat ? Has(FFBeast::Kind::Goat, FFBeast::Kind::Sheep) : Is.kind == Sheep ? FFBeast::Kind::Sheep : Is.kind == Horse ? FFBeast::Kind::RidingHorse : Is.kind == Stag || Place == 0 ? FFBeast::Kind::Stag : FFBeast::Kind::Hind;
			Make(One.Beast, int32(Which), Is.id, (bHound || Is.kind == 3 ? 0.96 : Is.kind == Stag ? 1.04 : Is.kind == Horse ? 0.92 : bYoung ? 0.76 : 0.94) + 0.12 * FFAnimal::Chance(Is.id, 3, 7));
			// A hound has just left the nearest kennel, and one dog fewer lies there.
			One.bHound = bHound;
			One.Kennel = bHound ? NearestKennel(At) : 0;
			One.At = At;
			One.Yaw = 360.0 * FFAnimal::Chance(Is.id, 5, 7);
		}
		const FVector2D Moved(At - One.At);
		One.At = At;
		// Out of sight for a while: elsewhere, not fast.
		One.Speed = Moved.Size() > 300.0 ? FVector2D::ZeroVector : FMath::Lerp(One.Speed, Moved / FMath::Max(Time, 0.001f), 1.0 - FMath::Exp(-10.0 * Time));
		const bool bMoves = One.Speed.Size() > 12.0;
		if (bMoves)
		{
			One.Yaw += FMath::FindDeltaAngleDegrees(One.Yaw, Yaw(One.Speed)) * (1.0 - FMath::Exp(-7.0 * Time));
		}
		// A wolf that stops before somebody is about to bite (crates/world/src/beasts.rs): it crouches and looks at them.
		bool bLeaps = false;
		if (Is.kind == 3 && Moved.Size() < 60.0 * Time)
		{
			FVector2D Prey(Bites, 0.0);
			const auto Nears = [&Prey, &At](const FfPoint& Feet)
			{
				const FFPlace::Cm P = FFPlace::FromMetres(Feet.x, Feet.y, Feet.z);
				const FVector2D To(P.X - At.X, P.Y - At.Y);
				Prey = FMath::Abs(P.Z - At.Z) < Bites && To.Size() < Prey.Size() ? To : Prey;
			};
			if (Frame.me.player >= 0)
			{
				Nears(Frame.me.feet);
			}
			for (size_t K = 0; K < Frame.body_count; ++K)
			{
				Nears(Frame.bodies[K].feet);
			}
			bLeaps = Prey.Size() < Bites;
			if (bLeaps)
			{
				One.Yaw += FMath::FindDeltaAngleDegrees(One.Yaw, Yaw(Prey)) * (1.0 - FMath::Exp(-12.0 * Time));
			}
		}
		// Frightened geese go up, and come down with their wings still out.
		if (Is.kind == Goose)
		{
			const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
			const double Land = Link->Library().height(Link->Client(), FMath::RoundToInt32(Is.feet.x * 1000.0), FMath::RoundToInt32(Is.feet.z * 1000.0)) / 1000.0;
			One.Beast.bFlies = Is.feet.y - Land > (One.Beast.bFlies ? 0.03 : 0.06);
		}
		const double Away = FVector::Dist(At, Eyes);
		One.bAlert = !bLeaps && !bMoves && Away < Notices * (One.bAlert ? 1.15 : 1.0);
		// Whoever hunts does not graze.
		Move(One.Beast, At, One.Yaw, Time, bMoves || Is.fleeing || Is.kind == 3 || Is.kind == 4 ? 0.f : 1.f, One.bAlert, Yaw(FVector2D(Eyes - At)), false, true, 0.f, bLeaps ? 1.f : 0.f);
	}
	for (auto One = In->Wild.CreateIterator(); One; ++One)
	{
		if (!There.Contains(One.Key()))
		{
			// A hound that is gone is in its kennel again.
			if (!One.Value().bHound && FVector::Dist(One.Value().At, Eyes) < Shot)
			{
				One.Value().Gone = 0.f;
				In->Shot.Add(MoveTemp(One.Value()));
			}
			else
			{
				Remove(One.Value().Beast);
			}
			One.RemoveCurrent();
		}
	}
	for (int32 I = In->Shot.Num() - 1; I >= 0; --I)
	{
		FWild& One = In->Shot[I];
		One.Gone += Time;
		if (One.Gone > Lies)
		{
			Remove(One.Beast);
			In->Shot.RemoveAt(I);
			continue;
		}
		const double Deep = 60.0 * FMath::Max(0.f, One.Gone - (Lies - Sinks)) / Sinks;
		Move(One.Beast, One.At - FVector(0.0, 0.0, Deep), One.Yaw, Time, 0.f, false, One.Yaw, true, Deep <= 0.0);
	}
}

/// Horses that are ridden, that wait, and that pull a cart. FFFactory says where, together with their carts.
void AFFAnimals::DrawHorses(UFFLinkSubsystem& Link, const FfFrame& Frame, const FVector& Eyes, float Time)
{
	TMap<uint32, const FfVehicle*> Known;
	for (size_t I = 0; I < Frame.vehicle_count; ++I)
	{
		Known.Add(Frame.vehicles[I].entity, &Frame.vehicles[I]);
	}
	TSet<uint32> There;
	for (const FFFHorses::FHorse& Is : Link.Horses.Near)
	{
		There.Add(Is.Entity);
		FBeast& Beast = In->Horses.FindOrAdd(Is.Entity);
		const FFBeast::Kind What = Is.bCart ? FFBeast::Kind::CartHorse : FFBeast::Kind::RidingHorse;
		const FfVehicle* const* Of = Known.Find(Is.Entity);
		// A foal is small until it is grown.
		const double Size = !Is.bCart && Of && (*Of)->young ? 0.6 : 1.0;
		if (Beast.Body && Beast.Size != Size)
		{
			Remove(Beast);
			Beast = FBeast();
		}
		if (!Beast.Body)
		{
			Make(Beast, int32(What), Is.Entity, Size);
		}
		const bool bDown = Of && (*Of)->down, bRidden = Of && (*Of)->rider >= 0;
		// Whoever waits alone feeds now and then, and looks up at who comes.
		const FVector Way = Eyes - Is.At;
		const bool bAlone = !Is.bCart && !bRidden && !bDown;
		const bool bAlert = bAlone && Way.Size() < 600.0;
		const uint32 Moment = uint32((Frame.tick / 20 + Is.Entity * 7) / 15);
		const float Graze = bAlone && FFAnimal::Chance(Is.Entity, Moment, 7) < 0.6 ? 1.f : 0.f;
		Move(Beast, Is.At, Is.Yaw, Time, Graze, bAlert, FMath::RadiansToDegrees(FMath::Atan2(Way.Y, Way.X)), bDown, true);
		const FFBeast::Frame& Bones = In->Frames[Beast.Kind];
		const int32 Trunk = Bones.Is[FFBeast::Body];
		const FFPerson::Vec Sits = Beast.Moves->Now[Trunk] * (FFPerson::Vec{0.f, Saddle, 0.f} - Bones.Bones[Trunk].At);
		Link.Horses.Seats.Add(Is.Entity, Sits.Y);
		const int32 Skull = Bones.Is[FFBeast::Head];
		const auto Tied = [&](float Out) { return FFPersonSpace::To(Beast.Moves->Now[Skull] * (FFPerson::Vec{Out * Bit.X, Bit.Y, Bit.Z} - Bones.Bones[Skull].At)); };
		Link.Horses.Bits.Add(Is.Entity, {Tied(1.f), Tied(-1.f)});
	}
	for (auto One = In->Horses.CreateIterator(); One; ++One)
	{
		if (!There.Contains(One.Key()))
		{
			Link.Horses.Seats.Remove(One.Key());
			Link.Horses.Bits.Remove(One.Key());
			Remove(One.Value());
			One.RemoveCurrent();
		}
	}
}

/// The clockwork hounds. FFFactory leaves them out: they have bones at every distance at which they are seen.
void AFFAnimals::DrawClockworks(const FfFrame& Frame, const FVector& Eyes, float Time)
{
	TSet<uint32> There;
	for (size_t I = 0; I < Frame.vehicle_count; ++I)
	{
		const FfVehicle& Is = Frame.vehicles[I];
		const FFPlace::Cm P = FFPlace::FromMetres(Is.feet.x, Is.feet.y, Is.feet.z);
		const FVector At(P.X, P.Y, P.Z), Way = Eyes - At;
		if (Is.hound == 0 || Way.Size() > HorsesWithin)
		{
			continue;
		}
		There.Add(Is.entity);
		FBeast& Beast = In->Clockworks.FindOrAdd(Is.entity);
		if (!Beast.Body)
		{
			Make(Beast, int32(FFBeast::Kind::Clockhound), Is.entity, 1.0);
			const int32 Lamps = Beast.Moves ? CastChecked<USkeletalMeshComponent>(Beast.Body)->GetMaterialIndex(TEXT("beast_lamp")) : INDEX_NONE;
			Beast.Lamps = Lamps != INDEX_NONE ? Beast.Body->CreateAndSetMaterialInstanceDynamic(Lamps) : nullptr;
		}
		// Told to stay it sits; run down it lies there with its head on its paws.
		const bool bRunsOut = Is.wound == 0, bGrowls = Is.growls != 0 && !bRunsOut;
		if (Beast.Lamps && Beast.bDark != (bRunsOut || Is.down != 0))
		{
			Beast.bDark = !Beast.bDark;
			Beast.Lamps->SetScalarParameterValue(TEXT("Glow"), Beast.bDark ? 0.f : 1.f);
		}
		const float Rest = bRunsOut ? 1.f : Is.hound == 1 && !bGrowls ? 0.5f : 0.f;
		const bool bAlert = !bRunsOut && (bGrowls || Way.Size() < 700.0);
		const double Yaw = double(Is.heading) * 360.0 / 65536.0;
		Move(Beast, At, Yaw, Time, bRunsOut ? 0.75f : 0.f, bAlert, bGrowls ? Yaw : FMath::RadiansToDegrees(FMath::Atan2(Way.Y, Way.X)), Is.down != 0, true, Rest, bGrowls ? 1.f : 0.f, !bRunsOut);
	}
	for (auto One = In->Clockworks.CreateIterator(); One; ++One)
	{
		if (!There.Contains(One.Key()))
		{
			Remove(One.Value());
			One.RemoveCurrent();
		}
	}
}

void AFFAnimals::Tick(float DeltaTime)
{
	Super::Tick(DeltaTime);
	UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	const FfFrame* Frame = Link ? Link->Frame() : nullptr;
	const APlayerCameraManager* Camera = UGameplayStatics::GetPlayerCameraManager(this, 0);
	if (!Frame)
	{
		return;
	}
	const FVector Eyes = Camera ? Camera->GetCameraLocation() : FVector::ZeroVector;
	DrawWild(*Frame, Eyes, DeltaTime);
	DrawHorses(*Link, *Frame, Eyes, DeltaTime);
	DrawClockworks(*Frame, Eyes, DeltaTime);
	const double Time = (double(Frame->tick) + Frame->tick_part) * 0.05;
	TMap<uint32, int32> Out;
	for (const TPair<uint32, FWild>& One : In->Wild)
	{
		if (One.Value.Kennel != 0)
		{
			++Out.FindOrAdd(One.Value.Kennel);
		}
	}
	for (TPair<uint32, FYard>& One : In->Yards)
	{
		FYard& Yard = One.Value;
		const bool bNear = !Camera || FVector::DistSquared2D(Eyes, Yard.Middle) < Seen * Seen;
		if (bNear && Yard.All.IsEmpty())
		{
			Fill(Yard);
			Yard.bShown = true;
		}
		if (Yard.bShown != bNear)
		{
			Yard.bShown = bNear;
			for (const FBeast& Beast : Yard.All)
			{
				Beast.Body->SetVisibility(bNear, true);
			}
		}
		if (!bNear)
		{
			continue;
		}
		const int32 Stay = Yard.All.Num() - Out.FindRef(One.Key);
		for (int32 Index = 0; Index < Yard.All.Num(); ++Index)
		{
			// Those that are out after raiders are drawn with the game.
			Yard.All[Index].Body->SetVisibility(Index < Stay, true);
			if (Index >= Stay)
			{
				continue;
			}
			const FFAnimal::Pose Is = FFAnimal::At(Yard.What, One.Key, Index, Yard.Half, Time);
			// Unreal: X north, Y east, yaw clockwise from north.
			FVector Stands = Yard.Middle + FVector(Is.North * 100.0, Is.East * 100.0, 0.0);
			if (Yard.bOpen)
			{
				Stands.Z += Link->Library().height(Link->Client(), FMath::RoundToInt32(Stands.Y * 10.0), FMath::RoundToInt32(Stands.X * 10.0)) / 10.0;
			}
			// Dogs and geese mind who comes; sheep go on feeding.
			const FVector Way = Eyes - Stands;
			const bool bAlert = Yard.What != Kind::Sheep && Is.Gait < 0.05 && Way.Size() < 700.0;
			Move(Yard.All[Index], Stands, FMath::RadiansToDegrees(Is.Heading), DeltaTime, float(Is.Head), bAlert,
				FMath::RadiansToDegrees(FMath::Atan2(Way.Y, Way.X)), false, Yard.bOpen, float(bAlert && Yard.What == Kind::Dog ? FMath::Min(Is.Rest, 0.5) : Is.Rest));
		}
	}
}
