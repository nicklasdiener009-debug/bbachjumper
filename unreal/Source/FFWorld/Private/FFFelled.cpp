#include "FFFelled.h"

#include "Components/InstancedStaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "FFCopies.h"
#include "FFFall.h"
#include "FFLandLooks.h"
#include "FFLinkSubsystem.h"
#include "FFPlace.h"
#include "GameFramework/Actor.h"
#include "Kismet/KismetMaterialLibrary.h"
#include "Materials/MaterialParameterCollection.h"

namespace
{
	/// Seconds between two looks at the list, and up to how many cm away something is seen to fall.
	constexpr double LookEvery = .15, SeenWithin = 12000.0;
	/// After a jump of so many cm between two looks, as after a crossing, nothing falls for so many seconds: what was
	/// down there already is only told now.
	constexpr double Jump = 5000.0, Quiet = 3.0;
	/// A foot and what stands on it are no further apart, in cm.
	constexpr double Same = 4.0;
	/// The size of a stump under a tree of size 1, and how far it is drawn.
	constexpr double StumpSize = .75;
	constexpr float StumpReach = 14000.f;
	/// Along the fallen tree, so many clouds of dust, cm apart; how large they are; and how long new dust rises.
	constexpr int32 Clouds = 4;
	constexpr double CloudsApart = 230.0, CloudSize = 3.6, RockCloud = 2.4, DustRises = .7, DustGone = 4.0;
	/// The slope under a tree is taken so far ahead.
	constexpr double SlopeOver = 700.0;

	/// Things stand on whole cm of the map; the key is in mm of the simulation.
	FIntPoint FootOf(const FIntVector& Key)
	{
		const FFPlace::Cm At = FFPlace::FromMillimetres(Key.X, Key.Y, Key.Z);
		return FIntPoint(FMath::RoundToInt32(At.Y), FMath::RoundToInt32(At.X));
	}

	FVector WayOf(float Turn)
	{
		const double Angle = Turn * 2.0 * UE_DOUBLE_PI;
		return FVector(FMath::Cos(Angle), FMath::Sin(Angle), 0.0);
	}

	void Remove(TWeakObjectPtr<UInstancedStaticMeshComponent>& One)
	{
		if (One.IsValid())
		{
			One->DestroyComponent();
		}
		One = nullptr;
	}

	/// A single copy that is moved as a whole: its place is that of the component.
	UInstancedStaticMeshComponent* Single(AActor& Land, UStaticMesh* Shape, const FVector3f& Tint, const FTransform& At)
	{
		FFFCopies Copies;
		Copies.Moves = true;
		Copies.Places.Add(FTransform::Identity);
		Copies.Tints.Add(Tint);
		UInstancedStaticMeshComponent* Out = Copies.PutUp(&Land, Shape);
		Out->SetWorldTransform(At);
		return Out;
	}
}

void FFFFelled::Clear()
{
	for (auto& [Place, One] : Down)
	{
		Away(One);
	}
	Down.Empty();
	Feet.Empty();
	Changed.Empty();
	Standing.Empty();
	First = true;
}

void FFFFelled::Stand(FIntPoint Square, UInstancedStaticMeshComponent* Shown, UInstancedStaticMeshComponent* Shade, bool Rock, float Size)
{
	Standing.FindOrAdd(Square).Add({Shown, Shade, Rock, Size});
	NewOnes = true;
}

/// Looks up which copy stands at the foot. False when its square isn't up yet.
bool FFFFelled::Look(FDown& One) const
{
	const FIntPoint Square(FMath::FloorToInt32(One.Foot.X / FFFCopies::Square), FMath::FloorToInt32(One.Foot.Y / FFFCopies::Square));
	const TArray<FStanding>* Here = Standing.Find(Square);
	for (int32 i = 0; Here && i < Here->Num(); ++i)
	{
		const UInstancedStaticMeshComponent* Shown = (*Here)[i].Seen.Get();
		for (int32 k = 0; Shown && k < Shown->PerInstanceSMData.Num(); ++k)
		{
			const FVector At = Shown->PerInstanceSMData[k].Transform.GetOrigin();
			if (FVector2D::DistSquared(FVector2D(At), FVector2D(One.Foot)) < Same * Same)
			{
				One.Of = (*Here)[i];
				One.Index = k;
				Shown->GetInstanceTransform(k, One.Stood, true);
				return true;
			}
		}
	}
	return false;
}

