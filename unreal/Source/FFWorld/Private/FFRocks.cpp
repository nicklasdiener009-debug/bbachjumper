#include "FFRocks.h"

#include "Components/InstancedStaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "FFCopies.h"
#include "FFLandLooks.h"
#include "FFLinkSubsystem.h"
#include "FFPlace.h"
#include "GameFramework/Actor.h"
#include "Kismet/KismetMaterialLibrary.h"
#include "Materials/MaterialParameterCollection.h"

namespace
{
	/// So many clouds of dust at once; the oldest makes room. Seconds between two, how long each rises, and how large.
	constexpr int32 Clouds = 40;
	constexpr float CloudEvery = .07f, Rising = .7f, Gone = 4.f;
	constexpr double CloudSize = 3.2;
	/// Slower and smaller rocks raise none: metres a second, and metres.
	constexpr float DustFrom = 4.f, DustSize = .5f;
	/// The grey of a rock without moss.
	const FVector3f Bare(.92f, .88f, .84f);

	float Clock(AActor& Land)
	{
		UMaterialParameterCollection* Air = LoadObject<UMaterialParameterCollection>(nullptr, TEXT("/Game/Made/Effects/Air.Air"), nullptr, LOAD_NoWarn);
		return Air ? UKismetMaterialLibrary::GetScalarParameterValue(&Land, Air, TEXT("Time")) : 0.f;
	}
}

void FFFRocks::Clear()
{
	for (TWeakObjectPtr<UInstancedStaticMeshComponent>& One : Shown)
	{
		if (One.IsValid())
		{
			One->DestroyComponent();
		}
	}
	if (Dust.IsValid())
	{
		Dust->DestroyComponent();
	}
	Shown.Empty();
	Dust = nullptr;
	Since.Empty();
	Rises.Empty();
	NextCloud = 0;
}

void FFFRocks::Tick(AActor& Land, const UFFLinkSubsystem& Link, const UFFLandLooks& Looks, float Seconds)
{
	TArray<FfRock, TInlineAllocator<64>> List;
	List.SetNumUninitialized(64);
	size_t Count = Link.Library().rocks(Link.Client(), List.GetData(), List.Num());
	if (Count > size_t(List.Num()))
	{
		List.SetNumUninitialized(int32(Count));
		Count = FMath::Min(Count, Link.Library().rocks(Link.Client(), List.GetData(), List.Num()));
	}
	const FFFLandLook* Look = Looks.Things.Find(TEXT("boulder"));
	if (!Count || !Look || Look->Shapes.IsEmpty())
	{
		if (Shown.Num())
		{
			Clear();
		}
		return;
	}
	TArray<TArray<FTransform>> Places;
	Places.SetNum(Look->Shapes.Num());
	TArray<FVector> Dusty;
	for (size_t i = 0; i < Count; ++i)
	{
		const FfRock& One = List[i];
		// The same rock keeps its shape: nothing else about it stays the same in the list.
		const int32 Which = int32(FMath::RoundToInt64(One.size * 1000.f) % Look->Shapes.Num());
		const UStaticMesh* Shape = Look->Shapes[Which];
		if (!Shape)
		{
			continue;
		}
		const FBoxSphereBounds Bounds = Shape->GetBounds();
		const double Scale = One.size * 100.0 / FMath::Max(2.0 * Bounds.BoxExtent.GetMax(), 1.0);
		const FFPlace::Cm At = FFPlace::FromMillimetres(One.at.x, One.at.y, One.at.z);
		const FVector Middle(At.X, At.Y, At.Z);
		const double Angle = One.heading * 2.0 * UE_DOUBLE_PI;
		const FVector Way(FMath::Cos(Angle), FMath::Sin(Angle), 0.0);
		const FQuat Turned(FVector::CrossProduct(FVector::UpVector, Way), One.roll * 2.0 * UE_DOUBLE_PI);
		// It turns about its middle, not about its foot.
		Places[Which].Emplace(Turned, Middle - Turned.RotateVector(Bounds.Origin * Scale), FVector(Scale));
		if (One.speed > DustFrom && One.size > DustSize)
		{
			Dusty.Add(Middle - FVector(0, 0, One.size * 40.0));
		}
	}
	Shown.SetNum(Look->Shapes.Num());
	for (int32 i = 0; i < Shown.Num(); ++i)
	{
		UInstancedStaticMeshComponent* Now = Shown[i].Get();
		if (Now && Now->GetInstanceCount() == Places[i].Num())
		{
			Now->BatchUpdateInstancesTransforms(0, Places[i], true, true);
			continue;
		}
		if (Now)
		{
			Now->DestroyComponent();
			Shown[i] = nullptr;
		}
		if (Places[i].Num())
		{
			FFFCopies Copies;
			Copies.Moves = true;
			Copies.Tints.Init(Bare, Places[i].Num());
			Copies.Places = MoveTemp(Places[i]);
			Shown[i] = Copies.PutUp(&Land, Look->Shapes[i]);
		}
	}
	Raise(Land, Dusty, Seconds);
	Settle(Land);
}

