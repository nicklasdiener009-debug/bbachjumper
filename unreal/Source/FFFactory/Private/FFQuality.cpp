// The quality level of the whole picture. What each level sets stands in Data/quality.json.

#include "Containers/Ticker.h"
#include "Dom/JsonObject.h"
#include "DynamicRHI.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "FFAdapt.h"
#include "HAL/IConsoleManager.h"
#include "Misc/App.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/DelayedAutoRegister.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "RHIStats.h"
#include "RenderTimer.h"
#include "UnrealClient.h"

DEFINE_LOG_CATEGORY_STATIC(LogFFQuality, Log, All);

namespace
{
	/// The parts of a level that a player can set to another one, by their names in Data/quality.json.
	const TCHAR* const QualityParts[] = {TEXT("shadows"), TEXT("light"), TEXT("reflections"), TEXT("textures"), TEXT("effects"), TEXT("plants"), TEXT("distance"), TEXT("edges")};
	/// What the player chose for one part stays, however slow it gets.
	TSet<FString> PlayerChose;
	/// Something was set and is carried out with the next picture, all of it at once.
	bool bAgain = false;
	bool bWatching = false;
	FFAdapt Pixels;
	/// The level that is on, and its steps to lighter detail for where the chip is too slow; each names all it changes.
	TSharedPtr<FJsonObject> Whole;
	TArray<TSharedPtr<FJsonObject>> Lighter;
	int32 Taken = 0;
	bool bChosen = false;
	TArray<float> Chip;
	double Since = 0.0;
	/// The longest picture of this second, in seconds. After a longer one than this the second tells nothing.
	float Longest = 0.f;
	constexpr float Hitch = .2f;
	/// What the longest one took on the game's and on the drawing thread, and from how long on a player feels it as a stop.
	float LongestGame = 0.f, LongestRender = 0.f;
	constexpr float Felt = .05f;
	/// Where the settings of the player keep which level the game found for this computer.
	const TCHAR* const Found = TEXT("FactoryFighter.Quality");

	/// Films, pictures and measurements say themselves what they are drawn with.
	bool IsPlayed()
	{
		return !GIsEditor && !IsRunningCommandlet() && !FApp::IsBenchmarking() && !FApp::IsUnattended();
	}
}

/// What a player has who never chose: a graphics card with much memory of its own draws the high level, all others the middle one.
static int32 Usual()
{
#if PLATFORM_MAC
	return 1;
#else
	FTextureMemoryStats Memory;
	RHIGetTextureMemoryStats(Memory);
	const int32 First = Memory.DedicatedVideoMemory >= int64(7) << 30 ? 2 : 1;
	// This card was too slow for a level before.
	int32 Before = First;
	FString Card;
	if (GConfig->GetString(Found, TEXT("card"), Card, GGameUserSettingsIni) && Card == GRHIAdapterName)
	{
		GConfig->GetInt(Found, TEXT("level"), Before, GGameUserSettingsIni);
	}
	return FMath::Clamp(Before, 0, First);
#endif
}

/// Memory alone doesn't say how fast a card is. Whoever left the choice to the game gets the next lower level when the
/// one that is on stays too slow with everything left away, and keeps it. A Mac only gets warm, and cools down again.
static bool StepDown(int32 From)
{
#if PLATFORM_MAC
	return false;
#else
	if (From <= 0)
	{
		return false;
	}
	GConfig->SetString(Found, TEXT("card"), *GRHIAdapterName, GGameUserSettingsIni);
	GConfig->SetInt(Found, TEXT("level"), From - 1, GGameUserSettingsIni);
	GConfig->Flush(false, GGameUserSettingsIni);
	return true;
#endif
}

static void QualityChanged(IConsoleVariable*);

static FString PartVariable(const TCHAR* Part)
{
	return FString(TEXT("ff.Quality.")) + Part;
}

static void Put(const FString& Name, const FString& To)
{
	if (IConsoleVariable* Variable = IConsoleManager::Get().FindConsoleVariable(*Name))
	{
		// Above Config/DefaultEngine.ini, below the command line and the console.
		Variable->Set(*To, ECVF_SetByGameOverride);
	}
	else
	{
		UE_LOG(LogFFQuality, Warning, TEXT("There is no setting %s"), *Name);
	}
}