void FFFFelled::Show(const FDown& One, bool Stands)
{
	FTransform Now = One.Stood;
	Now.SetScale3D(Stands ? Now.GetScale3D() : FVector::ZeroVector);
	for (const TWeakObjectPtr<UInstancedStaticMeshComponent>& Copies : {One.Of.Seen, One.Of.Shade})
	{
		if (One.Index != INDEX_NONE && Copies.IsValid())
		{
			Copies->UpdateInstanceTransform(One.Index, Now, true, true);
		}
	}
}

void FFFFelled::Away(FDown& One)
{
	for (TWeakObjectPtr<UInstancedStaticMeshComponent>& Part : One.Parts)
	{
		Remove(Part);
	}
	One.Parts.Empty();
	Remove(One.Stump);
	Remove(One.Dust);
}

/// Takes its copy away, and puts up what is seen instead.
void FFFFelled::Begin(AActor& Land, const UFFLandLooks& Looks, FDown& One, const FHeight& Height) const
{
	Show(One, false);
	const double Large = One.Stood.GetScale3D().X / FMath::Max(One.Of.Size, .01f);
	const FFFGrowthLook* Stump = One.Of.Rock ? nullptr : Looks.Growth.Find(TEXT("stump"));
	if (UStaticMesh* Shape = Stump && Stump->Shapes.Num() ? Stump->Shapes[0].Get() : nullptr)
	{
		FFFCopies Copies;
		Copies.Reach = StumpReach;
		Copies.Places.Emplace(One.Stood.GetRotation(), One.Foot - FVector(0, 0, 6.0 * Large), FVector(StumpSize * Large));
		One.Stump = Copies.PutUp(&Land, Shape);
	}
	const UInstancedStaticMeshComponent* Shown = One.Of.Seen.Get();
	if (!One.Falls || !Shown)
	{
		return;
	}
	const TArray<float>& Numbers = Shown->PerInstanceSMCustomData;
	const int32 From = One.Index * 3;
	const FVector3f Tint = Numbers.IsValidIndex(From + 2) ? FVector3f(Numbers[From], Numbers[From + 1], Numbers[From + 2]) : FVector3f::OneVector;
	for (int32 i = 0; i < (One.Of.Rock ? FFFall::Bits : 1); ++i)
	{
		One.Parts.Add(Single(Land, Shown->GetStaticMesh(), Tint, One.Stood));
	}
	const TOptional<double> Here = Height(One.Foot), There = Height(One.Foot + WayOf(One.Turn) * SlopeOver);
	One.Rest = Here && There ? FFFall::RestOn((*There - *Here) * 100.0, SlopeOver) : 90.0;
}

