// The tool arm on people's backs, put together out of its stiff pieces. How it moves is in FFToolArm.h.
#include "Camera/CameraComponent.h"
#include "Components/SkeletalMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "FFInside.h"
#include "FFLinkSubsystem.h"

using namespace FFPerson;

namespace
{
	/// The pieces of `ToolArm`, and what the claw carries.
	constexpr int32 PiecesOfOne = ToolArm::Pieces + 1;
	/// The places in `ArmModels`.
	enum : int32 { OfFrame, OfUpper, OfFore, OfHook, OfCable, OfClaw, OfFinger, OfDrill, OfBit };

	int32 ModelOf(int32 Piece, ArmTool Tool)
	{
		if (Piece < ToolArm::Tip)
		{
			return OfFrame + Piece;
		}
		const int32 Tip = Tool == ArmTool::Hook ? OfHook : Tool == ArmTool::Claw ? OfClaw : OfDrill;
		return Piece == ToolArm::Tip ? Tip : Tip + 1;
	}
}

void AFFPeople::FindToolArm()
{
	for (const TCHAR* Name : {TEXT("frame"), TEXT("upper"), TEXT("fore"), TEXT("hook"), TEXT("cable"), TEXT("claw"), TEXT("finger"), TEXT("drill"), TEXT("bit")})
	{
		const FString Path = FString::Printf(TEXT("/Game/Made/People/arm_%s.arm_%s"), Name, Name);
		ArmModels.Add(LoadObject<UStaticMesh>(nullptr, *Path, nullptr, LOAD_NoWarn | LOAD_Quiet));
	}
}

void AFFPeople::DropToolArm(FFWornArm& Worn_)
{
	if (Worn_.Set == INDEX_NONE)
	{
		return;
	}
	for (int32 I = 0; I < PiecesOfOne; ++I)
	{
		ArmPieces[Worn_.Set * PiecesOfOne + I]->SetVisibility(false);
	}
	In->ArmSets[Worn_.Set] = false;
	Worn_ = {};
}

void AFFPeople::DrawToolArm(const UFFLinkSubsystem& Link, FFWornArm& Worn_, const ArmWork& Is, const Place& Back, const FTransform& Stands, USceneComponent* On, float Time)
{
	if (Is.Tool == ArmTool::None || ArmModels.Contains(nullptr))
	{
		DropToolArm(Worn_);
		return;
	}
	if (Worn_.Set == INDEX_NONE)
	{
		Worn_.Set = In->ArmSets.Find(false);
		if (Worn_.Set == INDEX_NONE)
		{
			Worn_.Set = In->ArmSets.Add(true);
			for (int32 I = 0; I < PiecesOfOne; ++I)
			{
				ArmPieces.Add(NewTool());
			}
		}
		In->ArmSets[Worn_.Set] = true;
		for (int32 I = 0; I < PiecesOfOne; ++I)
		{
			UStaticMeshComponent* Piece = ArmPieces[Worn_.Set * PiecesOfOne + I];
			Piece->AttachToComponent(On ? On : RootComponent.Get(), FAttachmentTransformRules::KeepRelativeTransform);
			// Before the own eyes there is no body that would throw the rest of the shadow.
			Piece->SetCastShadow(On != nullptr);
			Piece->SetCullDistance(On ? 6000.f : 0.f);
		}
	}
	const FVector At = Stands.InverseTransformPosition(FFPlace::Vector(FfPoint{Is.At[0], Is.At[1], Is.At[2]})) / 100.0;
	const FVector Told(Is.At[0], Is.At[1], Is.At[2]);
	const bool bElsewhere = Told != Worn_.At;
	Worn_.At = Told;
	UStaticMesh* Goods = Is.Tool == ArmTool::Claw ? InHand(Link, Is.Carries) : nullptr;
	Worn_.Arm.Step(Back, Is.Tool, Is.Does, {float(At.X), float(At.Z), float(At.Y)}, bElsewhere, Goods != nullptr, Time);
	for (int32 I = 0; I < PiecesOfOne; ++I)
	{
		const bool bGoods = I == ToolArm::Pieces;
		UStaticMeshComponent* Piece = ArmPieces[Worn_.Set * PiecesOfOne + I];
		// Folded it is behind the own eyes, and so is its frame always.
		const bool bBehind = !On && (I == ToolArm::Frame || Worn_.Arm.Out < 0.05f);
		const bool bThere = !bBehind && (bGoods ? Goods != nullptr : Worn_.Arm.Shows(ToolArm::Piece(I), Is.Tool));
		Piece->SetVisibility(bThere);
		if (!bThere)
		{
			continue;
		}
		if (UStaticMesh* Mesh = bGoods ? Goods : ArmModels[ModelOf(I, Is.Tool)].Get(); Piece->GetStaticMesh() != Mesh)
		{
			Piece->SetStaticMesh(Mesh);
		}
		FTransform To = FFPersonSpace::To(bGoods ? Worn_.Arm.Goods : Worn_.Arm.At[I]);
		if (I == ToolArm::Moving && Is.Tool == ArmTool::Hook)
		{
			To.SetScale3D(FVector(1.0, 1.0, Worn_.Arm.Cable)); // a metre of cable, along the model's height
		}
		if (On)
		{
			Piece->SetRelativeTransform(To);
		}
		else
		{
			Piece->SetWorldTransform(To * Stands);
		}
	}
}

void AFFPeople::DrawOwnToolArm(const UFFLinkSubsystem& Link, const FfFrame& Frame, const UCameraComponent* Camera, float Time)
{
	const ArmWork Is = Camera && Frame.me.player >= 0 ? ArmOf(Frame.me) : ArmWork{};
	const int32 Skull = In->Moves.KeyBone[Head];
	// The body hangs under the own eyes, whether they stand or crouch, and looks ahead when they look up or down.
	const FQuat Faces = Camera ? FFPersonSpace::Facing(Camera->GetComponentRotation().Yaw) : FQuat::Identity;
	const double Size = FFPerson::SizeOf(Frame.me);
	const FVector Feet = Camera ? Camera->GetComponentLocation() - Faces.RotateVector(FFPersonSpace::To(In->Moves.Rest[Skull].P + EyesAt)) * Size : FVector::ZeroVector;
	DrawToolArm(Link, In->OwnToolArm, Is, Place{}, FTransform(Faces, Feet, FVector(Size)), nullptr, Time);
}
