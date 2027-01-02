#include "FFMenus.h"

#include "Algo/Find.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "Framework/Application/SlateApplication.h"
#include "Blueprint/WidgetBlueprintLibrary.h"
#include "Dom/JsonObject.h"
#include "GenericPlatform/GenericApplication.h"
#include "HAL/IConsoleManager.h"
#include "HAL/PlatformApplicationMisc.h"
#include "Misc/ConfigCacheIni.h"
#include "Engine/GameInstance.h"
#include "GameFramework/GameUserSettings.h"
#include "FFLinkSubsystem.h"
#include "FFMenusLibrary.h"
#include "Misc/App.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Modules/ModuleManager.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Serialization/JsonWriter.h"
#include "UnrealClient.h"
#include "SFFMenus.h"
#include "Algo/Find.h"

IMPLEMENT_MODULE(FDefaultModuleImpl, FFMenus)

namespace
{
	const TCHAR* const Kept = TEXT("FactoryFighter.Menus");

	/// What this module keeps itself and the console variable that carries it out: the number times Scale.
	struct FOwn
	{
		const TCHAR* Name;
		double Low;
		double High;
		const TCHAR* Variable;
		double Usual = 100.0;
		double Scale = 0.01;
		/// Shown as a box with a tick.
		bool bOnOff = false;
		/// On the graphics page, where one button brings all of these back.
		bool bPicture = false;
		/// About the screen itself; runs without a person say that on their own.
		bool bScreen = false;
	};
	constexpr FOwn Owns[] = {
		{TEXT("sound"), 0.0, 100.0, TEXT("ff.Volume")},
		{TEXT("machines"), 0.0, 100.0, TEXT("ff.VolumeMachines")},
		{TEXT("people"), 0.0, 100.0, TEXT("ff.VolumePeople")},
		{TEXT("around"), 0.0, 100.0, TEXT("ff.VolumeAround")},
		{TEXT("interface"), 0.0, 100.0, TEXT("ff.VolumeInterface")},
		{TEXT("music"), 0.0, 100.0, TEXT("ff.VolumeMusic")},
		{TEXT("voices"), 0.0, 100.0, TEXT("ff.VolumeVoices")},
		{TEXT("voice_others"), 0.0, 1.0, TEXT("ff.VoiceOthers"), 0.0, 1.0, true},
		// Tips of the first minutes that were put away.
		{TEXT("tip_make"), 0.0, 1.0, nullptr},
		{TEXT("tip_shape"), 0.0, 1.0, nullptr},
		// The library draws all menus in this size.
		{TEXT("text"), 80.0, 115.0, nullptr},
		// -1 leaves the picture as the game came.
		{TEXT("quality"), -1.0, 2.0, TEXT("ff.Quality"), -1.0, 1.0, false, true},
		// These -1 mean the same level as the whole quality.
		{TEXT("shadows"), -1.0, 2.0, TEXT("ff.Quality.shadows"), -1.0, 1.0, false, true},
		{TEXT("light"), -1.0, 2.0, TEXT("ff.Quality.light"), -1.0, 1.0, false, true},
		{TEXT("reflections"), -1.0, 2.0, TEXT("ff.Quality.reflections"), -1.0, 1.0, false, true},
		{TEXT("textures"), -1.0, 2.0, TEXT("ff.Quality.textures"), -1.0, 1.0, false, true},
		{TEXT("effects"), -1.0, 2.0, TEXT("ff.Quality.effects"), -1.0, 1.0, false, true},
		{TEXT("plants"), -1.0, 2.0, TEXT("ff.Quality.plants"), -1.0, 1.0, false, true},
		{TEXT("distance"), -1.0, 2.0, TEXT("ff.Quality.distance"), -1.0, 1.0, false, true},
		{TEXT("edges"), -1.0, 2.0, TEXT("ff.Quality.edges"), -1.0, 1.0, false, true},
		{TEXT("drawn"), 0.0, 100.0, TEXT("ff.Drawn"), 0.0, 1.0, false, true},
		{TEXT("ease"), 0.0, 1.0, TEXT("ff.Adapt"), 1.0, 1.0, true, true},
		{TEXT("vsync"), 0.0, 1.0, TEXT("r.VSync"), 1.0, 1.0, true, true, true},
		{TEXT("cap"), 0.0, 240.0, TEXT("t.MaxFPS"), 0.0, 1.0, false, true, true},
		{TEXT("brightness"), 50.0, 150.0, TEXT("ff.Brightness"), 100.0, 0.01, false, true},
		// Off, then weak green, red and blue.
		{TEXT("colour_blind"), 0.0, 3.0, TEXT("ff.ColourBlind"), 0.0, 1.0, false, true},
		// The library shows them itself.
		{TEXT("subtitles"), 0.0, 1.0, nullptr, 0.0, 1.0},
		{TEXT("hide_names"), 0.0, 1.0, nullptr, 0.0, 1.0},
		// The library counts and shows it.
		{TEXT("counter"), 0.0, 1.0, nullptr, 0.0, 1.0, true, true},
	};

