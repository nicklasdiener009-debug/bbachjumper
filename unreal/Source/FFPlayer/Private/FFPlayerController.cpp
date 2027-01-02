#include "FFPlayerController.h"

#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "UnrealClient.h"

#include "Camera/CameraComponent.h"
#include "Camera/PlayerCameraManager.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/GameInstance.h"
#include "FFAimDot.h"
#include "FFBody.h"
#include "FFKeys.h"
#include "FFLinkSubsystem.h"
#include "FFReady.h"
#include "HAL/PlatformTime.h"
#include "InputCoreTypes.h"
#include "Kismet/KismetSystemLibrary.h"
#include "Misc/CommandLine.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "UnrealClient.h"

namespace
{
	/// Of the eyes above the feet, on the fixed walk.
	constexpr double EyesUp = 166.0;
	/// Degrees for each point the mouse moves.
	constexpr double MouseSpeed = 0.126;
	/// Degrees by which the view widens in a full run.
	constexpr double Wider = 6.0;
	/// So much of its width the view loses behind a drawn bow, and the bow's number in FfSword.weapon.
	constexpr double Narrower = 0.22;
	constexpr uint32 Bow = 5;
	/// A blow that takes this much of a life moves the view the most.
	constexpr double Hardest = 30.0;
	/// In a script: from so many metres on it faces an enemy, turning at most so many degrees a second.
	constexpr double FaceWithin = 20.0;
	constexpr double FaceSpeed = 45.0;
	/// In a script: how close it goes to the bark of a tree, and how high on the trunk it looks (m).
	constexpr double TreeWithin = 0.9;
	constexpr double TreeLook = 1.2;

	const FfSword* SwordOf(const FfFights& Fights, uint32 Player)
	{
		for (const FfSword& Sword : MakeArrayView(Fights.swords, Fights.sword_count))
		{
			if (Sword.player == Player)
			{
				return &Sword;
			}
		}
		return nullptr;
	}
	/// The own weapon, or null.
	const FfSword* OwnSword(const FfFrame* Frame)
	{
		const bool bOwn = Frame && Frame->fights && Frame->fights->armed && Frame->fights->sword_count > 0 && Frame->fights->swords[0].own;
		return bOwn ? &Frame->fights->swords[0] : nullptr;
	}
	/// Seconds that the fixed walk waits for models and pictures at most.
	constexpr double Patience = 180.0;
	/// While land appears the view is dark: seconds until the first look whether it is there, between two looks, how
	/// long it waits at most, and how long it takes to get light.
	constexpr double LooksFirst = 1.0;
	constexpr double LookAgain = 0.25;
	constexpr double DarkAtMost = 20.0;
	constexpr float GetsLight = 0.8f;
	const FLinearColor Dark(0.008f, 0.006f, 0.004f);
	const TCHAR* const Kept = TEXT("FactoryFighter.Looking");
	/// Third person: how near and far the camera may be set, and by how much one notch of the wheel moves it. Metres
	/// of the own body.
	constexpr double ZoomNearest = 1.2, ZoomFarthest = 5.0, OneNotch = 0.3;
	/// To the side of the eyes, in the same metres.
	constexpr double Shoulder = 0.45;
}

void FFFLooking::Load()
{
	GConfig->GetDouble(Kept, TEXT("View"), View, GGameUserSettingsIni);
	GConfig->GetDouble(Kept, TEXT("Mouse"), Mouse, GGameUserSettingsIni);
	GConfig->GetDouble(Kept, TEXT("Camera"), Camera, GGameUserSettingsIni);
	GConfig->GetBool(Kept, TEXT("UpsideDown"), bUpsideDown, GGameUserSettingsIni);
	GConfig->GetBool(Kept, TEXT("Behind"), bBehind, GGameUserSettingsIni);
	GConfig->GetDouble(Kept, TEXT("Distance"), Distance, GGameUserSettingsIni);
	GConfig->GetBool(Kept, TEXT("LeftShoulder"), bLeftShoulder, GGameUserSettingsIni);
	// The file can hold anything.
	View = FMath::Clamp(View, 70.0, 120.0);
	Mouse = FMath::Clamp(Mouse, 20.0, 400.0);
	Camera = FMath::Clamp(Camera, 0.0, 100.0);
	Distance = FMath::Clamp(Distance, ZoomNearest, ZoomFarthest);
}

void FFFLooking::Keep() const
{
	GConfig->SetDouble(Kept, TEXT("View"), View, GGameUserSettingsIni);
	GConfig->SetDouble(Kept, TEXT("Mouse"), Mouse, GGameUserSettingsIni);
	GConfig->SetDouble(Kept, TEXT("Camera"), Camera, GGameUserSettingsIni);
	GConfig->SetBool(Kept, TEXT("UpsideDown"), bUpsideDown, GGameUserSettingsIni);
	GConfig->SetBool(Kept, TEXT("Behind"), bBehind, GGameUserSettingsIni);
	GConfig->SetDouble(Kept, TEXT("Distance"), Distance, GGameUserSettingsIni);
	GConfig->SetBool(Kept, TEXT("LeftShoulder"), bLeftShoulder, GGameUserSettingsIni);
	GConfig->Flush(false, GGameUserSettingsIni);
}

