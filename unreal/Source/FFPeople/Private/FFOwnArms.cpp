// The own player's arms, seen from their eyes: empty hands hang and swing with the steps, or what
// they work with waits in the right one until they do something else.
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
	/// Hands on the reins are this far below somebody who looks level.
	constexpr float ReinsAt = 25.f;
	/// They hang behind a turning view by this at most, in degrees.
	constexpr double MostLate = 3.0;
	/// From the feet to the eyes, in centimetres. Farther away the camera shows something else than what the player sees.
	constexpr double EyesNear = 350.0;
	/// In a fight the own hands are drawn so much farther out, in centimetres, than the rules have them, and up to so much
	/// higher. There, at the height of the belt, somebody who looks ahead sees neither their fists nor the hilt.
	constexpr double FightUp = 26.0, FightOn = 14.0;
	/// The full height is for hands so far below the eyes. Nearer to them it is less, and nothing at their height: an arm
	/// that is raised for a blow would hide the other one.
	constexpr double FightLow = 43.0;
}

void AFFPeople::DrawArms(const UFFLinkSubsystem& Link, const FfFrame& Frame, float Time)
{
	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	const APawn* Pawn = Player ? Player->GetPawn() : nullptr;
	UCameraComponent* Camera = Pawn && Player->GetViewTarget() == Pawn ? Pawn->FindComponentByClass<UCameraComponent>() : nullptr;
	// In third person the whole body is drawn, see Draw.
	const bool bBehind = Camera && Camera->ComponentHasTag(TEXT("FFBehind"));
	// Through the lens of a clockwork spider nobody sees the own hands.
	// Everything about the hands is in the body's own centimetres; `Size` takes them to those of the world.
	const double Size = FFPerson::SizeOf(Frame.me);
	const bool bOwnEyes = Camera && !bBehind && Frame.me.player >= 0 && !Frame.steers && FVector::Dist(Camera->GetComponentLocation(), FFPlace::Vector(Frame.me.feet)) < EyesNear * Size;
	DrawOwnToolArm(Link, Frame, bOwnEyes ? Camera : nullptr, Time);
	const FfSword* Sword = bOwnEyes ? FFPerson::SwordOf(Frame, uint32(Frame.me.player)) : nullptr;
	Work Now = bOwnEyes && !Sword ? FFPerson::Own(Frame) : Work{};
	if (char Name[64] = {}; Now.What == Does::Gathering && Now.InHand >= 0)
	{
		Link.Library().name(Link.Client(), FF_ITEM, Now.InHand, Name, sizeof(Name));
		Now.What = FFPerson::ByTool(Now.What, Name);
	}
	const bool bShows = Now.Gesture != Shows::Nothing && Now.Gesture != Shows::Nods && Now.Gesture != Shows::ShakesHead;
	const bool bBusy = Now.What != Does::Nothing || Now.bCarries || bShows;
	// The hands on the reins stay over the horse's neck when the rider looks around, and those on the oars stay on them.
	const FFFHorses::FSkiff* Skiff = bOwnEyes && !Sword && !bBusy && Frame.riding ? Link.Horses.Skiffs.Find(Frame.riding) : nullptr;
	const FFFHorses::FHorse* Horse = bOwnEyes && !Sword && !bBusy && Frame.riding ? Link.Horses.Near.FindByPredicate([&](const FFFHorses::FHorse& Is) { return Is.Entity == Frame.riding && !Is.bCart; }) : nullptr;
	const FFFHorses::FBit* Bit = Horse ? Link.Horses.Bits.Find(Horse->Entity) : nullptr;
	const bool bSwings = Now.What == Does::Swinging || SeenAtWork(Now.What);
	const bool bReady = bOwnEyes && !Sword && (!bBusy || bSwings) && !Frame.riding && !(Frame.fights && Frame.fights->lies);
	const bool bUp = bBusy || bReady || Bit || Skiff;
	const FfPoint& Speed = Frame.me.speed;
	const double Pace = FFPerson::Metre() / Size;
	In->ArmsReady.Go(Time, bReady, Frame.riding ? 0.f : float(FMath::Sqrt(Speed.x * Speed.x + Speed.z * Speed.z) * Pace), float(Speed.y * Pace), Frame.me.on_ground != 0,
		(Frame.moving & FF_SWIMS) != 0, Frame.waits_in_hand);
	const float Before = Sword ? 0.f : In->ArmsUp;
	In->ArmsUp = Sword ? 0.f : bOwnEyes ? FMath::FInterpConstantTo(In->ArmsUp, bUp ? 1.f : 0.f, Time, bBusy ? 7.f : 4.f) : 0.f;
	const bool bFights = Sword && Sword->doing != FF_LIES && !FFPerson::Grips::Lies(Sword->doing);
	Arms->SetVisibility(bFights || In->ArmsUp > 0.f);
	Tone(Arms, Frame.me.look);
	for (UStaticMeshComponent* Strap : Reins)
	{
		Strap->SetVisibility(Bit && In->ArmsUp > 0.f);
	}
	if (!bFights && In->ArmsUp <= 0.f)
	{
		ArmsTool->SetVisibility(false);
		ArmsExtra->SetVisibility(false);
		return;
	}
	const FRotator View = Camera->GetComponentRotation();
	if (Arms->GetRelativeScale3D().X != Size)
	{
		Arms->SetRelativeScale3D(FVector(Size));
	}
	if (Eyes != Camera || Arms->GetAttachParent() != Camera)
	{
		Eyes = Camera;
		Arms->AttachToComponent(Camera, FAttachmentTransformRules::KeepRelativeTransform);
		Camera->SetEnableFirstPersonFieldOfView(true);
		Camera->SetFirstPersonFieldOfView(Lens);
		Camera->SetEnableFirstPersonScale(true);
		Camera->SetFirstPersonScale(Smaller);
	}
	// The oars are drawn through the lens of the world, so the hands on them are, too.
	const EFirstPersonPrimitiveType Through = Skiff ? EFirstPersonPrimitiveType::None : EFirstPersonPrimitiveType::FirstPerson;
	if (Arms->FirstPersonPrimitiveType != Through)
	{
		Arms->FirstPersonPrimitiveType = Through;
		Arms->MarkRenderStateDirty();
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
		if (Sword->doing >= FFPerson::Grips::HasHold)
		{
			ArmsTool->SetVisibility(false);
			ArmsExtra->SetVisibility(false);
		}
		if (Fighter.What == Does::Unsheathing && Fighter.For < DrawnAfter)
		{
			ArmsTool->SetVisibility(false);
			ArmsExtra->SetVisibility(false);
		}
		const FQuat Faces = FFPersonSpace::Facing(Sword->turn);
		const std::vector<Place>& Shape = In->ArmsPose->Now;
		const double Hands = FMath::Max(Shape[In->Moves.Arm[0][Wrist]].P.Y, Shape[In->Moves.Arm[1][Wrist]].P.Y) * 100.0;
		const double Below = (Camera->GetComponentLocation().Z - FFPlace::Vector(Sword->feet).Z) / Size - Hands;
		const double Raised = FightUp * FMath::Clamp(Below / FightLow, 0.0, 1.0);
		Arms->SetWorldLocationAndRotation(FFPlace::Vector(Sword->feet) + Faces.RotateVector(FVector(0.0, FightOn, Raised)) * Size, Faces);
		// One's own plates fall before one's feet, too.
		LosePlates(Link, In->OwnPlates, FFPerson::Held(*Sword), FFPlace::Vector(Sword->feet), FFPersonSpace::Facing(Sword->turn), Size, In->Moves.Rest);
		return;
	}
	if (Skiff)
	{
		Seen Rower;
		Rower.Seconds = Time;
		Rower.bOwn = true;
		Rower.bRows = true;
		Rower.bOnGround = false;
		Rower.Oars = Skiff->Oars;
		In->ArmsUp = 1.f;
		In->ArmsPose->Step(Rower);
		if (UFFPersonBody* Shown = Cast<UFFPersonBody>(Arms->GetAnimInstance()))
		{
			In->ArmsSuit.Fill(In->ArmsPose->Now, Shown->Bones);
		}
		ArmsTool->SetVisibility(false);
		ArmsExtra->SetVisibility(false);
		Arms->SetWorldLocationAndRotation(Skiff->At, FFPersonSpace::Facing(Skiff->Yaw));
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
	What.bWithTool = Now.InHand >= 0;
	What.Gesture = Now.Gesture;
	What.GestureFor = Now.For;
	What.Y = FFPlace::Vector(Frame.me.feet).Z / 100.0 / Size; // rungs stay where they are
	if (const FInside::FThing* Thing = In->Things.Find(Now.At))
	{
		What.RungsFrom = Thing->Low[1] / Size;
	}
	What.Own = In->ArmsReady;
	What.bOwn = true;
	What.Seat = Bit ? 1.5f : 0.f; // seen from the head, whatever its height
	In->ArmsPose->Step(What);
	if (UFFPersonBody* Shown = Cast<UFFPersonBody>(Arms->GetAnimInstance()))
	{
		In->ArmsSuit.Fill(In->ArmsPose->Now, Shown->Bones);
	}
	// With nothing to do, the tool of the bag waits in it, or the hammer, or nothing.
	const bool bWaits = Now.What == Does::Nothing && Now.InHand < 0 && In->ArmsReady.Keeps() && In->ArmsReady.Holds >= 2;
	const int32 Item = bWaits ? int32(In->ArmsReady.Holds) - 2 : Now.InHand;
	FFHeldTool Parts;
	const bool bParts = Now.What != Does::Crafting && Now.What != Does::Stooping && PutTogether(Link, Item, Frame.own_tool.head ? &Frame.own_tool : nullptr, Parts);
	UStaticMesh* Mesh = bParts ? Parts.Head : InHand(Link, Item);
	Mesh = HoldsYet(Now.What, Now.For) ? Mesh : nullptr;
	const bool bInBoth = Mesh && Now.bCarries;
	const bool bShowsParts = Mesh && bParts, bRod = bInBoth && bParts && Parts.bRod;
	const bool bThing = Mesh && (Now.What == Does::Crafting || Now.What == Does::Stooping);
	Mesh = Mesh ? Mesh : HandTools[int32(In->ArmsPose->Holds())].Get();
	if (Mesh && ArmsTool->GetStaticMesh() != Mesh)
	{
		ArmsTool->SetStaticMesh(Mesh);
	}
	if (bShowsParts)
	{
		ShowTool(ArmsTool, Parts);
	}
	else
	{
		Paint(ArmsTool, ArmsTool->GetStaticMesh(), 0);
	}
	ArmsExtra->SetVisibility(false);
	ArmsTool->SetRelativeTransform(bRod ? RodInHand(In->ArmsPose->Now) : bThing ? ThingInHand(Mesh, Now.What, In->ArmsPose->Now) : FFPersonSpace::To(bInBoth ? In->Moves.HeldInBoth(In->ArmsPose->Now) : In->ArmsPose->Tool()));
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
		float Lift = bReady ? 0.f : bShows ? Raises : FMath::Max(0.f, In->Below[int32(Now.What == Does::Nothing || Now.bCarries ? Does::Carrying : Now.What)] - HandsAt);
		if (Bit)
		{
			const auto& Is = In->ArmsPose->Now;
			const Vec Hands = Is[In->Moves.Arm[0][Wrist]].P.To(Is[In->Moves.Arm[1][Wrist]].P, 0.5f) - Is[In->Moves.KeyBone[Head]].P - EyesAt;
			Lift = FMath::Max(0.f, FMath::RadiansToDegrees(FMath::Atan2(-Hands.Y, Hands.Z)) - ReinsAt);
		}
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
	const FVector Eye = FFPersonSpace::To((Now.What >= Does::Opening && !bSwings ? In->Moves.Rest[Skull].P.To(Moved, EyesGo(Now.What)) : Moved) + EyesAt);
	const FQuat Ahead = Bit ? View.Quaternion().Inverse() * FRotator(In->ArmsLift, Horse->Yaw, 0.0).Quaternion() : FRotator(In->ArmsLift + Behind.Pitch, Behind.Yaw, 0.0).Quaternion();
	const FQuat Turn = Ahead * FFPersonSpace::Facing(0.0);
	const float Down = 35.f * (1.f - FMath::SmoothStep(0.f, 1.f, In->ArmsUp));
	const FVector From = -Turn.RotateVector(Eye) - FVector(0.0, 0.0, Down);
	Arms->SetRelativeLocationAndRotation(From * Size, Turn);
	if (!Bit)
	{
		return;
	}
	// The horse is drawn through the lens of the world and the hands through their own: a strap goes from where the hand is seen.
	const double Wider = FMath::Tan(FMath::DegreesToRadians(Camera->FieldOfView / 2.0)) / FMath::Tan(FMath::DegreesToRadians(Lens / 2.0));
	for (int32 Side = 0; Side < Reins.Num(); ++Side)
	{
		const Place& Hand = In->ArmsPose->Now[In->Moves.Arm[Side][Wrist]];
		const FVector Fist = (Turn.RotateVector(FFPersonSpace::To(Hand * In->Moves.GripOf(Side).P)) + From) * Smaller * Size;
		const FVector Holds = Camera->GetComponentTransform().TransformPositionNoScale(Fist * FVector(1.0, Wider, Wider));
		const FVector Way = Horse->At + FFPersonSpace::Facing(Horse->Yaw).RotateVector(Side == 0 ? Bit->Left : Bit->Right) - Holds;
		Reins[Side]->SetWorldTransform(FTransform(FRotationMatrix::MakeFromZX(Way, FVector::UpVector).ToQuat(), Holds, FVector(Size, Size, Way.Size() / 100.0)));
	}
}