/// Dust where the trunk came down, or around the rock. The clouds and their clock are Make/effects.py's.
void FFFFelled::Raise(AActor& Land, FDown& One) const
{
	UStaticMesh* Cloud = LoadObject<UStaticMesh>(nullptr, TEXT("/Game/Made/Effects/dust.dust"), nullptr, LOAD_NoWarn);
	UMaterialParameterCollection* Air = LoadObject<UMaterialParameterCollection>(nullptr, TEXT("/Game/Made/Effects/Air.Air"), nullptr, LOAD_NoWarn);
	if (!Cloud || !Air)
	{
		return;
	}
	const float Now = UKismetMaterialLibrary::GetScalarParameterValue(&Land, Air, TEXT("Time"));
	UInstancedStaticMeshComponent* Dust = NewObject<UInstancedStaticMeshComponent>(&Land);
	Dust->SetMobility(EComponentMobility::Movable);
	Dust->bAffectDistanceFieldLighting = false;
	Dust->SetStaticMesh(Cloud);
	Dust->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Dust->SetCastShadow(false);
	Dust->SetNumCustomDataFloats(4);
	Dust->SetupAttachment(Land.GetRootComponent());
	const double Slope = FMath::DegreesToRadians(90.0 - One.Rest);
	const FVector Along = WayOf(One.Turn) * FMath::Cos(Slope) + FVector(0, 0, FMath::Sin(Slope));
	for (int32 i = 0; i < (One.Of.Rock ? 1 : Clouds); ++i)
	{
		const FVector Place = One.Foot + (One.Of.Rock ? FVector::ZeroVector : Along * CloudsApart * (i + 1));
		Dust->AddInstance(FTransform(FQuat::Identity, Place, FVector(One.Of.Rock ? RockCloud : CloudSize)), true);
		// What ff_draw.h says of a cloud: a number of its own, how bright, whether it has stopped, and since when.
		const float Numbers[] = {float(i) * .37f, 1.f, 0.f, Now};
		Dust->SetCustomData(i, Numbers, false);
	}
	Dust->RegisterComponent();
	Land.AddInstanceComponent(Dust);
	One.Dust = Dust;
}

void FFFFelled::Move(AActor& Land, FDown& One, const FHeight& Height) const
{
	const bool Rock = One.Of.Rock;
	const double Landing = Rock ? 0.0 : FFFall::Hit, T = One.Since;
	// A trunk that is still there rests where it came down.
	const double Pose = One.Lies ? FMath::Min(T, FFFall::Lies) : T;
	if (T >= Landing && !One.Landed)
	{
		One.Landed = true;
		Raise(Land, One);
	}
	if (UInstancedStaticMeshComponent* Dust = One.Dust.Get())
	{
		if (T > Landing + DustGone)
		{
			Remove(One.Dust);
		}
		else if (T > Landing + DustRises && Dust->PerInstanceSMCustomData.Num() > 2 && Dust->PerInstanceSMCustomData[2] == 0.f)
		{
			// Nothing new rises, what is in the air drifts off.
			for (int32 i = 0; i < Dust->GetInstanceCount(); ++i)
			{
				const float Since = Dust->PerInstanceSMCustomData[i * 4 + 3];
				Dust->SetCustomDataValue(i, 2, 1.f, false);
				Dust->SetCustomDataValue(i, 3, Since + float(DustRises), true);
			}
		}
	}
	const double Gone = Rock ? FFFall::BitsGone : FFFall::Gone;
	if (Pose > Gone)
	{
		for (TWeakObjectPtr<UInstancedStaticMeshComponent>& Part : One.Parts)
		{
			Remove(Part);
		}
		One.Parts.Empty();
		One.Falls = One.Dust.IsValid();
		return;
	}
	const FVector Scale = One.Stood.GetScale3D();
	if (!Rock)
	{
		if (One.Parts.Num() && One.Parts[0].IsValid())
		{
			const FVector Axis = FVector::CrossProduct(FVector::UpVector, WayOf(One.Turn));
			const FQuat Over(Axis, FMath::DegreesToRadians(FFFall::Tilt(Pose, One.Rest)));
			const FVector Deep(0, 0, 260.0 * Scale.Z * FFFall::Sunk(Pose, FFFall::Lies, FFFall::Gone));
			One.Parts[0]->SetWorldTransform(FTransform(Over * One.Stood.GetRotation(), One.Stood.GetLocation() - Deep, Scale));
		}
		return;
	}
	for (int32 i = 0; i < One.Parts.Num(); ++i)
	{
		UInstancedStaticMeshComponent* Part = One.Parts[i].Get();
		if (!Part)
		{
			continue;
		}
		const FFFall::Bit Bit = FFFall::BitAt(i, T);
		const double Large = Part->GetStaticMesh()->GetBounds().SphereRadius * Scale.X;
		const FVector Way = WayOf(float(Bit.Side / 360.0));
		FVector Place = One.Foot + Way * Bit.Out * Large;
		if (const TOptional<double> Ground = Height(Place))
		{
			Place.Z = *Ground * 100.0;
		}
		Place.Z += (Bit.Up - 1.1 * Bit.Size * FFFall::Sunk(T, FFFall::BitsLie, FFFall::BitsGone)) * Large;
		const FQuat Tumble(FVector::CrossProduct(FVector::UpVector, Way), FMath::DegreesToRadians(Bit.Turn));
		Part->SetWorldTransform(FTransform(Tumble * One.Stood.GetRotation(), Place, Scale * Bit.Size));
	}
}