void AFFPlayerController::BeginPlay()
{
	Super::BeginPlay();
	// The engine's own words in the corner ("Preparing Textures") are for its makers.
	GAreScreenMessagesEnabled = false;
	DarkSince = FPlatformTime::Seconds();
	Tool = GetWorld()->SpawnActor<AFFHands>();
	bWalking = FParse::Param(FCommandLine::Get(), TEXT("FFWalk"));
	FParse::Value(FCommandLine::Get(), TEXT("FFPictures="), Pictures);
	FParse::Value(FCommandLine::Get(), TEXT("FFWatchFor="), WatchFor);
	if (bWalking && !Walk.Load())
	{
		UE_LOG(LogFFLink, Error, TEXT("Data/walk.json can't be read."));
		UKismetSystemLibrary::QuitGame(this, this, EQuitPreference::Quit, false);
		bWalking = false;
	}
	FString WatchFile;
	const bool bAsked = FParse::Value(FCommandLine::Get(), TEXT("FFWatch="), WatchFile);
	bWatching = !bWalking && (bAsked || (Link() && Link()->IsMenu()));
	if (bWatching && !Watch.Load(bAsked ? WatchFile : FPaths::ProjectDir() / TEXT("Data/menu.json")))
	{
		UE_LOG(LogFFLink, Error, TEXT("%s can't be read."), bAsked ? *WatchFile : TEXT("Data/menu.json"));
	}
	bActing = !bWalking && !bWatching && FCString::Strifind(FCommandLine::Get(), TEXT("-FFAct")) != nullptr;
	if (bActing && !Script.Load())
	{
		UE_LOG(LogFFLink, Error, TEXT("Data/act.json can't be read."));
		UKismetSystemLibrary::QuitGame(this, this, EQuitPreference::Quit, false);
		bActing = false;
	}
	SetInControl(!bWalking);
	// What is filmed looks the same on every computer.
	if (!bWalking && !bActing)
	{
		Looking.Load();
	}
}

void AFFPlayerController::SetLooking(const FFFLooking& New)
{
	Looking = New;
	Looking.Keep();
}

void AFFPlayerController::SetInControl(bool bNow)
{
	bInControl = bNow;
	bShowMouseCursor = !bNow && !bWalking;
	if (bNow)
	{
		SetInputMode(FInputModeGameOnly());
	}
	else
	{
		SetInputMode(FInputModeGameAndUI());
	}
}

UFFLinkSubsystem* AFFPlayerController::Link() const
{
	const UGameInstance* Game = GetGameInstance();
	return Game ? Game->GetSubsystem<UFFLinkSubsystem>() : nullptr;
}

void AFFPlayerController::NotePad()
{
	const bool bHolds = IsInputKeyDown(FFKeys::PadHold());
	for (const FFFPadButton& One : FFKeys::Pad())
	{
		if (WasInputKeyJustPressed(One.Button))
		{
			if (bHolds)
			{
				WithHold.Add(One.Button);
			}
			else
			{
				WithHold.Remove(One.Button);
			}
		}
	}
}

/// Whether the button does its usual thing now. With a weapon out the holding button is the step aside
/// and changes nothing for the others.
bool AFFPlayerController::PadFree(const FKey& Button) const
{
	if (!WithHold.Contains(Button) || !FFKeys::HasHeld(Button))
	{
		return true;
	}
	const UFFLinkSubsystem* Game = Link();
	const FfFrame* Frame = Game ? Game->Frame() : nullptr;
	return Frame && Frame->fights && Frame->fights->armed;
}

bool AFFPlayerController::PadMatches(const FFFPadButton& One) const
{
	return One.bHeld ? WithHold.Contains(One.Button) : PadFree(One.Button);
}

bool AFFPlayerController::PadDown(const TCHAR* Action) const
{
	const FFFPadButton* One = FFKeys::PadOf(Action);
	return One && IsInputKeyDown(One->Button) && PadMatches(*One);
}

bool AFFPlayerController::PadPressed(const TCHAR* Action) const
{
	const FFFPadButton* One = FFKeys::PadOf(Action);
	return One && WasInputKeyJustPressed(One->Button) && PadMatches(*One);
}

FFFWish AFFPlayerController::FromKeys() const
{
	FFFWish Wish;
	const auto Down = [this](const TCHAR* Action) { return IsInputKeyDown(FFKeys::Of(Action)); };
	Wish.Right = double(Down(TEXT("move_right"))) - double(Down(TEXT("move_left")));
	Wish.Forward = double(Down(TEXT("move_forward"))) - double(Down(TEXT("move_back")));
	// A key can go down and up again between two frames.
	const auto Hit = [this](const TCHAR* Action)
	{
		const FKey Key = FFKeys::Of(Action);
		return IsInputKeyDown(Key) || WasInputKeyJustPressed(Key);
	};
	Wish.bJump = Hit(TEXT("jump"));
	Wish.bSprint = Down(TEXT("sprint"));
	Wish.bCrouch = Down(TEXT("crouch"));
	float X = 0.f, Y = 0.f;
	GetInputMouseDelta(X, Y);
	// Behind a drawn bow the hand is as much calmer as the view is narrower.
	const double Speed = MouseSpeed * Looking.Mouse / 100.0 * (1.0 - Narrower * Drawn);
	Wish.TurnRight = X * Speed;
	Wish.TurnUp = Y * (Looking.bUpsideDown ? -Speed : Speed);
	// A controller does the same beside the keys: the left stick walks, the right one looks.
	const auto Stick = [this](const FKey& Of)
	{
		const float Value = GetInputAnalogKeyState(Of);
		return FMath::Abs(Value) > 0.15f ? double(Value) : 0.0;
	};
	Wish.Right = FMath::Clamp(Wish.Right + Stick(EKeys::Gamepad_LeftX), -1.0, 1.0);
	Wish.Forward = FMath::Clamp(Wish.Forward + Stick(EKeys::Gamepad_LeftY), -1.0, 1.0);
	const double Turn = 160.0 * GetWorld()->GetDeltaSeconds() * Looking.Mouse / 100.0 * (1.0 - Narrower * Drawn);
	Wish.TurnRight += Stick(EKeys::Gamepad_RightX) * Turn;
	Wish.TurnUp += Stick(EKeys::Gamepad_RightY) * (Looking.bUpsideDown ? -Turn : Turn);
	// The buttons of the controller, as they are set now.
	const auto Pad = [this](const TCHAR* Action) { return PadDown(Action) || PadPressed(Action); };
	Wish.bJump |= Pad(TEXT("jump"));
	Wish.bSprint |= PadDown(TEXT("sprint"));
	Wish.bCrouch |= PadDown(TEXT("crouch"));
	Wish.bWeapon = WasInputKeyJustPressed(FFKeys::Of(TEXT("weapon"))) || PadPressed(TEXT("weapon"));
	const UFFLinkSubsystem* Game = Link();
	const FfFrame* Frame = Game ? Game->Frame() : nullptr;
	const bool bArmed = Frame && Frame->fights && Frame->fights->armed;
	if (bArmed)
	{
		// The same buttons as for building, which has nothing to do while a weapon is out.
		const bool bThrust = Hit(TEXT("build_pick")) || Pad(TEXT("build_pick")) || Pad(TEXT("crouch"));
		// A thrust is a strike with a button of its own.
		const bool bAside = IsInputKeyDown(FFKeys::PadHold()) || WasInputKeyJustPressed(FFKeys::PadHold());
		Wish.Blows = (Hit(TEXT("build_place")) || bThrust || Pad(TEXT("build_place")) ? FF_STRIKE : 0)
			| (Hit(TEXT("build_cancel")) || Pad(TEXT("build_cancel")) ? FF_GUARD : 0)
			| (Hit(TEXT("jump")) || bAside ? FF_STEP_ASIDE : 0)
			// The key that crouches on foot; with a step to a side head and chest lean out of the way.
			| (Down(TEXT("crouch")) ? FF_DUCK : 0)
			// The key that turns what is being built: a kick, low from a duck, and with the guard up a shove.
			| (Hit(TEXT("build_rotate")) ? FF_KICK : 0);
		Wish.Thrust = bThrust ? 1 : 0;
		Wish.bJump = false;
	}
	const FFFFingers Fingers = FingersFromKeys();
	if (!bArmed)
	{
		Wish.Fingers = Fingers;
	}
	// Another weapon, a tool or something to build: the numbers work with a weapon out too.
	Wish.Fingers.Slot = Fingers.Slot;
	// With nothing to build in hand the wheel goes to the next number that has something.
	const int32 Notch = int32(WasInputKeyJustPressed(EKeys::MouseScrollDown)) - int32(WasInputKeyJustPressed(EKeys::MouseScrollUp));
	if (Notch != 0 && !IsInputKeyDown(FFKeys::Of(TEXT("view"))) && Wish.Fingers.Slot == INDEX_NONE && Tool && Tool->Shown().Held.Key.IsEmpty())
	{
		const TArray<TPair<FString, FString>>& Bar = Tool->Shown().Slots;
		for (int32 I = 1; I < Bar.Num(); ++I)
		{
			const int32 Next = (PadSlot + I * Notch + Bar.Num()) % Bar.Num();
			if (!Bar[Next].Key.IsEmpty())
			{
				PadSlot = Next;
				Wish.Fingers.Slot = Next;
				break;
			}
		}
	}
	return Wish;
}