	/// What this module keeps itself that is a word: a sound device and the console variable that carries it out.
	struct FDevice
	{
		const TCHAR* Name;
		const TCHAR* Variable;
	};
	constexpr FDevice SoundDevices[] = {{TEXT("microphone"), TEXT("ff.Microphone")}, {TEXT("speaker"), TEXT("ff.Speaker")}};
	const TCHAR* const MicTest = TEXT("ff.MicTest");

	void Choose(const TCHAR* Variable, const FString& Name)
	{
		if (IConsoleVariable* Found = IConsoleManager::Get().FindConsoleVariable(Variable))
		{
			Found->Set(*Name, ECVF_SetByGameSetting);
		}
	}

	/// The words of a list for the settings page: first nothing, which stands for the usual device.
	TArray<TSharedPtr<FJsonValue>> DeviceWords(const TArray<FString>& There, const FString& Chosen)
	{
		TArray<FString> All = {FString()};
		All.Append(There);
		// One that was unplugged still stands there.
		All.AddUnique(Chosen);
		TArray<TSharedPtr<FJsonValue>> Words;
		for (const FString& One : All)
		{
			Words.Add(MakeShared<FJsonValueString>(One));
		}
		return Words;
	}

	bool IsPlayed()
	{
		return !GIsEditor && !FApp::IsUnattended() && !FApp::IsBenchmarking();
	}

	FString SizeText(const FIntPoint& Size)
	{
		return FString::Printf(TEXT("%d x %d"), Size.X, Size.Y);
	}

	bool ReadSize(const FString& From, FIntPoint& Size)
	{
		FString Wide, High;
		if (!From.Split(TEXT(" x "), &Wide, &High))
		{
			return false;
		}
		Size = FIntPoint(FCString::Atoi(*Wide), FCString::Atoi(*High));
		return Size.X >= 640 && Size.Y >= 360 && Size.X <= 16384 && Size.Y <= 16384;
	}

	/// The size that the player chose for the window, or else the one it has. In real pixels, also on a Retina screen.
	FIntPoint WindowSize()
	{
		FString Text;
		FIntPoint Size;
		if (GConfig->GetString(Kept, TEXT("window"), Text, GGameUserSettingsIni) && ReadSize(Text, Size))
		{
			return Size;
		}
		const FViewport* Shown = GEngine && GEngine->GameViewport ? GEngine->GameViewport->Viewport : nullptr;
		return Shown ? Shown->GetSizeXY() : FIntPoint(1600, 900);
	}

	/// The sizes a window can have on this screen, the present one among them.
	TArray<TSharedPtr<FJsonValue>> WindowSizes(const FIntPoint& Now)
	{
		FDisplayMetrics Screen;
		FDisplayMetrics::RebuildDisplayMetrics(Screen);
		TArray<FIntPoint> Sizes = {{1280, 720}, {1280, 800}, {1600, 900}, {1920, 1080}, {1920, 1200}, {2560, 1440}, {2560, 1600}, {2880, 1620}, {3200, 1800}, {3440, 1440}, {3840, 2160}};
		Sizes.RemoveAll([&Screen](const FIntPoint& One) { return One.X > Screen.PrimaryDisplayWidth || One.Y > Screen.PrimaryDisplayHeight; });
		Sizes.AddUnique(Now);
		Sizes.Sort([](const FIntPoint& A, const FIntPoint& B) { return A.X != B.X ? A.X < B.X : A.Y < B.Y; });
		TArray<TSharedPtr<FJsonValue>> Texts;
		for (const FIntPoint& One : Sizes)
		{
			Texts.Add(MakeShared<FJsonValueString>(SizeText(One)));
		}
		return Texts;
	}