void FFFFelled::Tick(AActor& Land, const UFFLinkSubsystem& Link, const UFFLandLooks& Looks, const FVector& Eyes, const FHeight& Height, float Seconds)
{
	Changed.Reset();
	for (auto& [Place, One] : Down)
	{
		// A trunk at rest needs nothing once its dust has settled.
		if (One.Falls && !(One.Lies && One.Since > FFFall::Hit + DustGone + 1.0))
		{
			One.Since += Seconds;
			Move(Land, One, Height);
		}
	}
	const double Now = FPlatformTime::Seconds();
	if (Now < Next)
	{
		return;
	}
	Next = Now + LookEvery;
	if (First || FVector::DistSquared(Eyes, Before) > Jump * Jump)
	{
		First = false;
		QuietUntil = Now + Quiet;
	}
	Before = Eyes;
	TArray<FfFallen, TInlineAllocator<64>> List;
	List.SetNumUninitialized(64);
	size_t Count = Link.Library().fallen(Link.Client(), List.GetData(), List.Num());
	if (Count > size_t(List.Num()))
	{
		List.SetNumUninitialized(int32(Count));
		Count = FMath::Min(Count, Link.Library().fallen(Link.Client(), List.GetData(), List.Num()));
	}
	if (!Count && Down.Num())
	{
		// After the connection was lost the list comes anew.
		QuietUntil = Now + Quiet;
	}
	TSet<FIntVector> Told;
	for (size_t i = 0; i < Count; ++i)
	{
		const FfPos& At = List[i].at;
		const FIntVector Key(At.x, At.y, At.z);
		Told.Add(Key);
		if (FDown* Known = Down.Find(Key))
		{
			if (Known->Lies && !List[i].lies)
			{
				// The last load is off: what is left sinks in, and the stump stays.
				Known->Since = FFFall::Lies;
			}
			Known->Lies = List[i].lies != 0;
			continue;
		}
		const FFPlace::Cm Foot = FFPlace::FromMillimetres(At.x, At.y, At.z);
		FDown& One = Down.Add(Key);
		Feet.Add(FootOf(Key));
		Changed.Add(FootOf(Key));
		One.Foot = FVector(Foot.X, Foot.Y, Foot.Z);
		One.Turn = List[i].turn;
		One.Falls = Now > QuietUntil && FVector::DistSquared(One.Foot, Eyes) < SeenWithin * SeenWithin;
		One.Lies = List[i].lies != 0;
		if (One.Lies && !One.Falls)
		{
			// It came down unseen.
			One.Falls = One.Landed = true;
			One.Since = FFFall::Hit + DustGone;
		}
		NewOnes = true;
	}
	for (auto One = Down.CreateIterator(); One; ++One)
	{
		if (!Told.Contains(One.Key()))
		{
			Show(One.Value(), true);
			Away(One.Value());
			Feet.Remove(FootOf(One.Key()));
			Changed.Add(FootOf(One.Key()));
			One.RemoveCurrent();
		}
	}
	if (NewOnes)
	{
		NewOnes = false;
		for (auto& [Place, One] : Down)
		{
			if (One.Index == INDEX_NONE && Look(One))
			{
				Begin(Land, Looks, One, Height);
			}
		}
	}
}
