// The own player's arms, seen from their eyes: what they work with waits in the right one until they do something else.
#include "Camera/CameraComponent.h"
#include "Components/SkeletalMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/World.h"
#include "FFInside.h"
#include "FFLinkSubsystem.h"
#include "GameFramework/Pawn.h"
#include "GameFramework/PlayerController.h"

using namespace FFPerson;

namespace
{
	/// The hands work this far below the middle of the picture, in degrees.
	constexpr float HandsAt = 20.f;
	/// Arms are drawn as if through this lens, whatever the player has set for the world, and so much smaller.
	constexpr float Lens = 70.f;
	constexpr float Smaller = 0.6f;
	/// They hang behind a turning view by this at most, in degrees.
	constexpr double MostLate = 3.0;
	/// From the feet to the eyes, in centimetres. Farther away the camera shows something else than what the player sees.
	constexpr double EyesNear = 350.0;
}

void AFFPeople::DrawArms(const UFFLinkSubsystem& Link, const FfFrame& Frame, float Time)
{
	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	const APawn* Pawn = Player ? Player->GetPawn() : nullptr;
	UCameraComponent* Camera = Pawn && Player->GetViewTarget() == Pawn ? Pawn->FindComponentByClass<UCameraComponent>() : nullptr;
	// Through the lens of a clockwork spider nobody sees the own hands.
	const bool bOwnEyes = Camera && Frame.me.player >= 0 && !Frame.steers && FVector::Dist(Camera->GetComponentLocation(), FFPlace::Vector(Frame.me.feet)) < EyesNear;
	DrawOwnToolArm(Link, Frame, bOwnEyes ? Camera : nullptr, Time);
	const FfSword* Sword = bOwnEyes ? FFPerson::SwordOf(Frame, uint32(Frame.me.player)) : nullptr;
	const Work Now = bOwnEyes && !Sword ? FFPerson::Own(Frame) : Work{};
	const bool bShows = Now.Gesture != Shows::Nothing && Now.Gesture != Shows::Nods && Now.Gesture != Shows::ShakesHead;
	const bool bBusy = Now.What != Does::Nothing || Now.bCarries || bShows;
	// Reins and oars belong to the hands of the body, which this view doesn't show.
	const bool bReady = bOwnEyes && !Sword && !bBusy && !Frame.riding && !(Frame.fights && Frame.fights->lies);
	const bool bUp = bBusy || bReady;
	const FfPoint& Speed = Frame.me.speed;
	In->ArmsReady.Go(Time, bReady, Frame.riding ? 0.f : float(FMath::Sqrt(Speed.x * Speed.x + Speed.z * Speed.z)), float(Speed.y), Frame.me.on_ground != 0,
		(Frame.moving & FF_SWIMS) != 0, Frame.waits_in_hand);
	const float Before = Sword ? 0.f : In->ArmsUp;
	In->ArmsUp = Sword ? 0.f : bOwnEyes ? FMath::FInterpConstantTo(In->ArmsUp, bUp ? 1.f : 0.f, Time, bBusy ? 7.f : 4.f) : 0.f;
	const bool bFights = Sword && Sword->doing != FF_LIES;
	Arms->SetVisibility(bFights || In->ArmsUp > 0.f);
	Tone(Arms, Frame.me.look);
	if (!bFights && In->ArmsUp <= 0.f)
	{
		ArmsTool->SetVisibility(false);
		ArmsExtra->SetVisibility(false);
		return;
	}
	const FRotator View = Camera->GetComponentRotation();
	if (Eyes != Camera || Arms->GetAttachParent() != Camera)
	{
		Eyes = Camera;
		Arms->AttachToComponent(Camera, FAttachmentTransformRules::KeepRelativeTransform);
		Camera->SetEnableFirstPersonFieldOfView(true);
		Camera->SetFirstPersonFieldOfView(Lens);
		Camera->SetEnableFirstPersonScale(true);
		Camera->SetFirstPersonScale(Smaller);
	}
	if (bFights)
	{
		// In a fight the hands are not led by the eyes: they are where the rules have the weapon, seen from wherever the eyes are.
		Seen Fighter;
		Fighter.Seconds = Time;
		Fighter.Fight = In->ArmsStop.Step(FFPerson::Held(*Sword), Time);
		In->OwnWeapon = Fighter.Fight;
		In->OwnWeapon.Drawn = 0.f;
		In->bOwnArmed = true;
		if (const Work Drawing = FFPerson::Own(Frame); Drawing.What == Does::Unsheathing)
		{
			Fighter.What = Drawing.What;
			Fighter.For = Drawing.For;
		}
		In->ArmsPose->Step(Fighter);
		if (UFFPersonBody* Shown = Cast<UFFPersonBody>(Arms->GetAnimInstance()))
		{
			In->ArmsSuit.Fill(In->ArmsPose->Now, Shown->Bones);
		}
		Arm(ArmsTool, ArmsExtra, Fighter.Fight, In->ArmsPose->Now);
		if (Fighter.What == Does::Unsheathing && Fighter.For < DrawnAfter)
		{
			ArmsTool->SetVisibility(false);
			ArmsExtra->SetVisibility(false);
		}
		Arms->SetWorldLocationAndRotation(FFPlace::Vector(Sword->feet), FFPersonSpace::Facing(Sword->turn));
		// One's own plates fall before one's feet, too.
		LosePlates(Link, In->OwnPlates, FFPerson::Held(*Sword), FFPlace::Vector(Sword->feet), FFPersonSpace::Facing(Sword->turn), In->Moves.Rest);
		return;
	}
	if (Before <= 0.f)
	{
		In->Late = View;
		In->ArmsPose->Reset();
	}

	// The body stands still here: the camera moves with every step already, and the arms with it.
	Seen What;
	What.Seconds = Time;
	What.What = Now.What;
	What.For = Now.For;
	What.bCarries = Now.bCarries;
	What.Gesture = Now.Gesture;
	What.GestureFor = Now.For;
	What.Y = Frame.me.feet.y; // rungs stay where they are
	if (const FInside::FThing* Thing = In->Things.Find(Now.At))
	{
		What.RungsFrom = Thing->Low[1];
	}
	What.Own = In->ArmsReady;
	What.bOwn = true;
	In->ArmsPose->Step(What);
	if (UFFPersonBody* Shown = Cast<UFFPersonBody>(Arms->GetAnimInstance()))
	{
		In->ArmsSuit.Fill(In->ArmsPose->Now, Shown->Bones);
	}
	// With nothing to do, the tool of the bag waits in it, or the hammer, or nothing.
	const bool bWaits = Now.What == Does::Nothing && Now.InHand < 0 && In->ArmsReady.Keeps() && In->ArmsReady.Holds >= 2;
	UStaticMesh* Mesh = InHand(Link, bWaits ? int32(In->ArmsReady.Holds) - 2 : Now.InHand);
	const bool bInBoth = Mesh && Now.bCarries;
	Mesh = Mesh ? Mesh : HandTools[int32(In->ArmsPose->Holds())].Get();
	if (Mesh && ArmsTool->GetStaticMesh() != Mesh)
	{
		ArmsTool->SetStaticMesh(Mesh);
	}
	Paint(ArmsTool, ArmsTool->GetStaticMesh(), 0);
	ArmsExtra->SetVisibility(false);
	ArmsTool->SetRelativeTransform(FFPersonSpace::To(bInBoth ? In->Moves.HeldInBoth(In->ArmsPose->Now) : In->ArmsPose->Tool()));
	ArmsTool->SetVisibility(Mesh != nullptr);
	if (In->bOwnArmed && Now.What == Does::Sheathing && Now.For < 0.6)
	{
		Arm(ArmsTool, ArmsExtra, In->OwnWeapon, In->ArmsPose->Now);
	}

	// Work is done at the height of the belt, which nobody sees who looks ahead: the arms are lifted into the picture.
	if (bUp)
	{
		// Hands in front of the chest have to come up; raised ones are in the picture by themselves.
		const float Raises = Now.Gesture == Shows::Claps || Now.Gesture == Shows::Beckons ? 28.f : 0.f;
		const float Lift = bReady ? 0.f : bShows ? Raises : FMath::Max(0.f, In->Below[int32(Now.What == Does::Nothing ? Does::Carrying : Now.What)] - HandsAt);
		In->ArmsLift = Before <= 0.f ? Lift : FMath::FInterpTo(In->ArmsLift, Lift, Time, 8.f);
	}
	FRotator Behind = (In->Late - View).GetNormalized();
	const double Fade = FMath::Exp(-16.0 * Time);
	Behind.Pitch = FMath::Clamp(Behind.Pitch * Fade, -MostLate, MostLate);
	Behind.Yaw = FMath::Clamp(Behind.Yaw * Fade, -MostLate, MostLate);
	In->Late = FRotator(View.Pitch + Behind.Pitch, View.Yaw + Behind.Yaw, 0.0);

	// The eyes of this body lie in the camera, wherever the clip moves the head. In a single act the body leans and
	// reaches: there the eyes stay where they are when it stands, or the reach would not be seen.
	const int32 Skull = In->Moves.KeyBone[Head];
	const Vec Moved = In->ArmsPose->Now[Skull].P;
	const FVector Eye = FFPersonSpace::To((Now.What >= Does::Opening ? In->Moves.Rest[Skull].P.To(Moved, EyesGo(Now.What)) : Moved) + EyesAt);
	const FQuat Turn = FRotator(In->ArmsLift + Behind.Pitch, Behind.Yaw, 0.0).Quaternion() * FFPersonSpace::Facing(0.0);
	const float Down = 35.f * (1.f - FMath::SmoothStep(0.f, 1.f, In->ArmsUp));
	Arms->SetRelativeLocationAndRotation(-Turn.RotateVector(Eye) - FVector(0.0, 0.0, Down), Turn);
}
