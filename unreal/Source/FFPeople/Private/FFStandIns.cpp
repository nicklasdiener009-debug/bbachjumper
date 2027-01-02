#include "FFStandIns.h"

#include "Components/StaticMeshComponent.h"
#include "Engine/GameInstance.h"
#include "Engine/StaticMesh.h"
#include "EngineUtils.h"
#include "FFDoings.h"
#include "FFInside.h"
#include "FFLibrary.h"
#include "FFLinkSubsystem.h"
#include "FFPeople.h"
#include "FFPlace.h"
#include "FFSize.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "UObject/ConstructorHelpers.h"

using namespace FFPerson;

namespace
{
	// Centimetres. The arm and blade are where the fight rules have them.
	const FLinearColor Plate(.045f, .045f, .05f);
	const FLinearColor Thing(.32f, .18f, .07f);
	const FLinearColor Brass(.45f, .30f, .08f);
	constexpr double Hip = 85.0, Shoulder = 140.0, Arm = 47.0, Blade = 95.0;
	/// So far one step goes, and a leg swings at most, in degrees.
	constexpr double Step = 75.0, Swing = 35.0;
}

struct AFFStandIns::FOne
{
	USceneComponent* Root;
	USceneComponent* Upper; // turns about the hips
	USceneComponent* Head;
	USceneComponent* Legs[2];
	USceneComponent* Arms[2]; // left, right, about the shoulders
	UStaticMeshComponent* Sword;
	UStaticMeshComponent* Held;
	UStaticMeshComponent* Shield;
	UStaticMeshComponent* Worn[7]; // as in FfBody.worn
	TArray<UStaticMeshComponent*> Skin;
	FVector Was = FVector::ZeroVector;
	double Walked = 0.0;
	double Speed = 0.0;
	uint32 Team = MAX_uint32;
};

struct AFFStandIns::FInside
{
	TArray<FOne> All;
	TMap<uint32, int32> Of;
	TArray<UStaticMeshComponent*> Shafts; // one for each arrow in the air, kept for the next ones
	TArray<UStaticMeshComponent*> Marks; // one for each spell's mark, kept in the same way
	TWeakObjectPtr<AFFPeople> People;
};

AFFStandIns::AFFStandIns()
{
	PrimaryActorTick.bCanEverTick = true;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
	static ConstructorHelpers::FObjectFinder<UStaticMesh> C(TEXT("/Engine/BasicShapes/Cylinder.Cylinder"));
	static ConstructorHelpers::FObjectFinder<UStaticMesh> S(TEXT("/Engine/BasicShapes/Sphere.Sphere"));
	static ConstructorHelpers::FObjectFinder<UStaticMesh> B(TEXT("/Engine/BasicShapes/Cube.Cube"));
	Cylinder = C.Object;
	Ball = S.Object;
	Box = B.Object;
}

void AFFStandIns::BeginPlay()
{
	Super::BeginPlay();
	In = MakeShared<FInside>();
}