static void Apply(int32 Level)
{
	FString Text;
	TSharedPtr<FJsonObject> All;
	const TArray<TSharedPtr<FJsonValue>>* Levels = nullptr;
	if (!FFileHelper::LoadFileToString(Text, *(FPaths::ProjectDir() / TEXT("Data/quality.json")))
		|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), All) || !All
		|| !All->TryGetArrayField(TEXT("levels"), Levels) || !Levels->IsValidIndex(Level))
	{
		UE_LOG(LogFFQuality, Error, TEXT("There is no quality level %d in Data/quality.json"), Level);
		return;
	}
	const TSharedPtr<FJsonObject> One = (*Levels)[Level]->AsObject();
	const TSharedPtr<FJsonObject> Set = MakeShared<FJsonObject>();
	Set->Values = One->GetObjectField(TEXT("set"))->Values;
	PlayerChose.Reset();
	const TSharedPtr<FJsonObject>* Of = nullptr;
	if (All->TryGetObjectField(TEXT("parts"), Of))
	{
		for (const TCHAR* Part : QualityParts)
		{
			const IConsoleVariable* Own = IConsoleManager::Get().FindConsoleVariable(*PartVariable(Part));
			const int32 To = Own ? Own->GetInt() : -1;
			const TArray<TSharedPtr<FJsonValue>>* Names = nullptr;
			if (!Levels->IsValidIndex(To) || !(*Of)->TryGetArrayField(Part, Names))
			{
				continue;
			}
			const TSharedPtr<FJsonObject> From = (*Levels)[To]->AsObject()->GetObjectField(TEXT("set"));
			for (const TSharedPtr<FJsonValue>& Name : *Names)
			{
				const FString Key = Name->AsString();
				Set->SetField(Key, From->TryGetField(Key));
				PlayerChose.Add(Key);
			}
		}
	}
	// The groups first: each sets many single settings, and those below stand above them.
	for (const bool bGroups : {true, false})
	{
		for (const auto& [Key, To] : Set->Values)
		{
			const FString Name(Key);
			if (Name.StartsWith(TEXT("sg.")) != bGroups)
			{
				continue;
			}
			Put(Name, To->AsString());
		}
	}
	UE_LOG(LogFFQuality, Display, TEXT("Quality level %d, %s"), Level, *One->GetStringField(TEXT("name")));
	bChosen = true;
	Whole = Set;
	Lighter.Reset();
	Taken = 0;
	const TArray<TSharedPtr<FJsonValue>>* Steps = nullptr;
	if (One->TryGetArrayField(TEXT("ease"), Steps))
	{
		for (const TSharedPtr<FJsonValue>& Step : *Steps)
		{
			Lighter.Add(Step->AsObject());
		}
	}
	double OnFine = 0.0;
	One->TryGetNumberField(TEXT("fine_screen_wide"), OnFine);
	const IConsoleVariable* Drawn = IConsoleManager::Get().FindConsoleVariable(TEXT("ff.Drawn"));
	if (const float Fixed = Drawn ? Drawn->GetFloat() : 0.f; Fixed > 0.f)
	{
		Pixels.Begin(FMath::Clamp(Fixed, 25.f, 100.f), Lighter.Num(), 0.f, true);
	}
	else
	{
		Pixels.Begin(float(Set->GetNumberField(TEXT("r.ScreenPercentage"))), Lighter.Num(), float(OnFine));
	}
	Put(TEXT("r.ScreenPercentage"), FString::SanitizeFloat(Pixels.Now));
	Chip.Reset();
}

/// Every step names the same settings, so the last one taken says it all, and the level itself brings them back.
static void Ease()
{
	if (Lighter.IsEmpty() || Taken == Pixels.Eased)
	{
		return;
	}
	Taken = Pixels.Eased;
	const TSharedPtr<FJsonObject> From = Taken > 0 ? Lighter[Taken - 1] : Whole;
	for (const bool bGroups : {true, false})
	{
		for (const auto& [Key, Unused] : Lighter[0]->Values)
		{
			const FString Name(Key);
			if (Name.StartsWith(TEXT("sg.")) == bGroups && !PlayerChose.Contains(Name))
			{
				Put(Name, From->GetStringField(Name));
			}
		}
	}
}


static TAutoConsoleVariable<int32> Quality(TEXT("ff.Quality"), -1,
	TEXT("0 low, 1 middle, 2 high; -1 the usual one in play, and in films and measurements the settings as they are."), FConsoleVariableDelegate::CreateStatic(&QualityChanged));

static TAutoConsoleVariable<float> DrawnPercent(TEXT("ff.Drawn"), 0.f,
	TEXT("Per cent of the width of the window that is really drawn; 0: what the level says."), FConsoleVariableDelegate::CreateStatic(&QualityChanged));