FFFFingers AFFPlayerController::FingersFromKeys() const
{
	FFFFingers Fingers;
	const auto Key = [&](const FKey& Of, uint32 Means)
	{
		Fingers.Held |= IsInputKeyDown(Of) ? Means : 0;
		Fingers.Pressed |= WasInputKeyJustPressed(Of) ? Means : 0;
	};
	// Each action by its key and by its button.
	const auto Both = [&](const TCHAR* Name, uint32 Means)
	{
		Key(FFKeys::Of(Name), Means);
		Fingers.Held |= PadDown(Name) ? Means : 0;
		Fingers.Pressed |= PadPressed(Name) ? Means : 0;
	};
	Both(TEXT("build_place"), FF_KEY_PLACE);
	Both(TEXT("build_remove"), FF_KEY_REMOVE);
	Both(TEXT("build_many"), FF_KEY_MANY);
	const bool bBack = IsInputKeyDown(FFKeys::Of(TEXT("sprint"))) || PadDown(TEXT("sprint"));
	Both(TEXT("build_rotate"), bBack ? FF_KEY_TURN_BACK : FF_KEY_TURN);
	Both(TEXT("build_grid"), FF_KEY_GRID);
	Both(TEXT("build_cancel"), FF_KEY_BACK);
	Both(TEXT("build_lock"), FF_KEY_KEEP);
	Both(TEXT("build_pick"), FF_KEY_SAME);
	Both(TEXT("build_copy"), FF_KEY_COPY);
	Both(TEXT("build_undo"), FF_KEY_UNDO);
	Both(TEXT("build_redo"), FF_KEY_REDO);
	Both(TEXT("interact"), FF_KEY_USE);
	Key(EKeys::Right, FF_KEY_RIGHT);
	Key(EKeys::Left, FF_KEY_LEFT);
	Key(EKeys::Up, FF_KEY_AWAY);
	Key(EKeys::Down, FF_KEY_NEAR);
	// Only for repeating while held; the notch itself is counted below.
	Both(TEXT("build_raise"), FF_KEY_RAISE);
	Both(TEXT("build_lower"), FF_KEY_LOWER);

	// While the key for third person is down the wheel moves that camera.
	const bool bZooms = IsInputKeyDown(FFKeys::Of(TEXT("view")));
	const auto Notch = [this, bZooms](const TCHAR* Action, const FKey& Wheel)
	{
		return int32(WasInputKeyJustPressed(FFKeys::Of(Action))) + int32(PadPressed(Action)) + int32(!bZooms && WasInputKeyJustPressed(Wheel));
	};
	Fingers.Raise = Notch(TEXT("build_raise"), EKeys::MouseScrollUp) - Notch(TEXT("build_lower"), EKeys::MouseScrollDown);

	const FKey Numbers[] = {EKeys::One, EKeys::Two, EKeys::Three, EKeys::Four, EKeys::Five,
		EKeys::Six, EKeys::Seven, EKeys::Eight, EKeys::Nine, EKeys::Zero};
	for (int32 I = 0; I < int32(UE_ARRAY_COUNT(Numbers)); ++I)
	{
		if (WasInputKeyJustPressed(Numbers[I]))
		{
			Fingers.Slot = I;
			PadSlot = I;
		}
		Fingers.SlotsHeld |= IsInputKeyDown(Numbers[I]) ? 1u << I : 0u;
	}
	const auto Stepped = [this](const FKey& Of) { return int32(WasInputKeyJustPressed(Of) && PadFree(Of)); };
	const int32 Step = Stepped(EKeys::Gamepad_DPad_Right) - Stepped(EKeys::Gamepad_DPad_Left);
	if (Step != 0)
	{
		constexpr int32 Slots = int32(UE_ARRAY_COUNT(Numbers));
		PadSlot = (PadSlot + Step + Slots) % Slots;
		Fingers.Slot = PadSlot;
	}
	return Fingers;
}

