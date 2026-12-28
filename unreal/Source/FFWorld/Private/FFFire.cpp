#include "FFFire.h"

#include "Components/InstancedStaticMeshComponent.h"
#include "Components/PointLightComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/Texture2D.h"
#include "FFLinkSubsystem.h"
#include "FFPlace.h"
#include "GameFramework/Actor.h"
#include "Kismet/KismetMaterialLibrary.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialParameterCollection.h"

namespace
{
	/// The side of a square in cm, and how many of them the picture of the burnt ground has along a side. It lies on the
	/// world again and again: FF_BURNT comes from at most 400 m off, so none is seen twice. As BURNT in Make/land_numbers.py.
	constexpr double FireSquare = 800.0;
	constexpr int32 BurntPoints = 128;
	/// More squares than may burn at once in sight. Each has so many flames and columns of smoke.
	constexpr int32 FirePlaces = 96, FlamesEach = 14, SmokesEach = 2;
	/// A flame of the effect is a metre high; and how much larger than over a chimney the smoke is.
	constexpr float FlameSmall = .9f, FlameLarge = 1.9f, SmokeSize = 1.7f;
	/// What has risen goes on drifting for so many seconds.
	constexpr float SmokeDrifts = 8.f;
	/// So many steps from green to black: at each the grass is put up anew.
	constexpr int32 BurntSteps = 3;

	/// A number from 0 to 1 that stays the same for a place.
	float FireDice(FIntPoint At, int32 Which)
	{
		return FMath::Frac(FMath::Abs(FMath::Sin(At.X * 12.9898f + At.Y * 78.233f + Which * 37.719f)) * 4375.85f);
	}

	float FireClock(AActor& Land)
	{
		UMaterialParameterCollection* Air = LoadObject<UMaterialParameterCollection>(nullptr, TEXT("/Game/Made/Effects/Air.Air"), nullptr, LOAD_NoWarn);
		return Air ? UKismetMaterialLibrary::GetScalarParameterValue(&Land, Air, TEXT("Time")) : 0.f;
	}

	FIntPoint FireSquareAt(const FVector& Place)
	{
		return FIntPoint(FMath::FloorToInt32(Place.X / FireSquare), FMath::FloorToInt32(Place.Y / FireSquare));
	}
}

void FFFFire::Clear()
{
	for (UInstancedStaticMeshComponent* One : {Flames.Get(), Smoke.Get()})
	{
		if (One)
		{
			One->DestroyComponent();
		}
	}
	if (Glow.IsValid())
	{
		Glow->DestroyComponent();
	}
	Flames = Smoke = nullptr;
	Glow = nullptr;
	Squares.Empty();
	Slots.Empty();
}

float FFFFire::Black(const FVector& Foot) const
{
	if (Squares.IsEmpty())
	{
		return 0.f;
	}
	// Between the middles of four squares, as the ground's material reads its picture.
	const double X = Foot.X / FireSquare - .5, Y = Foot.Y / FireSquare - .5;
	const FIntPoint Low(FMath::FloorToInt32(X), FMath::FloorToInt32(Y));
	const auto Of = [this, Low](int32 North, int32 East)
	{
		const FSquare* One = Squares.Find(Low + FIntPoint(North, East));
		return One ? One->Black : 0.f;
	};
	return float(FMath::BiLerp(Of(0, 0), Of(1, 0), Of(0, 1), Of(1, 1), float(X - Low.X), float(Y - Low.Y)));
}

UInstancedStaticMeshComponent* FFFFire::PutUp(AActor& Land, const TCHAR* Name, int32 Count) const
{
	UStaticMesh* Mesh = LoadObject<UStaticMesh>(nullptr, *FString::Printf(TEXT("/Game/Made/Effects/%s.%s"), Name, Name), nullptr, LOAD_NoWarn);
	if (!Mesh)
	{
		return nullptr;
	}
	UInstancedStaticMeshComponent* New = NewObject<UInstancedStaticMeshComponent>(&Land);
	New->SetMobility(EComponentMobility::Movable);
	New->bAffectDistanceFieldLighting = false;
	New->SetStaticMesh(Mesh);
	New->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	New->SetCastShadow(false);
	New->SetNumCustomDataFloats(4);
	New->SetupAttachment(Land.GetRootComponent());
	TArray<FTransform> None;
	None.Init(FTransform(FQuat::Identity, FVector::ZeroVector, FVector::ZeroVector), Count);
	New->AddInstances(None, false, true);
	New->RegisterComponent();
	Land.AddInstanceComponent(New);
	return New;
}

