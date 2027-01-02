// Armour that shows how worn it is: plates that are gone are hidden, and fall to the ground when they come off.
#include "Components/SkeletalMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "Engine/StaticMesh.h"
#include "FFInside.h"
#include "FFLibrary.h"
#include "FFLinkSubsystem.h"

namespace
{
	/// So many plates lie about at once; then the oldest goes.
	constexpr int32 MostFallen = 24;
	/// From Unreal to the space of our models, the other way round than FFPersonSpace.
	FFPerson::Vec Ours(const FVector& V) { return {float(V.X / 100.0), float(V.Z / 100.0), float(V.Y / 100.0)}; }
	FFPerson::Quat Ours(const FQuat& Q) { return {-float(Q.X), -float(Q.Z), -float(Q.Y), float(Q.W)}; }
}

void AFFPeople::FindPlates()
{
	static const TCHAR* Tiers[] = {TEXT("padded"), TEXT("riveted"), TEXT("plate")};
	static const TCHAR* Parts[] = {TEXT("head"), TEXT("body"), TEXT("limbs")};
	for (const FFPerson::Loose& One : FFPerson::LoosePlates)
	{
		const FString Name = FString::Printf(TEXT("shed_%s_%s_%d_%s"), Tiers[One.Tier - 1], Parts[One.Part], int32(One.When), ANSI_TO_TCHAR(One.Bone));
		LoosePlates.Add(LoadObject<UStaticMesh>(nullptr, *FString::Printf(TEXT("/Game/Made/People/%s.%s"), *Name, *Name), nullptr, LOAD_NoWarn | LOAD_Quiet));
	}
}

void AFFPeople::ShowPlates(USkeletalMeshComponent* Piece, const USkeletalMesh* Mesh, uint32 State)
{
	const TPair<const USkeletalMesh*, uint32> Now(Mesh, State);
	const TPair<const USkeletalMesh*, uint32>* Done = In->Plated.Find(Piece);
	if (Mesh ? Done && *Done == Now : !Done)
	{
		return;
	}
	const TArray<FName> Slots = Piece->GetMaterialSlotNames();
	for (int32 Level = 0; Level < Piece->GetNumLODs(); ++Level)
	{
		for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
		{
			const FString Name = Slots[Slot].ToString();
			const uint32 When = Name.Contains(TEXT("loose1")) ? 1 : Name.Contains(TEXT("loose2")) ? 2 : 3;
			Piece->ShowMaterialSection(Slot, INDEX_NONE, !Mesh || FFPerson::StillOn(When, State), Level);
		}
	}
	if (Mesh)
	{
		In->Plated.Add(Piece, Now);
	}
	else
	{
		In->Plated.Remove(Piece);
	}
}

void AFFPeople::LosePlates(const UFFLinkSubsystem& Link, FFPlates& Known, const FFPerson::Fighting& Wears, const FVector& Feet, const FQuat& Stands, double Size, const std::vector<FFPerson::Place>& Bones)
{
	for (int32 I = 0; I < LoosePlates.Num(); ++I)
	{
		const FFPerson::Loose& One = FFPerson::LoosePlates[I];
		const uint32 Before = Known.State[One.Part], Now = Wears.Plates[One.Part];
		// Whoever comes into sight with worn armour lost it elsewhere, and other armour is not worn armour.
		if (!Known.bKnown || Known.Tier[One.Part] != One.Tier || Wears.Armour[One.Part] != One.Tier
			|| !FFPerson::StillOn(One.When, Before) || FFPerson::StillOn(One.When, Now))
		{
			continue;
		}
		UStaticMesh* Mesh = LoosePlates[I];
		const int Bone = In->Moves.Find(One.Bone);
		if (!Mesh || Bone < 0 || size_t(Bone) >= Bones.size())
		{
			continue;
		}
		const FFPerson::Place From = FFPerson::Place{Ours(Stands), {}} * Bones[Bone] * In->Moves.Rest[Bone].Back();
		const FBoxSphereBounds Bounds = Mesh->GetBounds();
		const FFPerson::Vec Middle = Ours(Bounds.Origin);
		FFPerson::Vec Way = From * Middle;
		Way.Y = 0;
		Way = Way.Unit() * 1.5f + FFPerson::Up * 1.3f;
		// Where it comes down. On a floor or stairs the land says nothing.
		const FVector There = Feet + FVector(Way.X, Way.Z, 0.0) * 60.0 * Size;
		const double Ground = Link.Library().height(Link.Client(), FFPerson::Steps(There.Y / 100.0), FFPerson::Steps(There.X / 100.0)) / 1000.0 * FFPerson::Metre();
		// It falls as fast for its own size as its wearer does, so it is reckoned in their metres.
		const double Land = (Ground - Feet.Z / 100.0) / Size;

		int32 At = 0;
		if (Fallen.Num() < MostFallen)
		{
			At = Fallen.Add(NewTool());
			Fallen[At]->SetCullDistance(6000.f);
			In->Fallen.AddDefaulted();
		}
		for (int32 K = 0; K < Fallen.Num(); ++K)
		{
			if (!Fallen[K]->GetVisibleFlag())
			{
				At = K;
				break;
			}
			At = In->Fallen[K].Age > In->Fallen[At].Age ? K : At;
		}
		In->Fallen[At] = {FFPerson::Shed(From, Middle, Ours(Bounds.BoxExtent), Way, FMath::Abs(Land) < 0.5 ? float(Land) : 0.f, uint32(I) * 7919u + ++In->Fell), Feet, Size};
		Fallen[At]->SetStaticMesh(Mesh);
		Fallen[At]->SetVisibility(true);
		PaintShell(Fallen[At], Mesh, One.Tier, Wears.Shell[One.Part], Now);
	}
	for (int32 Part = 0; Part < 3; ++Part)
	{
		Known.Tier[Part] = Wears.Armour[Part];
		Known.State[Part] = Wears.Plates[Part];
	}
	Known.bKnown = true;
}

void AFFPeople::MoveFallen(float Time)
{
	for (int32 I = 0; I < Fallen.Num(); ++I)
	{
		FInside::FFallen& One = In->Fallen[I];
		if (!Fallen[I]->GetVisibleFlag())
		{
			continue;
		}
		One.Age += Time;
		if (One.Way.Over(One.Age))
		{
			Fallen[I]->SetVisibility(false);
			continue;
		}
		const bool bLies = One.Way.Lies(One.Age);
		if (!bLies || !One.bLies)
		{
			FTransform To = FFPersonSpace::To(One.Way.At(One.Age));
			To.SetTranslation(To.GetTranslation() * One.Size + One.Where);
			To.SetScale3D(FVector(One.Size));
			Fallen[I]->SetWorldTransform(To);
		}
		One.bLies = bLies;
	}
}