void AFFPlayerController::Take(const FString& Kind, const FString& Id)
{
	if (UFFLinkSubsystem* Game = Link(); Game && Tool)
	{
		Tool->Pick(*Game, Kind, Id);
	}
}

void AFFPlayerController::Act(const FFFWish& Wish, double Seconds)
{
	UFFLinkSubsystem* Game = Link();
	const FfFrame* Frame = Game ? Game->Frame() : nullptr;
	const bool bArmed = Frame && Frame->fights && Frame->fights->armed;
	const FfSword* Own = OwnSword(Frame);
	if (bArmed)
	{
		// The eyes turn as they always do. The hand goes to the side of a quick flick.
		Hand.Move(Wish.TurnRight, Wish.TurnUp, Seconds);
	}
	else
	{
		Hand.Reset();
	}
	ViewYaw = FRotator::NormalizeAxis(ViewYaw + Wish.TurnRight);
	ViewPitch = FMath::Clamp(ViewPitch + Wish.TurnUp, -88.8, 88.8);
	// Diagonally as fast as straight on.
	FVector2D Way(Wish.Right, Wish.Forward);
	if (Way.SizeSquared() > 1.0)
	{
		Way.Normalize();
	}
	FfWish Move = {};
	Move.size = sizeof(Move);
	Move.what = FF_MOVE;
	Move.right = FMath::RoundToInt32(Way.X * 127.0);
	Move.forward = FMath::RoundToInt32(Way.Y * 127.0);
	Move.turn = FFPlace::Turn(ViewYaw);
	Move.jump = Wish.bJump;
	Move.sprint = Wish.bSprint;
	Move.on = Wish.bCrouch;
	if (bArmed)
	{
		Move.what = FF_FIGHT;
		// Bows and staves aim where the eyes look.
		const bool bAims = Own && (Own->weapon == Bow || Own->weapon >= 7);
		Move.yaw = bAims ? 0.f : float(Hand.Yaw());
		Move.pitch = float(bAims ? FMath::Clamp(ViewPitch, -70.0, 85.0) : Hand.Pitch());
		Move.reach = Wish.Thrust;
		Move.buttons = Wish.Blows;
	}
	if (Game)
	{
		if (Wish.bWeapon)
		{
			FfWish Weapon = {};
			Weapon.size = sizeof(Weapon);
			Weapon.what = bArmed ? FF_SHEATHE : FF_DRAW;
			const uint32 Sent = Game->Send(Weapon);
			if (bActing)
			{
				UE_LOG(LogFFLink, Display, TEXT("act: weapon %s, number %u (0: refused here)"), bArmed ? TEXT("away") : TEXT("out"), Sent);
			}
		}
		Game->Send(Move);
	}
}

void AFFPlayerController::SetPhoto(bool bOn)
{
	if (bOn == (Photo != nullptr) || !PlayerCameraManager)
	{
		return;
	}
	if (bOn)
	{
		PhotoStart = PlayerCameraManager->GetCameraLocation();
		Photo = GetWorld()->SpawnActor<ACameraActor>(PhotoStart, PlayerCameraManager->GetCameraRotation());
		if (!Photo)
		{
			return;
		}
		Photo->GetCameraComponent()->SetFieldOfView(PlayerCameraManager->GetFOVAngle());
		Photo->GetCameraComponent()->SetConstraintAspectRatio(false);
		BeforePhoto = GetViewTarget();
		SetViewTarget(Photo);
	}
	else
	{
		SetViewTarget(BeforePhoto ? BeforePhoto.Get() : GetPawn());
		Photo->Destroy();
		Photo = nullptr;
	}
	OnPhoto.Broadcast(bOn);
}

void AFFPlayerController::FlyPhoto(const FFFWish& Wish, double Seconds)
{
	// Far enough for a good picture, too near to spy on others.
	constexpr double Reach = 3000.0, Speed = 700.0;
	FRotator Look = Photo->GetActorRotation();
	Look.Yaw += Wish.TurnRight;
	Look.Pitch = FMath::Clamp(Look.Pitch + Wish.TurnUp, -85.0, 85.0);
	const double Rise = double(IsInputKeyDown(FFKeys::Of(TEXT("jump"))) || IsInputKeyDown(EKeys::Gamepad_FaceButton_Bottom))
		- double(IsInputKeyDown(EKeys::LeftControl) || IsInputKeyDown(EKeys::Gamepad_FaceButton_Right));
	const FVector Way = Look.Vector() * Wish.Forward + FRotationMatrix(Look).GetUnitAxis(EAxis::Y) * Wish.Right
		+ FVector::UpVector * Rise;
	const FVector To = Photo->GetActorLocation() + Way * Speed * (Wish.bSprint ? 2.0 : 1.0) * Seconds;
	Photo->SetActorLocationAndRotation(PhotoStart + (To - PhotoStart).GetClampedToMaxSize(Reach), Look);
	if (WasInputKeyJustPressed(EKeys::LeftMouseButton) || WasInputKeyJustPressed(EKeys::Gamepad_RightTrigger))
	{
		FScreenshotRequest::RequestScreenshot(false);
	}
}

void AFFPlayerController::Do(const FString& Action)
{
	if (Action == TEXT("photo"))
	{
		SetPhoto(true);
		return;
	}
	UFFLinkSubsystem* Game = Link();
	if (!Game || !Tool)
	{
		return;
	}
	if (Action == TEXT("go_home"))
	{
		Tool->GoHome(*Game);
	}
	else if (Action == TEXT("call_horse"))
	{
		Tool->CallHorse(*Game);
	}
	else if (Action == TEXT("use_skill"))
	{
		Tool->UseSkill(*Game);
	}
}