	/// The settings file of a new player says full screen whatever the game was started with, so the window itself is asked.
	bool IsFullScreen()
	{
		bool bFull = false;
		if (!GConfig->GetBool(Kept, TEXT("fullscreen"), bFull, GGameUserSettingsIni))
		{
			const FViewport* Shown = GEngine && GEngine->GameViewport ? GEngine->GameViewport->Viewport : nullptr;
			bFull = Shown && Shown->IsFullscreen();
		}
		return bFull;
	}

	void SetScreen(bool bFull)
	{
		if (UGameUserSettings* Screen = UGameUserSettings::GetGameUserSettings())
		{
			Screen->SetScreenResolution(bFull ? Screen->GetDesktopResolution() : WindowSize());
			Screen->SetFullscreenMode(bFull ? EWindowMode::WindowedFullscreen : EWindowMode::Windowed);
			Screen->ApplyResolutionSettings(false);
			Screen->SaveSettings();
		}
	}

	/// Whoever starts the game names a window; what the player chose the last time stands above that. Once, not in every world.
	void RestoreScreen()
	{
		static bool bDone = false;
		if (bDone || !IsPlayed())
		{
			return;
		}
		bDone = true;
		bool bFull = false;
		FString Size;
		GConfig->GetBool(Kept, TEXT("fullscreen"), bFull, GGameUserSettingsIni);
		if (bFull || GConfig->GetString(Kept, TEXT("window"), Size, GGameUserSettingsIni))
		{
			SetScreen(bFull);
		}
	}

	/// So many pictures a second are enough for a window that nobody is looking at.
	constexpr float BehindFps = 30.f;

	/// Holds the frame rate down while another program is in front, and gives the player's own limit back. Keys and
	/// buttons that are held the engine lets go by itself.
	void InFront(bool bInFront)
	{
		static bool bHeld = false;
		static float Before = 0.f;
		IConsoleVariable* const Cap = IConsoleManager::Get().FindConsoleVariable(TEXT("t.MaxFPS"));
		if (!Cap)
		{
			return;
		}
		if (bInFront && bHeld)
		{
			Cap->Set(Before, ECVF_SetByGameSetting);
			bHeld = false;
		}
		else if (!bInFront && (Cap->GetFloat() <= 0.f || Cap->GetFloat() > BehindFps))
		{
			Before = Cap->GetFloat();
			Cap->Set(BehindFps, ECVF_SetByGameSetting);
			bHeld = true;
		}
	}

	void WatchTheWindow()
	{
		static bool bDone = false;
		if (bDone || !IsPlayed() || !FSlateApplication::IsInitialized())
		{
			return;
		}
		bDone = true;
		FSlateApplication::Get().OnApplicationActivationStateChanged().AddStatic(&InFront);
	}

	TAutoConsoleVariable<float> Brightness(TEXT("ff.Brightness"), 1.0f, TEXT("How bright the picture is; 1 is as made."));
	TAutoConsoleVariable<int32> ColourBlind(TEXT("ff.ColourBlind"), 0, TEXT("Shifts colours: 0 off, 1 green, 2 red, 3 blue."));

	void Brighten(IConsoleVariable* Variable)
	{
		if (GEngine)
		{
			GEngine->DisplayGamma = 2.2f * FMath::Clamp(Variable->GetFloat(), 0.5f, 1.5f);
		}
	}

	void Recolour(IConsoleVariable* Variable)
	{
		const EColorVisionDeficiency Types[] = {EColorVisionDeficiency::NormalVision, EColorVisionDeficiency::Deuteranope,
			EColorVisionDeficiency::Protanope, EColorVisionDeficiency::Tritanope};
		const int32 Which = FMath::Clamp(Variable->GetInt(), 0, 3);
		UWidgetBlueprintLibrary::SetColorVisionDeficiencyType(Types[Which], 1.0f, Which != 0, false);
	}

	void CarryOut(const FOwn& One, double Number)
	{
		if (One.bScreen && !IsPlayed())
		{
			return;
		}
		if (IConsoleVariable* Variable = One.Variable ? IConsoleManager::Get().FindConsoleVariable(One.Variable) : nullptr)
		{
			// What somebody typed on the console or passed on the command line stays.
			if (One.Scale == 1.0)
			{
				Variable->Set(FMath::RoundToInt32(Number), ECVF_SetByGameSetting);
			}
			else
			{
				Variable->Set(float(Number * One.Scale), ECVF_SetByGameSetting);
			}
		}
	}
}