bool FFFFire::Ready(AActor& Land)
{
	if (Flames.IsValid() && Smoke.IsValid())
	{
		return true;
	}
	if (Slots.Num())
	{
		return false;
	}
	Slots.SetNum(FirePlaces);
	Flames = PutUp(Land, TEXT("fire"), FirePlaces * FlamesEach);
	Smoke = PutUp(Land, TEXT("smoke"), FirePlaces * SmokesEach);
	UPointLightComponent* Lamp = NewObject<UPointLightComponent>(&Land);
	Lamp->SetMobility(EComponentMobility::Movable);
	Lamp->SetupAttachment(Land.GetRootComponent());
	Lamp->SetLightColor(FLinearColor(1.f, .50f, .17f));
	Lamp->SetIntensityUnits(ELightUnits::Lumens);
	Lamp->SetIntensity(0.f);
	Lamp->SetAttenuationRadius(3000.f);
	Lamp->SetSourceRadius(150.f);
	Lamp->SetCastShadows(false);
	Lamp->RegisterComponent();
	Land.AddInstanceComponent(Lamp);
	Glow = Lamp;
	return Flames.IsValid() && Smoke.IsValid();
}

TArray<FBox2D> FFFFire::Tick(AActor& Land, const UFFLinkSubsystem& Link, UMaterialInstanceDynamic* Soil, FHeight Height, float Seconds)
{
	TArray<FfBurnt, TInlineAllocator<64>> List;
	List.SetNumUninitialized(64);
	size_t Count = Link.Library().burnt(Link.Client(), List.GetData(), List.Num());
	if (Count > size_t(List.Num()))
	{
		List.SetNumUninitialized(int32(Count));
		Count = FMath::Min(Count, Link.Library().burnt(Link.Client(), List.GetData(), List.Num()));
	}
	TArray<FBox2D> Changed;
	if (!Count && Squares.IsEmpty() && !Flames.IsValid())
	{
		return Changed;
	}
	const float Now = FireClock(Land);
	const FTransform Nothing(FQuat::Identity, FVector::ZeroVector, FVector::ZeroVector);
	for (auto& [At, One] : Squares)
	{
		One.Seen = false;
		One.Heat = 0.f;
	}
	bool Moved = false;
	for (size_t i = 0; i < Count; ++i)
	{
		const FFPlace::Cm Middle = FFPlace::FromMillimetres(List[i].at.x, List[i].at.y, List[i].at.z);
		const FVector Place(Middle.X, Middle.Y, Middle.Z);
		const FIntPoint At = FireSquareAt(Place);
		FSquare& One = Squares.FindOrAdd(At);
		One.Seen = true;
		Moved |= FMath::Abs(One.Black - List[i].black) > .004f;
		One.Black = List[i].black;
		One.Heat = List[i].heat;
		if (One.Heat <= 0.f || !Ready(Land))
		{
			continue;
		}
		if (One.Slot < 0)
		{
			One.Slot = Slots.IndexOfByPredicate([](const FSlot& Slot) { return !Slot.Used && Slot.Until == 0.f; });
			if (One.Slot < 0)
			{
				continue;
			}
			Slots[One.Slot].Used = true;
			for (int32 k = 0; k < FlamesEach; ++k)
			{
				const float Numbers[] = {FireDice(At, 50 + k), 1.f, 0.f, -1.f};
				Flames->SetCustomData(One.Slot * FlamesEach + k, Numbers, false);
			}
			for (int32 k = 0; k < SmokesEach; ++k)
			{
				const FVector Foot = Place + FVector((FireDice(At, 70 + k) - .5f) * FireSquare * .7, (FireDice(At, 80 + k) - .5f) * FireSquare * .7, 60.0);
				// What ff_draw.h says of an effect: a number of its own, how fast, whether it has stopped, and since when.
				const float Numbers[] = {FireDice(At, 90 + k), 1.f, 0.f, Now};
				Smoke->SetCustomData(One.Slot * SmokesEach + k, Numbers, false);
				Smoke->UpdateInstanceTransform(One.Slot * SmokesEach + k, FTransform(FQuat::Identity, Foot, FVector(SmokeSize * (.8f + .5f * FireDice(At, 60 + k)))), true, true, true);
			}
		}
		TArray<FTransform, TInlineAllocator<FlamesEach>> Stand;
		for (int32 k = 0; k < FlamesEach; ++k)
		{
			// A little over the edge, or the squares are seen.
			FVector Foot = Place + FVector((FireDice(At, k) - .5f) * FireSquare * 1.15, (FireDice(At, 20 + k) - .5f) * FireSquare * 1.15, 0.0);
			Foot.Z = Height(Foot).Get(Place.Z / 100.0) * 100.0 - 5.0;
			// Not all at once: each flame takes hold and dies down in its own time.
			const float Own = FMath::Clamp(One.Heat * 1.6f - .6f * FireDice(At, 40 + k), 0.f, 1.f);
			Stand.Emplace(FQuat::Identity, Foot, FVector(Own * FMath::Lerp(FlameSmall, FlameLarge, FireDice(At, 30 + k))));
		}
		Flames->BatchUpdateInstancesTransforms(One.Slot * FlamesEach, MakeArrayView(Stand), true, true, true);
	}
	for (auto Each = Squares.CreateIterator(); Each; ++Each)
	{
		FSquare& One = Each.Value();
		if (!One.Seen)
		{
			Moved |= One.Black > 0.f;
			One.Black = 0.f;
		}
		if (One.Heat <= 0.f && One.Slot >= 0 && Flames.IsValid() && Smoke.IsValid())
		{
			for (int32 k = 0; k < FlamesEach; ++k)
			{
				Flames->UpdateInstanceTransform(One.Slot * FlamesEach + k, Nothing, true, true, true);
			}
			for (int32 k = 0; k < SmokesEach; ++k)
			{
				Smoke->SetCustomDataValue(One.Slot * SmokesEach + k, 2, 1.f, false);
				Smoke->SetCustomDataValue(One.Slot * SmokesEach + k, 3, Now, true);
			}
			Slots[One.Slot] = {SmokeDrifts, false};
			One.Slot = -1;
		}
		const int32 Step = FMath::CeilToInt32(One.Black * BurntSteps - .02f);
		if (Step != One.Step)
		{
			One.Step = Step;
			const FVector2D Low(Each.Key().X * FireSquare, Each.Key().Y * FireSquare);
			Changed.Add(FBox2D(Low, Low + FVector2D(FireSquare, FireSquare)));
		}
		if (!One.Seen)
		{
			Each.RemoveCurrent();
		}
	}
	for (int32 i = 0; Smoke.IsValid() && i < Slots.Num(); ++i)
	{
		if (!Slots[i].Used && Slots[i].Until > 0.f && (Slots[i].Until -= Seconds) <= 0.f)
		{
			Slots[i].Until = 0.f;
			for (int32 k = 0; k < SmokesEach; ++k)
			{
				Smoke->UpdateInstanceTransform(i * SmokesEach + k, Nothing, true, true, true);
			}
		}
	}
	Light(Land, Seconds);
	if (Moved || !Painted)
	{
		Paint(Soil);
	}
	return Changed;
}