void AFFPlayerController::PlayerTick(float DeltaTime)
{
	Super::PlayerTick(DeltaTime);
	NotePad();
	if (bInControl && !Held && !bWalking && !bWatching && !bActing
		&& (WasInputKeyJustPressed(FFKeys::Of(TEXT("photo"))) || (Photo && (WasInputKeyJustPressed(EKeys::Escape) || WasInputKeyJustPressed(EKeys::Gamepad_Special_Left)))))
	{
		SetPhoto(Photo == nullptr);
		return;
	}
	if (Photo)
	{
		FlyPhoto(FromKeys(), DeltaTime);
		// An empty wish, or the body would go on as last told.
		Act(FFFWish(), DeltaTime);
		if (UFFLinkSubsystem* Still = Link())
		{
			Still->Advance(DeltaTime);
		}
		return;
	}
	FFFWish Wish;
	if (!bWalking && !bWatching)
	{
		Wish = Held ? *Held : bActing ? FromAct(DeltaTime) : bInControl ? FromKeys() : FFFWish();
		Act(Wish, DeltaTime);
	}
	if (bInControl && !Held && !bWalking && !bWatching && !bActing)
	{
		LookFromBehind();
		// The View button: a tap opens the bag, holding it the list of everything else.
		constexpr double LongPress = 0.35;
		if (WasInputKeyJustPressed(EKeys::Gamepad_Special_Left))
		{
			ViewHeld = 0.0;
		}
		else if (ViewHeld >= 0.0)
		{
			ViewHeld += DeltaTime;
		}
		const bool bViewDown = IsInputKeyDown(EKeys::Gamepad_Special_Left);
		if (ViewHeld >= 0.0 && (ViewHeld >= LongPress || !bViewDown))
		{
			const bool bList = ViewHeld >= LongPress;
			ViewHeld = -1.0;
			OnScreenWanted.Broadcast(bList ? TEXT("pages") : TEXT("bag"));
		}
		// A controller has fewer buttons than there are pages: these have one.
		for (const FFFAction& Action : FFKeys::All())
		{
			const bool bPad = PadPressed(Action.Name)
				|| (FCString::Strcmp(Action.Name, TEXT("menu")) == 0 && WasInputKeyJustPressed(EKeys::Gamepad_Special_Right));
			if (Action.Screen && (WasInputKeyJustPressed(Action.Key) || bPad))
			{
				OnScreenWanted.Broadcast(Action.Screen);
				break;
			}
		}
	}
	else
	{
		ViewHeld = -1.0;
	}
	const bool bTalksNow = bInControl && !bActing && (IsInputKeyDown(FFKeys::Of(TEXT("talk"))) || PadDown(TEXT("talk")));
	if (bTalksNow != bTalks)
	{
		bTalks = bTalksNow;
		OnTalk.Broadcast(bTalks);
	}
	UFFLinkSubsystem* Game = Link();
	if (Game && Tool && bInControl && !Held && !bWalking && !bWatching && !bActing)
	{
		if (WasInputKeyJustPressed(FFKeys::Of(TEXT("go_home"))))
		{
			Tool->GoHome(*Game);
		}
		if (WasInputKeyJustPressed(FFKeys::Of(TEXT("call_horse"))))
		{
			Tool->CallHorse(*Game);
		}
		if (WasInputKeyJustPressed(FFKeys::Of(TEXT("use_skill"))))
		{
			Tool->UseSkill(*Game);
		}
		if (WasInputKeyJustPressed(FFKeys::Of(TEXT("throw_flask"))))
		{
			Tool->Flask(*Game, IsInputKeyDown(EKeys::LeftShift) ? 2 : IsInputKeyDown(EKeys::LeftAlt) ? 1 : 0);
		}
		if (WasInputKeyJustPressed(FFKeys::Of(TEXT("wind_spring"))))
		{
			Tool->GearKey(*Game, IsInputKeyDown(EKeys::LeftShift) ? 1 : 0);
		}
		if (WasInputKeyJustPressed(FFKeys::Of(TEXT("tool_arm"))))
		{
			Tool->GearKey(*Game, IsInputKeyDown(EKeys::LeftShift) ? 3 : 2);
		}
	}
	if (Game)
	{
		Game->Advance(DeltaTime);
		if (Game->Frame())
		{
			FeelBlows(*Game->Frame());
		}
	}
	Cover(Game ? Game->Frame() : nullptr);
	if (bWalking)
	{
		FollowWalk(DeltaTime);
	}
	else if (bWatching)
	{
		if (Game)
		{
			FollowWatch(*Game, DeltaTime);
		}
	}
	else if (Game && Game->Frame())
	{
		FollowBody(*Game, Wish.Fingers, DeltaTime);
	}
}

void AFFPlayerController::LookFromBehind()
{
	const FKey View = FFKeys::Of(TEXT("view"));
	if (WasInputKeyJustPressed(View))
	{
		bViewWheeled = false;
	}
	const int32 Notch = int32(WasInputKeyJustPressed(EKeys::MouseScrollDown)) - int32(WasInputKeyJustPressed(EKeys::MouseScrollUp));
	if (Notch != 0 && IsInputKeyDown(View))
	{
		bViewWheeled = true;
		Looking.bBehind = true;
		Looking.Distance = FMath::Clamp(Looking.Distance + Notch * OneNotch, ZoomNearest, ZoomFarthest);
	}
	if (WasInputKeyJustReleased(View))
	{
		Looking.bBehind = bViewWheeled || !Looking.bBehind;
		Looking.Keep();
	}
	if (WasInputKeyJustPressed(FFKeys::Of(TEXT("shoulder"))))
	{
		Looking.bLeftShoulder = !Looking.bLeftShoulder;
		Looking.Keep();
	}
}