AFFMenus::AFFMenus()
{
	PrimaryActorTick.bCanEverTick = false;
}

AFFMenus* AFFMenus::Of(const UWorld* World)
{
	const TActorIterator<AFFMenus> Found(World);
	return Found ? *Found : nullptr;
}

void AFFMenus::BeginPlay()
{
	Super::BeginPlay();
	UGameViewportClient* Window = GetWorld()->GetGameViewport();
	const TCHAR* Options = FCommandLine::Get();
	FString Root;
	if (!FParse::Value(Options, TEXT("FFMenusSample="), Root) && FParse::Param(Options, TEXT("FFMenusSample")))
	{
		Root = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT(".."));
	}
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	FfClient* Game = Link ? Link->Client() : nullptr;
	if (!Window || (Root.IsEmpty() && !Game))
	{
		return;
	}

	const TSharedRef<FFFMenusLibrary> Loaded = MakeShared<FFFMenusLibrary>();
	const FString Wrong = Loaded->Load();
	if (!Wrong.IsEmpty())
	{
		UE_LOG(LogFFMenus, Error, TEXT("%s"), *Wrong);
		return;
	}
	// The running game is closed after all actors are gone, so it outlives the menus.
	// In front of the main menu there is nobody in a game yet, so its menus are those of the start.
	FfStart* Start = Link && Link->IsMenu() ? Link->Starting() : nullptr;
	FfmMenus* Menus = !Root.IsEmpty() ? Loaded->open_sample(FFM_VERSION, TCHAR_TO_UTF8(*Root))
		: Start                       ? Loaded->open_start(FFM_VERSION, Start)
									  : Loaded->open_game(FFM_VERSION, Game);
	if (!Menus)
	{
		UE_LOG(LogFFMenus, Error, TEXT("The menus don't start with %s"), Root.IsEmpty() ? TEXT("the running game") : *Root);
		return;
	}
	Library = Loaded;
	Widget = SNew(SFFMenus, Loaded, Menus);
	Widget->OnOpen = [this](bool bOpen) { OnOpen.Broadcast(bOpen); };
	Widget->OnHold = [this](const FString& Kind, const FString& Id) { OnHold.Broadcast(Kind, Id); };
	Widget->OnNews = [this](const FString& News) { Hear(News); };
	Window->AddViewportWidgetContent(Widget.ToSharedRef(), 10);
	// Alt+F4 and the window's close button ask as "leave" does; a second one closes.
	if (IsPlayed())
	{
		Window->OnWindowCloseRequested().BindWeakLambda(this, [this]() { return !Show(TEXT("quit"), 0); });
	}

	Brightness->SetOnChangedCallback(FConsoleVariableDelegate::CreateStatic(&Brighten));
	ColourBlind->SetOnChangedCallback(FConsoleVariableDelegate::CreateStatic(&Recolour));
	for (const FOwn& One : Owns)
	{
		// What nothing carries out isn't offered.
		if (One.Variable && !IConsoleManager::Get().FindConsoleVariable(One.Variable))
		{
			continue;
		}
		double Number = One.Usual;
		GConfig->GetDouble(Kept, One.Name, Number, GGameUserSettingsIni);
		// The file can hold anything.
		Number = FMath::Clamp(Number, One.Low, One.High);
		Own.Add(One.Name, Number);
		CarryOut(One, Number);
	}
	for (const FDevice& One : SoundDevices)
	{
		if (IConsoleManager::Get().FindConsoleVariable(One.Variable))
		{
			FString Name;
			GConfig->GetString(Kept, One.Name, Name, GGameUserSettingsIni);
			Devices.Add(One.Name, Name);
			Choose(One.Variable, Name);
		}
	}
	RestoreScreen();
	WatchTheWindow();
	// The settings give the player's limit back also while the window is behind another.
	if (IsPlayed() && FSlateApplication::IsInitialized() && !FSlateApplication::Get().IsActive())
	{
		InFront(false);
	}
	SetSettings(Settings);

	FString Screen;
	if (FParse::Value(Options, TEXT("FFMenusShow="), Screen))
	{
		FString Name = Screen, About;
		Screen.Split(TEXT(":"), &Name, &About);
		if (!Show(Name, FCString::Strtoui64(*About, nullptr, 10)))
		{
			UE_LOG(LogFFMenus, Error, TEXT("There is no screen %s"), *Screen);
		}
	}
}

