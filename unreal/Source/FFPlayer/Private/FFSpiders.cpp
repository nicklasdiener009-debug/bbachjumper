#include "FFSpiders.h"

#include "Components/StaticMeshComponent.h"
#include "Engine/GameInstance.h"
#include "Engine/StaticMesh.h"
#include "FFLibrary.h"
#include "FFPlace.h"
#include "Materials/MaterialInstanceDynamic.h"

namespace
{
	const FLinearColor SpiderBrass(.62f, .36f, .09f);
	const FLinearColor SpiderIron(.05f, .05f, .055f);
	const FLinearColor SpiderGlass(.25f, .75f, .8f);

	const TCHAR* const DiscMesh = TEXT("/Engine/BasicShapes/Cylinder.Cylinder");
	const TCHAR* const BallMesh = TEXT("/Engine/BasicShapes/Sphere.Sphere");
	const TCHAR* const BoxMesh = TEXT("/Engine/BasicShapes/Cube.Cube");

	/// Degrees that a leg swings to each side, and steps in a metre.
	constexpr double LegSwing = 16.0;
	constexpr double LegSteps = 3.0;
	/// Farther than this in one picture it did not walk there, in centimetres.
	constexpr double LegJump = 200.0;
}

AFFSpiders::AFFSpiders()
{
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
}

void AFFSpiders::BeginPlay()
{
	Super::BeginPlay();
	if (UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>())
	{
		Listening = Link->OnFrame.AddUObject(this, &AFFSpiders::OnFrame);
	}
}

void AFFSpiders::EndPlay(const EEndPlayReason::Type Why)
{
	if (UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>())
	{
		Link->OnFrame.Remove(Listening);
	}
	Super::EndPlay(Why);
}

AFFSpiders::FSpiderShape AFFSpiders::Make()
{
	const auto Group = [this](USceneComponent* On, const FVector& Place, const FRotator& Turn)
	{
		USceneComponent* Made = NewObject<USceneComponent>(this);
		Made->SetupAttachment(On);
		Made->SetRelativeLocationAndRotation(Place, Turn);
		Made->RegisterComponent();
		return Made;
	};
	const auto Shape = [this](USceneComponent* On, const TCHAR* Mesh, const FVector& Place, const FVector& Size,
		const FRotator& Turn, const FLinearColor& Colour)
	{
		UStaticMeshComponent* Made = NewObject<UStaticMeshComponent>(this);
		Made->SetupAttachment(On);
		Made->SetStaticMesh(LoadObject<UStaticMesh>(nullptr, Mesh));
		Made->bAffectDistanceFieldLighting = false;
		Made->SetRelativeLocationAndRotation(Place, Turn);
		Made->SetRelativeScale3D(Size);
		Made->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		Made->RegisterComponent();
		if (UMaterialInstanceDynamic* Painted = Made->CreateAndSetMaterialInstanceDynamic(0))
		{
			Painted->SetVectorParameterValue(TEXT("Color"), Colour);
		}
	};
	// It is 50 cm wide and long and 40 cm high, and looks along X.
	FSpiderShape New;
	USceneComponent* Root = Group(RootComponent, FVector::ZeroVector, FRotator::ZeroRotator);
	New.Root = Root;
	Shape(Root, BallMesh, FVector(-4, 0, 22), FVector(.26, .22, .18), FRotator::ZeroRotator, SpiderBrass);
	Shape(Root, BallMesh, FVector(12, 0, 22), FVector(.12, .12, .11), FRotator::ZeroRotator, SpiderIron);
	Shape(Root, BallMesh, FVector(17, 0, 23), FVector(.05, .06, .06), FRotator::ZeroRotator, SpiderGlass);
	USceneComponent* Wheel = Group(Root, FVector(-5, 0, 32), FRotator::ZeroRotator);
	New.Wheel = Wheel;
	Shape(Wheel, DiscMesh, FVector::ZeroVector, FVector(.12, .12, .015), FRotator::ZeroRotator, SpiderIron);
	Shape(Wheel, BoxMesh, FVector(0, 0, 2), FVector(.15, .02, .02), FRotator::ZeroRotator, SpiderBrass);
	for (int32 Leg = 0; Leg < 8; ++Leg)
	{
		// Four on each side, the front ones reaching forward and the hind ones back.
		const bool bRight = Leg >= 4;
		const double Out = (bRight ? 1 : -1) * (45.0 + 30.0 * (Leg % 4));
		USceneComponent* Hip = Group(Root, FVector(7.0 - 6.0 * (Leg % 4), bRight ? 7 : -7, 22), FRotator(0, Out, 0));
		New.Legs[Leg] = Hip;
		Shape(Hip, BoxMesh, FVector(6, 0, 5), FVector(.15, .018, .018), FRotator(40, 0, 0), SpiderIron);
		Shape(Hip, BoxMesh, FVector(15, 0, -6), FVector(.33, .014, .014), FRotator(-75, 0, 0), SpiderIron);
	}
	return New;
}

void AFFSpiders::OnFrame(const FfFrame& Frame)
{
	TSet<uint32> There;
	for (size_t I = 0; I < Frame.spider_count; ++I)
	{
		const FfSpider& Is = Frame.spiders[I];
		There.Add(Is.spider);
		const FVector At = FFPlace::Vector(Is.feet);
		FSpiderShape* One = Spiders.Find(Is.spider);
		if (!One)
		{
			One = &Spiders.Add(Is.spider, Make());
			One->At = At;
		}
		const double Moved = FVector::Dist(At, One->At);
		One->Way += Moved < LegJump ? Moved / 100.0 : 0.0;
		One->At = At;
		if (!One->Root.IsValid())
		{
			continue;
		}
		// What has stopped has tipped over.
		One->Root->SetWorldLocationAndRotation(At, FRotator(0.0, FFPlace::Yaw(Is.turn), Is.lies ? 24.0 : 0.0));
		if (One->Wheel.IsValid())
		{
			One->Wheel->SetRelativeRotation(FRotator(0.0, FMath::Fmod(One->Way * 180.0, 360.0), 0.0));
		}
		for (int32 Leg = 0; Leg < 8; ++Leg)
		{
			if (!One->Legs[Leg].IsValid())
			{
				continue;
			}
			const double Out = (Leg >= 4 ? 1 : -1) * (45.0 + 30.0 * (Leg % 4));
			// Every other leg goes with the first.
			const double Turned = LegSwing * FMath::Sin(One->Way * LegSteps * UE_DOUBLE_TWO_PI + ((Leg + Leg / 4) % 2 ? UE_DOUBLE_PI : 0.0));
			One->Legs[Leg]->SetRelativeRotation(FRotator(Is.lies ? 35.0 : 0.0, Out + (Is.lies ? 0.0 : Turned), 0.0));
		}
	}
	for (auto One = Spiders.CreateIterator(); One; ++One)
	{
		if (There.Contains(One.Key()))
		{
			continue;
		}
		if (USceneComponent* Root = One.Value().Root.Get())
		{
			TArray<USceneComponent*> Parts;
			Root->GetChildrenComponents(true, Parts);
			for (USceneComponent* Part : Parts)
			{
				Part->DestroyComponent();
			}
			Root->DestroyComponent();
		}
		One.RemoveCurrent();
	}
}