void AFFPlayerController::FollowBehind(UFFLinkSubsystem& Game, const FfPoint& EyePlace, const FVector& Place, double Seconds)
{
	const AFFBody* Body = Cast<AFFBody>(GetPawn());
	if (!Body)
	{
		return;
	}
	// The lens of a clockwork spider is where one looks from, whatever is chosen.
	const FfCamera* Seen = Looking.bBehind && !Game.Frame()->steers
		? Game.Library().camera(Game.Client(), Seconds, FFPlace::Turn(ViewYaw), FMath::DegreesToRadians(ViewPitch), Looking.Distance,
			  Looking.bLeftShoulder ? -Shoulder : Shoulder)
		: nullptr;
	const bool bBehind = Seen && Seen->behind;
	Body->Camera->SetBehind(bBehind ? FFPlace::Vector(Seen->place) - Place : FVector::ZeroVector);
	if (!AimDot && bBehind && GEngine && GEngine->GameViewport)
	{
		AimDot = SNew(SFFAimDot);
		GEngine->GameViewport->AddViewportWidgetContent(AimDot.ToSharedRef());
	}
	if (AimDot)
	{
		// The camera beside the eyes doesn't look along their line: what they aim at is not in the middle.
		FVector2D On;
		const bool bShown = bBehind && bInControl && ProjectWorldLocationToScreen(FFPlace::Vector(Seen->aim), On);
		AimDot->Show(bShown ? TOptional<FVector2D>(On) : TOptional<FVector2D>());
	}
}

void AFFPlayerController::FollowBody(UFFLinkSubsystem& Game, const FFFFingers& Fingers, double Seconds)
{
	const FfEyes* Eyes = Game.Library().eyes(Game.Client(), Seconds, Looking.Camera / 100.0, FFPlace::Turn(ViewYaw));
	if (!Eyes)
	{
		return;
	}
	const FVector Place = FFPlace::Vector(Eyes->place);
	// Leaning to the left is a roll against the clock.
	Kick.Step(Seconds);
	const double Much = Looking.Camera / 100.0;
	PutEyes(Place, FRotator(ViewPitch - FMath::RadiansToDegrees(Eyes->jolt) + Kick.Pitch.At * Much, ViewYaw + Kick.Yaw.At * Much,
		-FMath::RadiansToDegrees(Eyes->tilt) + Kick.Roll.At * Much));
	const FfSword* Own = OwnSword(Game.Frame());
	const bool bDraws = Own && Own->weapon == Bow && Own->doing == FF_WINDS_UP && Own->length > 0.f;
	Drawn = FMath::FInterpTo(Drawn, bDraws ? FMath::Min(double(Own->since / Own->length), 1.0) : 0.0, Seconds, bDraws ? 8.0 : 14.0);
	if (const AFFBody* Body = Cast<AFFBody>(GetPawn()))
	{
		Body->Camera->SetBody(Game.Frame()->me.body);
		Body->Camera->SetFieldOfView(float((Looking.View + Wider * Eyes->haste + Kick.Wide.At * Much) * (1.0 - Narrower * Drawn)));
	}
	FollowBehind(Game, Eyes->place, Place, Seconds);
	if (Tool)
	{
		// Where the player aims, without the sway of the head.
		Tool->Follow(Game, Place, FRotator(ViewPitch, ViewYaw, 0.0).Vector(), Fingers, Seconds, !bInControl && !Held);
	}
}

void AFFPlayerController::FeelBlows(const FfFrame& Frame)
{
	if (!Frame.fights || Frame.me.player < 0)
	{
		return;
	}
	const FfFights& Fights = *Frame.fights;
	const uint32 Me = uint32(Frame.me.player);
	const FfSword* Own = SwordOf(Fights, Me);
	const double Side = Own ? Own->side : 0.0;
	for (const FfBlow& Blow : MakeArrayView(Fights.blows, Fights.blow_count))
	{
		const bool bMine = Blow.by == Me;
		// At home a blow only pushes and takes nothing: it is felt all the same.
		const double Hard = Blow.damage > 0.f ? FMath::Min(Blow.damage / Hardest, 1.0) : 0.35;
		const bool bTouched = Blow.what == FF_TOUCHED;
		const bool bStruck = Blow.what == FF_STRUCK || (bTouched && Blow.part >= 0);
		// The view is kicked when a strike lands on this screen, not once more when the word on it comes. Only that it
		// was a parry is news then.
		if (Blow.felt && Blow.what != FF_PARRIED)
		{
			continue;
		}
		if (bStruck && Blow.who == Me)
		{
			const FfSword* By = SwordOf(Fights, Blow.by);
			const FVector Way = FFPlace::Vector(By ? By->feet : Blow.at) - FFPlace::Vector(Frame.me.feet);
			Kick.Struck(FMath::RadiansToDegrees(FMath::Atan2(Way.Y, Way.X)) - ViewYaw, Hard);
		}
		else if (bStruck && bMine)
		{
			Kick.Landed(Side, Hard);
		}
		else if (Blow.what == FF_BLOCKED_BLOW || Blow.what == FF_PARRIED || bTouched)
		{
			const bool bParry = Blow.what == FF_PARRIED;
			if (Blow.who == Me)
			{
				Kick.Held(bParry);
			}
			else if (bMine)
			{
				Kick.Stopped(Side, bParry);
			}
		}
		else if (Blow.what == FF_CLASHED && bMine)
		{
			Kick.Stopped(Side, false);
		}
	}
}

void AFFPlayerController::FollowWatch(const UFFLinkSubsystem& Game, double Seconds)
{
	FVector Eyes;
	FRotator Way;
	if (Watch.At(Game, WatchTime, Eyes, Way))
	{
		PutEyes(Eyes, Way);
		WatchTime += WatchFor <= 0.f || IsLoaded() ? Seconds : 0.0;
	}
	if (WatchFor > 0.f && WatchTime >= WatchFor / 2 && NextPicture == 0)
	{
		TakePicture();
	}
	if (WatchFor > 0.f && WatchTime >= WatchFor)
	{
		UKismetSystemLibrary::QuitGame(this, this, EQuitPreference::Quit, false);
	}
}