/// A new cloud where one of the rocks is just now.
void FFFRocks::Raise(AActor& Land, TConstArrayView<FVector> Where, float Seconds)
{
	Wait -= Seconds;
	if (Where.IsEmpty() || Wait > 0.f)
	{
		return;
	}
	Wait = CloudEvery;
	if (!Dust.IsValid())
	{
		UStaticMesh* Cloud = LoadObject<UStaticMesh>(nullptr, TEXT("/Game/Made/Effects/dust.dust"), nullptr, LOAD_NoWarn);
		if (!Cloud)
		{
			return;
		}
		UInstancedStaticMeshComponent* New = NewObject<UInstancedStaticMeshComponent>(&Land);
		New->SetMobility(EComponentMobility::Movable);
		New->bAffectDistanceFieldLighting = false;
		New->SetStaticMesh(Cloud);
		New->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		New->SetCastShadow(false);
		New->SetNumCustomDataFloats(4);
		New->SetupAttachment(Land.GetRootComponent());
		for (int32 i = 0; i < Clouds; ++i)
		{
			New->AddInstance(FTransform(FQuat::Identity, Where[0], FVector::ZeroVector), true);
		}
		New->RegisterComponent();
		Land.AddInstanceComponent(New);
		Dust = New;
		Since.Init(0.f, Clouds);
		Rises.Init(false, Clouds);
	}
	const int32 i = NextCloud++ % Clouds;
	const float Now = Clock(Land);
	const double Size = CloudSize * (.8 + .5 * FMath::Frac(NextCloud * .618));
	Dust->UpdateInstanceTransform(i, FTransform(FQuat::Identity, Where[NextCloud * 7 % Where.Num()], FVector(Size)), true, false, true);
	// What ff_draw.h says of a cloud: a number of its own, how bright, whether it has stopped, and since when.
	const float Numbers[] = {FMath::Frac(NextCloud * .37f), 1.f, 0.f, Now};
	Dust->SetCustomData(i, Numbers, true);
	Since[i] = Now;
	Rises[i] = true;
}

/// Nothing new rises from a cloud after a moment: what is in the air drifts off.
void FFFRocks::Settle(AActor& Land)
{
	if (!Dust.IsValid())
	{
		return;
	}
	const float Now = Clock(Land);
	for (int32 i = 0; i < Since.Num(); ++i)
	{
		if (Rises[i] && Now > Since[i] + Rising)
		{
			Rises[i] = false;
			Dust->SetCustomDataValue(i, 2, 1.f, false);
			Dust->SetCustomDataValue(i, 3, Since[i] + Rising, true);
		}
		else if (!Rises[i] && Since[i] > 0.f && Now > Since[i] + Rising + Gone)
		{
			Since[i] = 0.f;
			FTransform At;
			Dust->GetInstanceTransform(i, At, true);
			At.SetScale3D(FVector::ZeroVector);
			Dust->UpdateInstanceTransform(i, At, true, true, true);
		}
	}
}