int32 AFFStandIns::Make()
{
	FOne One;
	const auto Joint = [this](USceneComponent* On, const FVector& At)
	{
		USceneComponent* Made = NewObject<USceneComponent>(this);
		Made->SetupAttachment(On);
		Made->SetRelativeLocation(At);
		Made->RegisterComponent();
		Parts.Add(Made);
		return Made;
	};
	const auto Shape = [this, &One](USceneComponent* On, UStaticMesh* Mesh, const FVector& At, const FVector& Size)
	{
		UStaticMeshComponent* Made = NewObject<UStaticMeshComponent>(this);
		Made->SetStaticMesh(Mesh);
		Made->SetupAttachment(On);
		Made->SetRelativeLocation(At);
		// the basic shapes are 100 cm across
		Made->SetRelativeScale3D(Size / 100.0);
		Made->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		Made->RegisterComponent();
		Parts.Add(Made);
		One.Skin.Add(Made);
		return Made;
	};
	One.Root = Joint(RootComponent, FVector::ZeroVector);
	One.Upper = Joint(One.Root, FVector(0.0, 0.0, Hip));
	Shape(One.Upper, Cylinder, FVector(0.0, 0.0, 33.0), FVector(30.0, 42.0, 66.0));
	One.Head = Joint(One.Upper, FVector(0.0, 0.0, 70.0));
	Shape(One.Head, Ball, FVector(0.0, 0.0, 13.0), FVector(24.0, 24.0, 28.0));
	Shape(One.Head, Box, FVector(13.0, 0.0, 13.0), FVector(8.0, 6.0, 6.0)); // a nose, so that the look is seen
	for (int32 Side = 0; Side < 2; ++Side)
	{
		const double Out = Side ? 1.0 : -1.0;
		One.Legs[Side] = Joint(One.Root, FVector(0.0, 11.0 * Out, Hip));
		Shape(One.Legs[Side], Cylinder, FVector(0.0, 0.0, -Hip / 2.0), FVector(17.0, 17.0, Hip));
		One.Arms[Side] = Joint(One.Upper, FVector(0.0, 27.0 * Out, Shoulder - Hip));
		Shape(One.Arms[Side], Cylinder, FVector(0.0, 0.0, -30.0), FVector(11.0, 11.0, 62.0));
	}
	// what is held and worn keeps its own colour
	const auto Extra = [&One, &Shape](USceneComponent* On, UStaticMesh* Mesh, const FVector& At, const FVector& Size, const FLinearColor& Colour)
	{
		UStaticMeshComponent* Made = Shape(On, Mesh, At, Size);
		One.Skin.Pop();
		if (UMaterialInstanceDynamic* Paint = Made->CreateAndSetMaterialInstanceDynamic(0))
		{
			Paint->SetVectorParameterValue(TEXT("Color"), Colour);
		}
		return Made;
	};
	One.Held = Extra(One.Arms[1], Box, FVector(6.0, 0.0, -64.0), FVector(16.0, 16.0, 16.0), Thing);
	// head, chest, belly, left and right arm, left and right leg
	One.Worn[0] = Extra(One.Head, Cylinder, FVector(0.0, 0.0, 26.0), FVector(28.0, 28.0, 10.0), Plate);
	One.Worn[1] = Extra(One.Upper, Cylinder, FVector(0.0, 0.0, 48.0), FVector(34.0, 46.0, 34.0), Plate);
	One.Worn[2] = Extra(One.Upper, Cylinder, FVector(0.0, 0.0, 19.0), FVector(33.0, 45.0, 22.0), Plate);
	for (int32 Side = 0; Side < 2; ++Side)
	{
		One.Worn[3 + Side] = Extra(One.Arms[Side], Box, FVector(0.0, 0.0, -20.0), FVector(15.0, 15.0, 32.0), Plate);
		One.Worn[5 + Side] = Extra(One.Legs[Side], Box, FVector(0.0, 0.0, -55.0), FVector(20.0, 20.0, 45.0), Plate);
	}
	One.Sword = Shape(One.Root, Box, FVector::ZeroVector, FVector(Blade, 5.0, 1.5));
	One.Skin.Pop(); // steel keeps its own colour
	One.Shield = Extra(One.Root, Box, FVector(40.0, -20.0, 115.0), FVector(6.0, 50.0, 65.0), Thing);
	return In->All.Add(MoveTemp(One));
}