void AFFPlayerController::PutEyes(const FVector& Place, const FRotator& Way)
{
	SetControlRotation(Way);
	// Third person is set again by whoever follows the body.
	if (const AFFBody* Own = Cast<AFFBody>(GetPawn()))
	{
		Own->Camera->SetBehind(FVector::ZeroVector);
	}
	if (AimDot)
	{
		AimDot->Show({});
	}
	if (APawn* Body = GetPawn())
	{
		Body->SetActorLocationAndRotation(Place, Way);
	}
}

void AFFPlayerController::Cover(const FfFrame* Frame)
{
	const double Now = FPlatformTime::Seconds();
	if (Frame && (!Land || *Land != Frame->land))
	{
		Land = Frame->land;
		DarkSince = Now;
		// Not at once: the land needs a moment to ask for its parts.
		NextLook = Now + LooksFirst;
	}
	if (!PlayerCameraManager || DarkSince <= 0.0)
	{
		return;
	}
	// Whoever films with a camera of its own waits by itself.
	const bool bOwnCamera = bWalking || GetViewTarget() != GetPawn();
	bool bThere = bOwnCamera || Now - DarkSince > DarkAtMost;
	if (!bThere && Frame && Now >= NextLook)
	{
		NextLook = Now + LookAgain;
		bThere = FFReady::Missing(GetWorld()) == 0;
	}
	if (bThere)
	{
		DarkSince = 0.0;
		PlayerCameraManager->StartCameraFade(1.f, 0.f, bOwnCamera ? 0.f : GetsLight, Dark);
	}
	else
	{
		PlayerCameraManager->SetManualCameraFade(1.f, Dark, false);
	}
}

bool AFFPlayerController::IsLoaded()
{
	if (!bLoaded)
	{
		const double Now = FPlatformTime::Seconds();
		Waiting = Waiting > 0.0 ? Waiting : Now;
		// A moment at least, so that everything has been seen once.
		bLoaded = Now - Waiting > 2.0 && (FFReady::Missing(GetWorld()) == 0 || Now - Waiting > Patience);
		return false;
	}
	return true;
}

FFFWish AFFPlayerController::FromAct(double Seconds)
{
	const UFFLinkSubsystem* Game = Link();
	const FfFrame* Frame = Game ? Game->Frame() : nullptr;
	if (!Frame || Frame->state != FF_PLAYING || !IsLoaded())
	{
		// Real seconds, as a film counts only its pictures. A world that never comes must not keep the computer busy.
		if (FPlatformTime::Seconds() - GStartTime > 900.0)
		{
			UE_LOG(LogFFLink, Error, TEXT("No game to play in after a quarter of an hour."));
			UKismetSystemLibrary::QuitGame(this, this, EQuitPreference::Quit, false);
		}
		return {};
	}
	if (ActTime >= 5.0 * NextPicture + 1.0)
	{
		// What a film alone can't tell: where the player is, whether a weapon is out and who else has one out.
		const bool bOut = Frame->fights && Frame->fights->armed;
		UE_LOG(LogFFLink, Display, TEXT("act: %.0f s, feet %.1f %.1f %.1f, weapon out %d, swords %d"), ActTime, Frame->me.feet.x,
			Frame->me.feet.y, Frame->me.feet.z, int32(bOut), Frame->fights ? int32(Frame->fights->sword_count) : 0);
		TakePicture();
	}
	if (ActTime >= Script.Seconds)
	{
		UKismetSystemLibrary::QuitGame(this, this, EQuitPreference::Quit, false);
		return {};
	}
	const double From = ActTime;
	ActTime += Seconds;
	FFFWish Wish = Script.Between(From, ActTime);
	if (const FString* Screen = Script.Screen(From, ActTime))
	{
		OnScreenWanted.Broadcast(**Screen);
	}
	if (Script.ToTree(From))
	{
		GoToTree(*Game, *Frame, Seconds, Wish);
	}
	if (const FVector2D* To = Script.WalkTo(From))
	{
		const FfPoint& Feet = Frame->me.feet;
		if (!ActFrom)
		{
			ActFrom = FVector2D(Feet.x, Feet.z);
		}
		const double East = ActFrom->X + To->X - Feet.x, North = ActFrom->Y + To->Y - Feet.z;
		if (East * East + North * North > 0.25)
		{
			const double Off = FRotator::NormalizeAxis(FMath::RadiansToDegrees(FMath::Atan2(East, North)) - ViewYaw), Most = FaceSpeed * Seconds;
			Wish.TurnRight += FMath::Clamp(Off, -Most, Most);
			Wish.Forward = FMath::Abs(Off) < 30.0 ? 1.0 : 0.0;
		}
	}
	if (Script.ToBeast(From))
	{
		GoToBeast(*Frame, Seconds, Wish);
	}
	const FfSword* Own = OwnSword(Frame);
	if (!Own || !Script.Faces(From))
	{
		return Wish;
	}
	const FfSword* Nearest = nullptr;
	double Best = FaceWithin;
	for (const FfSword& Other : MakeArrayView(Frame->fights->swords, Frame->fights->sword_count))
	{
		const double Away = FMath::Sqrt(FMath::Square(Other.feet.x - Own->feet.x) + FMath::Square(Other.feet.z - Own->feet.z));
		if (Other.team != Own->team && Away < Best)
		{
			Best = Away;
			Nearest = &Other;
		}
	}
	if (Nearest)
	{
		// So slow that the hand takes it for looking, not for a flick.
		const double Most = FaceSpeed * Seconds;
		const double Yaw = FMath::RadiansToDegrees(FMath::Atan2(Nearest->feet.x - Own->feet.x, Nearest->feet.z - Own->feet.z));
		Wish.TurnRight += FMath::Clamp(FRotator::NormalizeAxis(Yaw - ViewYaw), -Most, Most);
	}
	return Wish;
}