static void Settle()
{
	bAgain = false;
	if (const int32 Level = Quality.GetValueOnGameThread(); Level >= 0)
	{
		if (IsPlayed())
		{
			// Who chooses a level and then the automatic one again has it found anew.
			GConfig->RemoveKey(Found, TEXT("level"), GGameUserSettingsIni);
		}
		Apply(Level);
	}
	else if (IsPlayed())
	{
		Apply(Usual());
	}
}

static void QualityChanged(IConsoleVariable*)
{
	bAgain = true;
	// At the start the menus set one part after the other: the first picture carries all of it out at once.
	if (!bWatching && !IsPlayed())
	{
		Settle();
	}
}

static struct FOwnParts
{
	FOwnParts()
	{
		for (const TCHAR* Part : QualityParts)
		{
			IConsoleManager::Get().RegisterConsoleVariable(*PartVariable(Part), -1, TEXT("This part of the picture at another level than ff.Quality; -1: at the same."))
				->SetOnChangedCallback(FConsoleVariableDelegate::CreateStatic(&QualityChanged));
		}
	}
} OwnParts;

static TAutoConsoleVariable<int32> Adapt(TEXT("ff.Adapt"), 1, TEXT("1: draws less detail far away and then fewer pixels while the graphics chip is too slow for 60 pictures a second."), FConsoleVariableDelegate::CreateStatic(&QualityChanged));

static bool Watch(float Took)
{
	if (bAgain || !bChosen)
	{
		Settle();
	}
	const double Now = FPlatformTime::Seconds();
	if (Took > Longest)
	{
		Longest = Took;
		LongestGame = FPlatformTime::ToMilliseconds(GGameThreadTime);
		LongestRender = FPlatformTime::ToMilliseconds(GRenderThreadTime);
	}
	Chip.Add(FPlatformTime::ToMilliseconds(RHIGetGPUFrameCycles()));
	if (Now - Since < 1.0)
	{
		return true;
	}
	Since = Now;
	if (Longest > Felt)
	{
		// One line a second at most: the log of a played game then says where it stopped.
		UE_LOG(LogFFQuality, Display, TEXT("A picture took %.0f ms (game %.0f, drawing %.0f)"), Longest * 1000.f, LongestGame, LongestRender);
	}
	// The middle one, so that a single hitch while land is loading changes nothing.
	Chip.Sort();
	float Middle = Longest < Hitch ? Chip[Chip.Num() / 2] : 0.f;
	// Whoever wants fewer than 60 pictures a second leaves more time for each.
	static const IConsoleVariable* const Cap = IConsoleManager::Get().FindConsoleVariable(TEXT("t.MaxFPS"));
	if (const float Most = Cap ? Cap->GetFloat() : 0.f; Most > 0.f && Most < 60.f)
	{
		Middle *= Most / 60.f;
	}
	Chip.Reset();
	Longest = 0.f;
	if (GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
	{
		const FIntPoint Size = GEngine->GameViewport->Viewport->GetSizeXY();
		if (bChosen && Size.X > 0 && Pixels.Fit(float(Size.X)))
		{
			Put(TEXT("r.ScreenPercentage"), FString::SanitizeFloat(Pixels.Now));
			UE_LOG(LogFFQuality, Display, TEXT("A window of %d by %d pixels: drawn at %.0f%%"), Size.X, Size.Y, Pixels.Now);
		}
	}
	if (bChosen && Adapt.GetValueOnGameThread() && Pixels.Second(Middle))
	{
		Ease();
		Put(TEXT("r.ScreenPercentage"), FString::SanitizeFloat(Pixels.Now));
		UE_LOG(LogFFQuality, Display, TEXT("%.1f ms on the graphics chip: %d steps lighter, drawn at %.0f%%"), Middle, Pixels.Eased, Pixels.Now);
	}
	if (bChosen && Quality.GetValueOnGameThread() < 0 && Adapt.GetValueOnGameThread() && Pixels.TooMuch())
	{
		if (const int32 From = Usual(); StepDown(From))
		{
			UE_LOG(LogFFQuality, Display, TEXT("%.1f ms on the graphics chip with everything left away: from level %d to %d"), Middle, From, From - 1);
			Apply(From - 1);
		}
	}
	return true;
}

static FDelayedAutoRegisterHelper Watching(EDelayedRegisterRunPhase::EndOfEngineInit, []
{
	if (IsPlayed())
	{
		bWatching = true;
		FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateStatic(&Watch));
	}
});