void AFFMenus::EndPlay(const EEndPlayReason::Type Why)
{
	Choose(MicTest, TEXT("0"));
	if (Widget)
	{
		Widget->OnOpen = nullptr;
		Widget->OnHold = nullptr;
		Widget->OnNews = nullptr;
		if (UGameViewportClient* Window = GetWorld()->GetGameViewport())
		{
			Window->OnWindowCloseRequested().Unbind();
			Window->RemoveViewportWidgetContent(Widget.ToSharedRef());
		}
		Widget.Reset();
		Library.Reset();
	}
	Super::EndPlay(Why);
}

bool AFFMenus::Show(const FString& Screen, uint64 About)
{
	return Widget && Library->show(Widget->Menus(), TCHAR_TO_UTF8(*Screen), About) != 0;
}

void AFFMenus::Hide()
{
	if (Widget)
	{
		Library->hide(Widget->Menus());
	}
}

bool AFFMenus::IsOpen() const
{
	return Widget && Widget->IsOpen();
}

void AFFMenus::SetHidden(bool bHide)
{
	if (Widget)
	{
		Widget->SetVisibility(bHide ? EVisibility::Hidden : EVisibility::Visible);
	}
}

void AFFMenus::Refuse(const FString& Why)
{
	if (Widget)
	{
		Library->refuse(Widget->Menus(), TCHAR_TO_UTF8(*Why));
	}
}

void AFFMenus::SetSettings(const FFFMenusSettings& New)
{
	Settings = New;
	if (!Widget)
	{
		return;
	}
	const TSharedRef<FJsonObject> Values = MakeShared<FJsonObject>();
	const auto Number = [&Values](const TCHAR* Name, const TOptional<double>& Value)
	{
		if (Value)
		{
			Values->SetNumberField(Name, *Value);
		}
	};
	Number(TEXT("view"), Settings.View);
	Number(TEXT("mouse"), Settings.Mouse);
	Number(TEXT("camera"), Settings.Camera);
	if (Settings.UpsideDown)
	{
		Values->SetBoolField(TEXT("upside_down"), *Settings.UpsideDown);
	}
	for (const FOwn& One : Owns)
	{
		const double* Value = Own.Find(One.Name);
		if (Value && One.bOnOff)
		{
			Values->SetBoolField(One.Name, *Value != 0.0);
		}
		else if (Value)
		{
			Values->SetNumberField(One.Name, *Value);
		}
	}
	// Shown once it is known what there is.
	if (!FoundSpeakers.IsEmpty())
	{
		const auto Offer = [this, &Values](const TCHAR* Name, const TCHAR* List, const TArray<FString>& There)
		{
			if (const FString* Chosen = Devices.Find(Name))
			{
				Values->SetStringField(Name, *Chosen);
				Values->SetArrayField(List, DeviceWords(There, *Chosen));
			}
		};
		Offer(TEXT("speaker"), TEXT("speakers"), FoundSpeakers);
		Offer(TEXT("microphone"), TEXT("microphones"), FoundMicrophones);
		Values->SetBoolField(TEXT("mic_test"), bMicTest);
	}
	// The editor's window is not the game's to change.
	if (!GIsEditor)
	{
		const bool bFull = IsFullScreen();
		Values->SetBoolField(TEXT("fullscreen"), bFull);
		if (!bFull)
		{
			const FIntPoint Now = WindowSize();
			Values->SetStringField(TEXT("window"), SizeText(Now));
			Values->SetArrayField(TEXT("windows"), WindowSizes(Now));
		}
	}
	const TSharedRef<FJsonObject> Keys = MakeShared<FJsonObject>();
	for (const TPair<FString, FString>& Key : Settings.Keys)
	{
		Keys->SetStringField(Key.Key, Key.Value);
	}
	const TSharedRef<FJsonObject> All = MakeShared<FJsonObject>();
	All->SetObjectField(TEXT("values"), Values);
	All->SetObjectField(TEXT("keys"), Keys);
	const TSharedRef<FJsonObject> Names = MakeShared<FJsonObject>();
	for (const TPair<FString, FKey>& Key : Settings.Changeable)
	{
		Names->SetStringField(Key.Key, Key.Value.ToString());
	}
	All->SetObjectField(TEXT("names"), Names);
	const TSharedRef<FJsonObject> Buttons = MakeShared<FJsonObject>();
	for (const TPair<FString, FString>& One : Settings.Pad)
	{
		Buttons->SetStringField(One.Key, One.Value);
	}
	All->SetObjectField(TEXT("pad"), Buttons);
	TArray<TSharedPtr<FJsonValue>> Taken;
	for (const FKey& Key : Settings.Taken)
	{
		Taken.Add(MakeShared<FJsonValueString>(Key.ToString()));
	}
	All->SetArrayField(TEXT("taken"), Taken);
	FString Text;
	FJsonSerializer::Serialize(All, TJsonWriterFactory<>::Create(&Text));
	Library->settings(Widget->Menus(), TCHAR_TO_UTF8(*Text));
}