void AFFPlayerController::GoToTree(const UFFLinkSubsystem& Game, const FfFrame& Frame, double Seconds, FFFWish& Wish)
{
	const FfPoint& Feet = Frame.me.feet;
	if (!Tree)
	{
		const FfLand* Ground = Game.Library().land(Game.Client());
		if (!Ground)
		{
			return;
		}
		double Best = TNumericLimits<double>::Max();
		const int32 Column = FMath::FloorToInt32((Feet.x - Ground->corner) / FF_TILE), Row = FMath::FloorToInt32((Feet.z - Ground->corner) / FF_TILE);
		for (int32 X = FMath::Max(Column - 1, 0); X <= FMath::Min(Column + 1, int32(Ground->tiles) - 1); ++X)
		{
			for (int32 Y = FMath::Max(Row - 1, 0); Y <= FMath::Min(Row + 1, int32(Ground->tiles) - 1); ++Y)
			{
				const FfTile* Tile = Game.Library().tile(Game.Client(), uint32(X), uint32(Y));
				for (size_t i = 0; Tile && i < Tile->thing_count; ++i)
				{
					const FfThing& Thing = Tile->things[i];
					const FfThingKind& Kind = Ground->thing_kinds[Thing.kind];
					const FString Name = UTF8_TO_TCHAR(Kind.id);
					const double Away = FMath::Square(Thing.x - Feet.x) + FMath::Square(Thing.z - Feet.z);
					if (Away < Best && (Name == TEXT("oak") || Name == TEXT("birch") || Name == TEXT("pine")))
					{
						Best = Away;
						Tree = FVector(Thing.x, Thing.y, Thing.z);
						TreeWide = Kind.half_width * Thing.scale;
					}
				}
			}
		}
		if (!Tree)
		{
			return;
		}
		UE_LOG(LogFFLink, Display, TEXT("The nearest tree is %.1f m away."), FMath::Sqrt(Best));
	}
	const double East = Tree->X - Feet.x, North = Tree->Z - Feet.z, Away = FMath::Sqrt(East * East + North * North);
	const double Up = FMath::RadiansToDegrees(FMath::Atan2(Tree->Y + TreeLook - Feet.y - EyesUp / 100.0, Away));
	const double Off = FRotator::NormalizeAxis(FMath::RadiansToDegrees(FMath::Atan2(East, North)) - ViewYaw), Most = FaceSpeed * Seconds;
	Wish.TurnRight += FMath::Clamp(Off, -Most, Most);
	Wish.TurnUp += FMath::Clamp(Up - ViewPitch, -Most, Most);
	Wish.Forward = FMath::Abs(Off) < 30.0 && Away > TreeWide + TreeWithin ? 1.0 : 0.0;
}

/// The animals move, so the nearest one is looked for anew each time. So near it comes into the middle of the picture, and no nearer.
void AFFPlayerController::GoToBeast(const FfFrame& Frame, double Seconds, FFFWish& Wish)
{
	const FfPoint& Feet = Frame.me.feet;
	const FfAnimal* Nearest = nullptr;
	double Best = TNumericLimits<double>::Max();
	for (const FfAnimal& One : MakeArrayView(Frame.animals, Frame.animal_count))
	{
		const double Away = FMath::Square(One.feet.x - Feet.x) + FMath::Square(One.feet.z - Feet.z);
		if (Away < Best)
		{
			Best = Away;
			Nearest = &One;
		}
	}
	if (!Nearest)
	{
		return;
	}
	const double East = Nearest->feet.x - Feet.x, North = Nearest->feet.z - Feet.z, Away = FMath::Sqrt(Best);
	const double Up = FMath::RadiansToDegrees(FMath::Atan2(Nearest->feet.y + 0.6 - Feet.y - EyesUp / 100.0, Away));
	const double Off = FRotator::NormalizeAxis(FMath::RadiansToDegrees(FMath::Atan2(East, North)) - ViewYaw), Most = FaceSpeed * Seconds;
	Wish.TurnRight += FMath::Clamp(Off, -Most, Most);
	Wish.TurnUp += FMath::Clamp(Up - ViewPitch, -Most, Most);
	Wish.Forward = FMath::Abs(Off) < 30.0 && Away > 7.0 ? 1.0 : 0.0;
	// A rock or a trunk in the way: who has not come a metre in a second jumps and steps round, the other side each time.
	if (ActTime - BeastLooked >= 1.0)
	{
		const FVector2D Here(Feet.x, Feet.z);
		if (Wish.Forward > 0.0 && ActTime - BeastLooked < 1.5 && FVector2D::Distance(Here, BeastFrom) < 1.0)
		{
			BeastRound = ActTime + 1.2;
			BeastSide = -BeastSide;
		}
		BeastFrom = Here;
		BeastLooked = ActTime;
	}
	if (ActTime < BeastRound)
	{
		Wish.Right = BeastSide;
		Wish.bJump = true;
	}
}

void AFFPlayerController::TakePicture()
{
	if (!Pictures.IsEmpty())
	{
		const FString File = Pictures / FString::Printf(TEXT("screens_%02d.png"), NextPicture);
		FScreenshotRequest::RequestScreenshot(FPaths::ConvertRelativePathToFull(File), true, false);
	}
	++NextPicture;
}

void AFFPlayerController::FollowWalk(double DeltaTime)
{
	FVector Feet, EyesOn;
	Walk.At(WalkTime, Feet, EyesOn);
	const FVector Eyes = Feet + FVector(0.0, 0.0, EyesUp);
	PutEyes(Eyes, (EyesOn - Eyes).Rotation());
	if (!IsLoaded())
	{
		return;
	}
	if (!Pictures.IsEmpty() && Walk.Pictures.IsValidIndex(NextPicture) && WalkTime >= Walk.Pictures[NextPicture])
	{
		const FString File = Pictures / FString::Printf(TEXT("%04.1f.png"), Walk.Pictures[NextPicture]);
		FScreenshotRequest::RequestScreenshot(FPaths::ConvertRelativePathToFull(File), true, false);
		++NextPicture;
	}
	if (WalkTime >= Walk.Seconds)
	{
		UKismetSystemLibrary::QuitGame(this, this, EQuitPreference::Quit, false);
	}
	WalkTime += DeltaTime;
}