void AFFStandIns::Tick(float DeltaTime)
{
	Super::Tick(DeltaTime);
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	const FfFrame* Frame = Link ? Link->Frame() : nullptr;
	if (!In->People.IsValid())
	{
		const TActorIterator<AFFPeople> Found(GetWorld());
		In->People = Found ? *Found : nullptr;
	}
	const bool bDrawnElsewhere = In->People.IsValid() && In->People->Draws();
	TSet<uint32> There;

	const auto Stand = [this, &There, DeltaTime](uint32 Player, uint32 Team, const FfPoint& Feet, double Yaw, double Size) -> FOne&
	{
		const int32* Has = In->Of.Find(Player);
		const bool bNew = !Has;
		const int32 Index = Has ? *Has : In->Of.Add(Player, Make());
		There.Add(Player);
		FOne& One = In->All[Index];
		const FVector At = FFPlace::Vector(Feet);
		const double Went = bNew ? 0.0 : FVector::Dist2D(At, One.Was) / Size;
		One.Was = At;
		if (Went < 200.0) // further in one picture is a jump, not a step
		{
			One.Walked += Went;
			One.Speed = FMath::FInterpTo(One.Speed, Went / FMath::Max(DeltaTime, 0.001f), DeltaTime, 10.f);
		}
		One.Root->SetVisibility(true, true);
		One.Root->SetWorldLocationAndRotation(At, FRotator(0.0, Yaw, 0.0));
		One.Root->SetWorldScale3D(FVector(Size));
		if (One.Team != Team)
		{
			One.Team = Team;
			for (UStaticMeshComponent* Part : One.Skin)
			{
				if (UMaterialInstanceDynamic* Paint = Part->CreateAndSetMaterialInstanceDynamic(0))
				{
					// the clockwork guards of a ruin are numbered from 2^31 on: brass, so nobody takes one for a player
					const bool bGuard = Player >= 0x80000000u;
					Paint->SetVectorParameterValue(TEXT("Color"), bGuard ? Brass : FFTeamColours[Team % UE_ARRAY_COUNT(FFTeamColours)]);
				}
			}
		}
		const double Legs = Swing * FMath::Min(One.Speed / 300.0, 1.0) * FMath::Sin(One.Walked / Step * UE_PI);
		for (int32 Side = 0; Side < 2; ++Side)
		{
			const double Way = Side ? -1.0 : 1.0;
			One.Legs[Side]->SetRelativeRotation(FRotator(Legs * Way, 0.0, 0.0));
			One.Arms[Side]->SetRelativeRotation(FRotator(-Legs * Way * 0.7, 0.0, 0.0));
		}
		One.Upper->SetRelativeLocationAndRotation(FVector(0.0, 0.0, Hip), FRotator::ZeroRotator);
		One.Head->SetRelativeRotation(FRotator::ZeroRotator);
		One.Sword->SetVisibility(false);
		One.Held->SetVisibility(false);
		One.Shield->SetVisibility(false);
		for (UStaticMeshComponent* Piece : One.Worn)
		{
			Piece->SetVisibility(false);
		}
		return One;
	};
	const auto Dress = [](FOne& One, const FfBody& Is)
	{
		for (int32 Place = 0; Place < 7; ++Place)
		{
			One.Worn[Place]->SetVisibility(Is.worn[Place] >= 0);
		}
	};

	if (Frame && Frame->state == FF_PLAYING)
	{
		TMap<uint32, int32> Armed; // player to sword
		for (size_t I = 0; I < Frame->fights->sword_count; ++I)
		{
			Armed.Add(Frame->fights->swords[I].player, int32(I));
		}
		for (size_t I = 0; !bDrawnElsewhere && I < Frame->body_count; ++I)
		{
			const FfBody& Is = Frame->bodies[I];
			if (Armed.Contains(Is.player))
			{
				continue;
			}
			FOne& One = Stand(Is.player, Is.team, Is.feet, FFPlace::Yaw(Is.turn), FFPerson::SizeOf(Is));
			Dress(One, Is);
			One.Held->SetVisibility(Is.in_hand >= 0);
			const Work Now = FFPerson::Of(Is, *Frame);
			// A pitch of a joint is up for the head; a hanging arm comes forward and up with it.
			One.Head->SetRelativeRotation(FRotator(FMath::Clamp(FMath::RadiansToDegrees(Now.LookUp), -50.f, 50.f), 0.0, 0.0));
			const double T = Now.For;
			double Left = -1.0, Right = -1.0, Bend = 0.0;
			switch (Now.What)
			{
			case Does::Building:
			case Does::Repairing:
			{
				// one blow a second, it lands at 0.45 s: the arm goes up slowly and down fast
				const double Part = FMath::Fmod(T, 1.0);
				Right = Part < 0.3 ? FMath::Lerp(60.0, 140.0, Part / 0.3) : Part < 0.45 ? FMath::Lerp(140.0, 50.0, (Part - 0.3) / 0.15) : FMath::Lerp(50.0, 60.0, (Part - 0.45) / 0.55);
				Left = 55.0;
				break;
			}
			case Does::Chopping:
			case Does::Mining:
			case Does::Digging: Left = Right = 95.0 + 50.0 * FMath::Sin(T * UE_PI * 1.2); break;
			case Does::TakingAway: Left = Right = 80.0 + 20.0 * FMath::Sin(T * UE_PI * 2.0); break;
			case Does::Working: Right = 75.0 + 25.0 * FMath::Sin(T * UE_PI * 1.25); Left = 60.0; break;
			case Does::Listening:
			case Does::Carrying: Left = Right = 70.0; break;
			case Does::Reaping:
			case Does::Gathering: Bend = 50.0 + 12.0 * FMath::Sin(T * UE_PI); Left = 40.0; Right = 70.0 + 25.0 * FMath::Sin(T * UE_PI * 2.0); break;
			case Does::Crafting: Left = 55.0; Right = 55.0 + 15.0 * FMath::Sin(T * UE_PI * 3.0); break;
			case Does::Climbing: Left = 130.0 + 35.0 * FMath::Sin(T * UE_PI * 2.0); Right = 130.0 - 35.0 * FMath::Sin(T * UE_PI * 2.0); break;
			default: break;
			}
			if (Left >= 0.0) { One.Arms[0]->SetRelativeRotation(FRotator(Left, 0.0, 0.0)); }
			if (Right >= 0.0) { One.Arms[1]->SetRelativeRotation(FRotator(Right, 0.0, 0.0)); }
			One.Upper->SetRelativeRotation(FRotator(-Bend, 0.0, 0.0));
		}
		for (size_t I = 0; !bDrawnElsewhere && I < Frame->fights->sword_count; ++I)
		{
			const FfSword& Is = Frame->fights->swords[I];
			const FfBody* Body = MakeArrayView(Frame->bodies, int32(Frame->body_count)).FindByPredicate([&Is](const FfBody& One) { return One.player == Is.player; });
			FOne& One = Stand(Is.player, Is.team, Is.feet, Is.turn, Body ? FFPerson::SizeOf(*Body) : 1.0);
			const bool bLies = Is.doing == FF_LIES;
			for (size_t B = 0; !Is.own && B < Frame->body_count; ++B)
			{
				if (Frame->bodies[B].player == Is.player)
				{
					Dress(One, Frame->bodies[B]);
				}
			}
			const FVector From = FVector(0.0, 0.0, Shoulder + Is.lift * 100.0)
				+ FRotator(0.45 * Is.pitch - 32.0, 0.62 * Is.yaw, 0.0).Vector() * (Arm + Is.reach * 100.0);
			// a bow (5) is held upright across the way it shoots, and so is a staff (7 to 9)
			const bool bBow = Is.weapon == 5 || Is.weapon >= 7;
			const FRotator Points(Is.pitch + (bBow ? 90.0 : 0.0), Is.yaw, 0.0);
			One.Sword->SetRelativeLocationAndRotation(From + Points.Vector() * (bBow ? 0.0 : Blade / 2.0), Points);
			if (Is.weapon == 6) // the shield is raised while its owner guards
			{
				One.Shield->SetRelativeLocation(Is.doing == FF_GUARDS ? FVector(45.0, -8.0, 135.0) : FVector(25.0, -35.0, 95.0));
				One.Shield->SetVisibility(!bLies);
			}
			One.Sword->SetVisibility(!bLies);
			// The right arm points from its shoulder to the hand: a hanging arm is straight down.
			const FVector To = From - FVector(0.0, 27.0, Shoulder);
			One.Arms[1]->SetRelativeRotation(FQuat::FindBetweenVectors(FVector(0.0, 0.0, -1.0), To).Rotator());
			if (bLies || Is.doing == FF_REELS)
			{
				One.Root->SetWorldRotation(FRotator(bLies ? 85.0 : 12.0, Is.turn, 0.0));
			}
			if (Is.own)
			{
				// the own eyes are inside the own head: only the arm and the blade
				for (UStaticMeshComponent* Part : One.Skin)
				{
					Part->SetVisibility(Part->GetAttachParent() == One.Arms[1]);
				}
			}
		}
	}
	size_t Flying = 0;
	if (Frame && Frame->state == FF_PLAYING)
	{
		Flying = Frame->fights->arrow_count;
		for (size_t I = 0; I < Flying; ++I)
		{
			if (I >= size_t(In->Shafts.Num()))
			{
				UStaticMeshComponent* Made = NewObject<UStaticMeshComponent>(this);
				Made->SetStaticMesh(Box);
				Made->SetupAttachment(RootComponent);
				Made->SetRelativeScale3D(FVector(0.8, 0.025, 0.025));
				Made->SetCollisionEnabled(ECollisionEnabled::NoCollision);
				Made->RegisterComponent();
				Parts.Add(Made);
				In->Shafts.Add(Made);
			}
			const FfArrow& Is = Frame->fights->arrows[I];
			In->Shafts[I]->SetWorldLocationAndRotation(FFPlace::Vector(Is.at), FFPlace::Vector(Is.way).Rotation());
			In->Shafts[I]->SetVisibility(true);
		}
	}
	// A flat disc where a spell will burst, as wide as it reaches; it grows full as the moment comes.
	size_t Lying = 0;
	if (Frame && Frame->state == FF_PLAYING)
	{
		Lying = Frame->fights->spell_count;
		for (size_t I = 0; I < Lying; ++I)
		{
			if (I >= size_t(In->Marks.Num()))
			{
				UStaticMeshComponent* Made = NewObject<UStaticMeshComponent>(this);
				Made->SetStaticMesh(Cylinder);
				Made->SetupAttachment(RootComponent);
				Made->SetCollisionEnabled(ECollisionEnabled::NoCollision);
				Made->RegisterComponent();
				Parts.Add(Made);
				In->Marks.Add(Made);
			}
			const FfSpell& Is = Frame->fights->spells[I];
			// The cloud of a burst flask is smoke and fire of its own (FFEffects), no disc.
			if (Is.spell == 3 && Is.by < 6)
			{
				In->Marks[I]->SetVisibility(false);
				continue;
			}
			const double Wide = 2.0 * Is.radius * FMath::Clamp(1.0 - 0.3 * Is.left, 0.6, 1.0);
			In->Marks[I]->SetWorldLocation(FFPlace::Vector(Is.at) + FVector(0.0, 0.0, 4.0));
			In->Marks[I]->SetRelativeScale3D(FVector(Wide, Wide, 0.04));
			In->Marks[I]->SetVisibility(true);
		}
	}
	for (size_t I = Lying; I < size_t(In->Marks.Num()); ++I)
	{
		In->Marks[I]->SetVisibility(false);
	}
	for (size_t I = Flying; I < size_t(In->Shafts.Num()); ++I)
	{
		In->Shafts[I]->SetVisibility(false);
	}
	for (const TPair<uint32, int32>& One : In->Of)
	{
		if (!There.Contains(One.Key))
		{
			In->All[One.Value].Root->SetVisibility(false, true);
		}
	}
}
