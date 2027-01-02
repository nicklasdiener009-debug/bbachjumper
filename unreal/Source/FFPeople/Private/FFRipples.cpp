// Rings on the water around everybody who swims: one with each stroke, and a large one where somebody comes in.
#include "Components/InstancedStaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "FFInside.h"
#include "FFLinkSubsystem.h"

namespace
{
	/// So many rings lie on the water at most; the oldest goes first.
	constexpr int32 MostRings = 64;
	/// Longer than one is seen (`seconds` in Make/effects_parts/looks.py).
	constexpr float Gone = 3.f;
	/// The clock of the effects starts anew after so many seconds, as in FFEffects.
	constexpr double Period = 4096.0;
	/// Centimetres. Farther away nobody sees a ring.
	constexpr double RingsTo = 6000.0;
	/// The water stands so high above the feet of who swims (`AFLOAT_MM` in crates/players).
	constexpr double Deep = 140.0;
}

void AFFPeople::DrawRipples(const FfFrame& Frame, const FVector& From, float Time)
{
	if (!Ripples)
	{
		return;
	}
	const float Now = float(FMath::Fmod((double(Frame.tick) + Frame.tick_part) / 20.0, Period));
	In->LastRing += Time;
	const auto Lay = [this, Now](const FVector& At, float Wide, float Strong)
	{
		const int32 Which = In->NextRing;
		In->NextRing = (Which + 1) % MostRings;
		In->LastRing = 0.f;
		Ripples->UpdateInstanceTransform(Which, FTransform(At), true, false, true);
		const float Four[] = {Wide, Strong, float(Which % 7) / 7.f, Now};
		for (int32 K = 0; K < 4; ++K)
		{
			Ripples->SetCustomDataValue(Which, K, Four[K], K == 3);
		}
	};
	const auto Look = [&](int64 Who, const FfPoint& Feet, bool bSwims, double Size)
	{
		const FVector At = FFPlace::Vector(Feet);
		if (!bSwims || FVector::Dist(At, From) > RingsTo * Size)
		{
			return;
		}
		FInside::FSwimmer* Known = In->Swimmers.Find(Who);
		const FVector Water = At + FVector(0.0, 0.0, Deep * Size);
		if (!Known)
		{
			In->Swimmers.Add(Who).At = At;
			Lay(Water, 260.f * float(Size), 1.f);
			return;
		}
		const FVector Step = At - Known->At;
		Known->At = At;
		Known->bStillThere = true;
		Known->Speed = FMath::FInterpTo(Known->Speed, Time > 0.f ? float(Step.Size2D() / Size) / Time / 100.f : 0.f, Time, 4.f);
		// With the strokes of PersonPose::Swum: slow in one place, quicker the faster somebody goes.
		const float Goes = FMath::Clamp((Known->Speed - 0.3f) / 0.9f, 0.f, 1.f);
		Known->Stroke += Time * FMath::Lerp(1.f, FMath::Clamp(0.32f + 0.17f * Known->Speed, 0.5f, 0.85f) * 2.f, Goes);
		if (Known->Stroke >= 1.f)
		{
			Known->Stroke = FMath::Frac(Known->Stroke);
			// Before the chest, where the hands go through the water.
			Lay(Water + Step.GetSafeNormal2D() * (45.0 * Goes * Size), FMath::Lerp(120.f, 185.f, Goes) * float(Size), FMath::Lerp(0.55f, 0.85f, Goes));
		}
	};
	for (TPair<int64, FInside::FSwimmer>& One : In->Swimmers)
	{
		One.Value.bStillThere = false;
	}
	// Boats and horses carry their riders over the water.
	TSet<uint32> Riders;
	for (size_t I = 0; I < Frame.vehicle_count; ++I)
	{
		if (Frame.vehicles[I].rider >= 0)
		{
			Riders.Add(uint32(Frame.vehicles[I].rider));
		}
	}
	for (size_t I = 0; I < Frame.body_count; ++I)
	{
		const FfBody& Is = Frame.bodies[I];
		Look(Is.player, Is.feet, (Is.moving & FF_SWIMS) != 0 && !Hidden.Contains(Is.player) && !Riders.Contains(Is.player), FFPerson::SizeOf(Is));
	}
	if (Frame.me.player >= 0)
	{
		Look(Frame.me.player, Frame.me.feet, (Frame.moving & FF_SWIMS) != 0, FFPerson::SizeOf(Frame.me));
	}
	for (auto One = In->Swimmers.CreateIterator(); One; ++One)
	{
		if (!One.Value().bStillThere)
		{
			One.RemoveCurrent();
		}
	}
	Ripples->SetVisibility(In->LastRing < Gone);
}

void AFFPeople::MakeRipples()
{
	UStaticMesh* Ring = LoadObject<UStaticMesh>(nullptr, TEXT("/Game/Made/Effects/ripple.ripple"), nullptr, LOAD_NoWarn);
	if (!Ring)
	{
		return;
	}
	Ripples = NewObject<UInstancedStaticMeshComponent>(this);
	Ripples->SetMobility(EComponentMobility::Movable);
	Ripples->bAffectDistanceFieldLighting = false;
	Ripples->SetStaticMesh(Ring);
	Ripples->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Ripples->SetGenerateOverlapEvents(false);
	Ripples->SetCanEverAffectNavigation(false);
	Ripples->SetCastShadow(false);
	Ripples->SetNumCustomDataFloats(4);
	Ripples->SetupAttachment(RootComponent);
	Ripples->SetVisibility(false);
	Ripples->RegisterComponent();
	for (int32 I = 0; I < MostRings; ++I)
	{
		Ripples->AddInstance(FTransform::Identity, true);
		Ripples->SetCustomDataValue(I, 3, -1.f, false);
	}
	Ripples->MarkRenderStateDirty();
}