void AFFMenus::SetSoundDevices(const TArray<FString>& Microphones, const TArray<FString>& Speakers)
{
	FoundMicrophones = Microphones;
	FoundSpeakers = Speakers;
	SetSettings(Settings);
}

bool AFFMenus::ChangeKey(const FString& Action)
{
	return Widget && Library->change_key(Widget->Menus(), TCHAR_TO_UTF8(*Action)) != 0;
}

void AFFMenus::Hear(const FString& News)
{
	TSharedPtr<FJsonObject> Said;
	if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(News), Said) || !Said)
	{
		return;
	}
	FString Sound;
	if (Said->TryGetStringField(TEXT("sound"), Sound))
	{
		OnSound.Broadcast(Sound);
		return;
	}
	int32 Slot = INDEX_NONE;
	if (Said->TryGetNumberField(TEXT("slot"), Slot))
	{
		OnSlot.Broadcast(Slot, Said->GetStringField(TEXT("kind")), Said->GetStringField(TEXT("id")));
		return;
	}
	bool bLeave = false;
	if (Said->TryGetBoolField(TEXT("leave"), bLeave) && bLeave)
	{
		OnLeave.Broadcast();
		return;
	}
	bool bUsual = false;
	if (Said->TryGetBoolField(TEXT("usual_keys"), bUsual) && bUsual)
	{
		OnUsualKeys.Broadcast();
		return;
	}
	bool bHome = false;
	if (Said->TryGetBoolField(TEXT("home"), bHome) && bHome)
	{
		OnHome.Broadcast();
		return;
	}
	FString Act;
	if (Said->TryGetStringField(TEXT("act"), Act))
	{
		OnAct.Broadcast(Act);
		return;
	}
	bool bPaste = false;
	if (Said->TryGetBoolField(TEXT("paste"), bPaste) && bPaste)
	{
		FString Text;
		FPlatformApplicationMisc::ClipboardPaste(Text);
		Library->paste(Widget->Menus(), TCHAR_TO_UTF8(*Text));
		return;
	}
	FString Copied;
	if (Said->TryGetStringField(TEXT("copy"), Copied))
	{
		FPlatformApplicationMisc::ClipboardCopy(*Copied);
		return;
	}
	const TSharedPtr<FJsonObject>* Buttons = nullptr;
	if (Said->TryGetObjectField(TEXT("pad"), Buttons))
	{
		TMap<FString, FString> Changed;
		for (const auto& One : (*Buttons)->Values)
		{
			Changed.Add(FString(*One.Key), One.Value->AsString());
		}
		OnPad.Broadcast(Changed);
		return;
	}
	const TSharedPtr<FJsonObject>* Keys = nullptr;
	if (Said->TryGetObjectField(TEXT("keys"), Keys))
	{
		FFFChangedKeys Changed;
		for (const auto& Key : (*Keys)->Values)
		{
			Changed.Add(FString(*Key.Key), FKey(*Key.Value->AsString()));
		}
		OnKeys.Broadcast(Changed);
		return;
	}
	FString What;
	if (!Said->TryGetStringField(TEXT("set"), What))
	{
		return;
	}
	double Number = 0.0;
	bool bYes = false;
	if (What == TEXT("upside_down") && Said->TryGetBoolField(TEXT("to"), bYes))
	{
		Settings.UpsideDown = bYes;
	}
	else if (What == TEXT("fullscreen") && Said->TryGetBoolField(TEXT("to"), bYes))
	{
		if (bYes)
		{
			// So that the window has its size again afterwards.
			GConfig->SetString(Kept, TEXT("window"), *SizeText(WindowSize()), GGameUserSettingsIni);
		}
		GConfig->SetBool(Kept, TEXT("fullscreen"), bYes, GGameUserSettingsIni);
		SetScreen(bYes);
		GConfig->Flush(false, GGameUserSettingsIni);
		SetSettings(Settings);
		return;
	}
	else if (FString Size; What == TEXT("window") && Said->TryGetStringField(TEXT("to"), Size))
	{
		if (FIntPoint Read; ReadSize(Size, Read))
		{
			GConfig->SetString(Kept, TEXT("window"), *SizeText(Read), GGameUserSettingsIni);
			SetScreen(false);
			GConfig->Flush(false, GGameUserSettingsIni);
			SetSettings(Settings);
		}
		return;
	}
	else if (What == TEXT("mic_test") && Said->TryGetBoolField(TEXT("to"), bYes))
	{
		bMicTest = bYes;
		Choose(MicTest, bYes ? TEXT("1") : TEXT("0"));
		return;
	}
	else if (const FDevice* Device = Algo::FindByPredicate(SoundDevices, [&What](const FDevice& One) { return What == One.Name; }))
	{
		if (FString Name; Said->TryGetStringField(TEXT("to"), Name))
		{
			Devices.Add(What, Name);
			Choose(Device->Variable, Name);
			GConfig->SetString(Kept, Device->Name, *Name, GGameUserSettingsIni);
			GConfig->Flush(false, GGameUserSettingsIni);
			// So that the list keeps what is chosen.
			SetSettings(Settings);
		}
		return;
	}
	else if (What == TEXT("usual_picture"))
	{
		for (const FOwn& One : Owns)
		{
			if (One.bPicture && Own.Contains(One.Name))
			{
				Own.Add(One.Name, One.Usual);
				CarryOut(One, One.Usual);
				GConfig->RemoveKey(Kept, One.Name, GGameUserSettingsIni);
			}
		}
		GConfig->Flush(false, GGameUserSettingsIni);
		SetSettings(Settings);
		return;
	}
	else if (Said->TryGetNumberField(TEXT("to"), Number) || (Said->TryGetBoolField(TEXT("to"), bYes) && ((Number = bYes ? 1.0 : 0.0), true)))
	{
		for (const FOwn& One : Owns)
		{
			if (What == One.Name)
			{
				Own.Add(What, Number);
				CarryOut(One, Number);
				GConfig->SetDouble(Kept, One.Name, Number, GGameUserSettingsIni);
				GConfig->Flush(false, GGameUserSettingsIni);
				return;
			}
		}
		TOptional<double>* Value = What == TEXT("view") ? &Settings.View
			: What == TEXT("mouse")                     ? &Settings.Mouse
			: What == TEXT("camera")                    ? &Settings.Camera
														: nullptr;
		if (!Value)
		{
			return;
		}
		*Value = Number;
	}
	OnSettings.Broadcast(Settings);
}

void AFFMenus::SetPlay(const FFFMenusPlay& Play)
{
	if (!Widget)
	{
		return;
	}
	// The bytes of a text stay where they are when the list around them grows.
	TArray<TArray<ANSICHAR>> Texts;
	const auto Text = [&Texts](const FString& From)
	{
		const FTCHARToUTF8 Made(*From);
		return reinterpret_cast<const char*>(Texts.Emplace_GetRef(reinterpret_cast<const ANSICHAR*>(Made.Get()), Made.Length() + 1).GetData());
	};
	TArray<FfmHold> Slots;
	for (const TPair<FString, FString>& Slot : Play.Slots)
	{
		const char* Kind = Text(Slot.Key);
		Slots.Add({Kind, Text(Slot.Value)});
	}
	FfmPlay To = {};
	To.slots = Slots.GetData();
	To.slot_count = size_t(Slots.Num());
	To.held.kind = Text(Play.Held.Key);
	To.held.id = Text(Play.Held.Value);
	To.hint = Text(Play.Hint);
	To.hint_is_bad = Play.bHintIsBad;
	To.taking = Play.TakingAway;
	Library->play(Widget->Menus(), &To);
}