/// One light for the whole fire, in the middle of what burns, that flickers. High up and weak: at arm's length from the ground it burnt a white hole into it.
void FFFFire::Light(AActor& Land, float Seconds)
{
	if (!Glow.IsValid())
	{
		return;
	}
	FVector2D Middle(0, 0);
	float Heat = 0.f;
	for (const auto& [At, One] : Squares)
	{
		Middle += FVector2D(At.X + .5, At.Y + .5) * FireSquare * One.Heat;
		Heat += One.Heat;
	}
	Flicker = FMath::Fmod(Flicker + Seconds, 1000.f);
	const float Now = 1.f + .12f * FMath::Sin(Flicker * 11.f) + .09f * FMath::Sin(Flicker * 17.3f + 1.f);
	Glow->SetIntensity(1200.f * FMath::Min(Heat, 6.f) * Now);
	if (Heat > 0.f)
	{
		Middle /= Heat;
		double High = Glow->GetComponentLocation().Z;
		double Least = MAX_dbl;
		for (const auto& [At, One] : Squares)
		{
			const double Away = FVector2D::Distance(Middle, FVector2D(At.X + .5, At.Y + .5) * FireSquare);
			if (One.Slot >= 0 && Away < Least && Flames.IsValid())
			{
				FTransform Foot;
				Flames->GetInstanceTransform(One.Slot * FlamesEach, Foot, true);
				Least = Away;
				High = Foot.GetLocation().Z + 600.0;
			}
		}
		Glow->SetWorldLocation(FVector(Middle, High));
	}
}

/// The picture from which the ground's material knows where it is black.
void FFFFire::Paint(UMaterialInstanceDynamic* Soil)
{
	if (!Soil)
	{
		return;
	}
	if (!Ground.IsValid())
	{
		UTexture2D* New = UTexture2D::CreateTransient(BurntPoints, BurntPoints, PF_G8, TEXT("Burnt"));
		if (!New)
		{
			return;
		}
		New->SRGB = false;
		New->Filter = TF_Bilinear;
		New->AddressX = New->AddressY = TA_Wrap;
		New->UpdateResource();
		// The material holds on to it.
		Soil->SetTextureParameterValue(TEXT("Burnt"), New);
		Ground = New;
	}
	uint8* Bytes = static_cast<uint8*>(FMemory::MallocZeroed(BurntPoints * BurntPoints));
	for (const auto& [At, One] : Squares)
	{
		Bytes[(At.X & (BurntPoints - 1)) * BurntPoints + (At.Y & (BurntPoints - 1))] = uint8(FMath::Clamp(One.Black, 0.f, 1.f) * 255.f);
	}
	FUpdateTextureRegion2D* All = new FUpdateTextureRegion2D(0, 0, 0, 0, BurntPoints, BurntPoints);
	Ground->UpdateTextureRegions(0, 1, All, BurntPoints, 1, Bytes, [](uint8* Data, const FUpdateTextureRegion2D* Regions)
	{
		FMemory::Free(Data);
		delete Regions;
	});
	Soil->SetScalarParameterValue(TEXT("Scorched"), 1.f);
	Painted = true;
}
