#include "FFGameMode.h"

#include "Engine/GameInstance.h"
#include "Engine/World.h"
#include "FFBody.h"
#include "FFKeys.h"
#include "FFLinkSubsystem.h"
#include "FFMenus.h"
#include "FFPlayerController.h"
#include "FFSound.h"
#include "Kismet/KismetSystemLibrary.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

AFFGameMode::AFFGameMode()
{
	DefaultPawnClass = AFFBody::StaticClass();
	PlayerControllerClass = AFFPlayerController::StaticClass();
}

void AFFGameMode::InitGame(const FString& MapName, const FString& Options, FString& ErrorMessage)
{
	Super::InitGame(MapName, Options, ErrorMessage);
	if (UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>())
	{
		Link->Begin();
	}
}

void AFFGameMode::StartPlay()
{
	FString Folder;
	const bool bStage = FParse::Value(FCommandLine::Get(), TEXT("FFStage="), Folder)
		|| FParse::Param(FCommandLine::Get(), TEXT("FFBare"));
	for (const FSoftClassPath& Part : bStage ? StageParts : Parts)
	{
		if (UClass* Class = Part.TryLoadClass<AActor>())
		{
			GetWorld()->SpawnActor<AActor>(Class);
		}
		else
		{
			UE_LOG(LogTemp, Error, TEXT("No such part: %s"), *Part.ToString());
		}
	}
	Super::StartPlay();
	AFFMenus* Menus = AFFMenus::Of(GetWorld());
	AFFPlayerController* Player = Cast<AFFPlayerController>(GetWorld()->GetFirstPlayerController());
	if (Menus && Player)
	{
		Connect(*Menus, *Player);
	}
	if (AFFSound* Sound = AFFSound::Of(GetWorld()); Sound && Menus)
	{
		// Also the opening and closing of screens: each has a sound of its own.
		Menus->OnSound.AddWeakLambda(Sound, [Sound](const FString& Name) { Sound->Play(TCHAR_TO_ANSI(*Name)); });
		// Looked up anew with each opening: a headset may have been plugged in.
		Menus->OnOpen.AddWeakLambda(Sound, [Sound](bool bOpen)
		{
			if (bOpen)
			{
				Sound->ListDevices();
			}
		});
		Sound->OnDevices.AddWeakLambda(Menus, [Menus](const TArray<FString>& Microphones, const TArray<FString>& Speakers) { Menus->SetSoundDevices(Microphones, Speakers); });
		Sound->ListDevices();
		if (Player)
		{
			Player->OnTalk.AddWeakLambda(Sound, [Sound](bool bNow) { Sound->Talk(bNow); });
		}
	}
}

void AFFGameMode::Connect(AFFMenus& Menus, AFFPlayerController& Player)
{
	// While a screen is open the mouse is its own, and the body stands still.
	Menus.OnOpen.AddWeakLambda(&Player, [&Player](bool bOpen) { Player.SetInControl(!bOpen); });
	Player.OnScreenWanted.AddWeakLambda(&Menus, [&Menus](const TCHAR* Screen)
	{
		if (*Screen)
		{
			Menus.Show(Screen);
		}
		else
		{
			Menus.Hide();
		}
	});
	Player.OnPhoto.AddWeakLambda(&Menus, [&Menus](bool bOn) { Menus.SetHidden(bOn); });

	Menus.OnAct.AddWeakLambda(&Player, [&Player](const FString& Action) { Player.Do(Action); });
	Menus.OnHold.AddWeakLambda(&Player, [&Player](const FString& Kind, const FString& Id) { Player.Take(Kind, Id); });
	if (AFFHands* Hands = Player.Hands())
	{
		const auto Show = [&Menus](const FFFHandsShown& Now)
		{
			FFFMenusPlay Play;
			Play.Slots = Now.Slots;
			Play.Held = Now.Held;
			Play.Hint = Now.Hint;
			Play.bHintIsBad = Now.bHintIsBad;
			Play.TakingAway = Now.TakingAway;
			Menus.SetPlay(Play);
		};
		Hands->OnShown.AddWeakLambda(&Menus, Show);
		Hands->OnUse.AddWeakLambda(&Menus, [&Menus](const TCHAR* Screen, uint32 Entity) { Menus.Show(Screen, Entity); });
		Menus.OnSlot.AddWeakLambda(Hands, [Hands](int32 Slot, const FString& Kind, const FString& Id) { Hands->Lay(Slot, Kind, Id); });
		Show(Hands->Shown());
	}

	const auto ShowSettings = [&Menus, &Player]
	{
		const FFFLooking& Looking = Player.HowLooking();
		FFFMenusSettings Settings;
		Settings.View = Looking.View;
		Settings.Mouse = Looking.Mouse;
		Settings.Camera = Looking.Camera;
		Settings.UpsideDown = Looking.bUpsideDown;
		Settings.Keys = FFKeys::Labels();
		for (const FFFAction& Action : FFKeys::All())
		{
			Settings.Changeable.Add(Action.Name, Action.Key);
		}
		Settings.Taken = FFKeys::Fixed();
		Settings.Pad = FFKeys::PadText();
		Menus.SetSettings(Settings);
	};
	ShowSettings();
	Menus.OnKeys.AddWeakLambda(&Player, [ShowSettings](const FFFChangedKeys& Changed)
	{
		FFKeys::Change(Changed);
		ShowSettings();
	});
	Menus.OnPad.AddWeakLambda(&Player, [ShowSettings](const TMap<FString, FString>& Changed)
	{
		FFKeys::ChangePad(Changed);
		ShowSettings();
	});
	Menus.OnUsualKeys.AddWeakLambda(&Player, [ShowSettings]
	{
		FFKeys::Reset();
		ShowSettings();
	});
	Menus.OnSettings.AddWeakLambda(&Player, [&Player](const FFFMenusSettings& New)
	{
		FFFLooking Now = Player.HowLooking();
		Now.View = New.View.Get(Now.View);
		Now.Mouse = New.Mouse.Get(Now.Mouse);
		Now.Camera = New.Camera.Get(Now.Camera);
		Now.bUpsideDown = New.UpsideDown.Get(Now.bUpsideDown);
		Player.SetLooking(Now);
	});
	const auto Quit = [&Player] { UKismetSystemLibrary::QuitGame(&Player, &Player, EQuitPreference::Quit, false); };
	Menus.OnLeave.AddWeakLambda(&Player, Quit);
	UFFLinkSubsystem* Link = Player.GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	Menus.OnHome.AddWeakLambda(Link, [Link] { Link->Enter(FFFWayIn::Menu()); });
	if (Link->IsMenu())
	{
		Menus.Show(TEXT("start"));
	}
}
