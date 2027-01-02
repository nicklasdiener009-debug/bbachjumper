#include "FFLinkSubsystem.h"

#include "FFSteam.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"
#include "Kismet/GameplayStatics.h"
#include "Misc/App.h"
#include "Misc/CommandLine.h"
#include "Misc/ConfigCacheIni.h"
#include "HAL/FileManager.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"

DEFINE_LOG_CATEGORY(LogFFLink);

double FFPlace::WorldScale = 1.0;

FFFWayIn FFFWayIn::FromCommandLine()
{
	const TCHAR* Options = FCommandLine::Get();
	FFFWayIn In;
	FParse::Value(Options, TEXT("FFServer="), In.Server);
	bool bMenu = FParse::Param(Options, TEXT("FFMenu"));
#if !WITH_EDITOR
	bMenu |= In.Server.IsEmpty() && !FParse::Param(Options, TEXT("FFPlay"));
#endif
	if (bMenu)
	{
		return Menu();
	}
	FParse::Value(Options, TEXT("FFName="), In.Name);
	FParse::Value(Options, TEXT("FFToken="), In.Token);
	FParse::Value(Options, TEXT("FFTeam="), In.Team);
	FParse::Value(Options, TEXT("FFCode="), In.Code);
	FParse::Value(Options, TEXT("FFMap="), In.Map);
	FParse::Value(Options, TEXT("FFPrepare="), In.Prepared);
	return In;
}

FFFWayIn FFFWayIn::Menu()
{
	FFFWayIn In;
	In.bMenu = true;
	In.Prepared = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("Data/menu.json"));
	if (!FParse::Value(FCommandLine::Get(), TEXT("FFMap="), In.Map))
	{
		// The game's own land, which unreal/make.py puts there. Without it there is only a small made-up one.
		const FString Home = FPaths::ProjectDir() / TEXT("Data/Made/world.ffmap");
		In.Map = FPaths::FileExists(Home) ? Home : FString();
	}
	return In;
}

void UFFLinkSubsystem::Initialize(FSubsystemCollectionBase& Collection)
{
	Super::Initialize(Collection);
	Wrong = Lib.Load();
	if (!Wrong.IsEmpty())
	{
		UE_LOG(LogFFLink, Error, TEXT("%s"), *Wrong);
	}
	In = FFFWayIn::FromCommandLine();
	if (Lib.IsLoaded())
	{
		// Not in a run without a person: friends would see a game that nobody plays.
		int32 AppId = 0;
		GConfig->GetInt(TEXT("FFSteam"), TEXT("AppId"), AppId, GGameIni);
		if (FApp::IsUnattended() && !FParse::Param(FCommandLine::Get(), TEXT("FFSteam")))
		{
			AppId = 0;
		}
		Steam = MakeShared<FFFSteam>();
		Steam->Start(Lib, uint32(FMath::Max(AppId, 0)));
	}
}

void UFFLinkSubsystem::Begin()
{
	if (!Lib.IsLoaded())
	{
		return;
	}
	Close();
	Wrong.Empty();
	Doing = FFFDoing();
	if (Entering)
	{
		// The main menu gave this game.
		Running = Entering;
		Entering = nullptr;
		bFromMenu = true;
		return;
	}
	TArray<uint8> Land;
	if (!In.Map.IsEmpty() && !FFileHelper::LoadFileToArray(Land, *In.Map))
	{
		Wrong = TEXT("The map can't be read: ") + In.Map;
		UE_LOG(LogFFLink, Error, TEXT("%s"), *Wrong);
		return;
	}
	// The land of the expeditions, which unreal/make.py builds. Without it nobody can set off.
	FString RoundFile = FPaths::ProjectDir() / TEXT("Data/Made/abbey.ffmap");
	FParse::Value(FCommandLine::Get(), TEXT("FFRoundMap="), RoundFile);
	const FString FolderMaps = FPaths::ProjectDir() / TEXT("Data/Made/expeditions");
	Maps = {In.Map};
	TArray<TArray<uint8>> Packs;
	TArray<FfRoundMap> Rounds;
	for (const FString& File : {RoundFile, FolderMaps / TEXT("abbey.ffmap"), FolderMaps / TEXT("kings_road.ffmap"), FolderMaps / TEXT("salt_mine.ffmap")})
	{
		TArray<uint8> Bytes;
		if (FFileHelper::LoadFileToArray(Bytes, *File, FILEREAD_Silent) && !Bytes.IsEmpty())
		{
			Maps.Add(File);
			Packs.Add(MoveTemp(Bytes));
			Rounds.Add(FfRoundMap{Packs.Last().GetData(), size_t(Packs.Last().Num())});
		}
	}
	ANSICHAR Why[512] = {};
	if (In.bMenu && !Start)
	{
		FString Folder = FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("Worlds"));
		FParse::Value(FCommandLine::Get(), TEXT("FFWorlds="), Folder);
		const FTCHARToUTF8 FolderText(*Folder);
		FfStartHow How = {};
		How.size = sizeof(How);
		How.folder = FolderText.Get();
		How.map = Land.IsEmpty() ? nullptr : Land.GetData();
		How.map_size = Land.Num();
		How.round_maps = Rounds.GetData();
		How.round_map_count = Rounds.Num();
		// The tested lands of private homes, where unreal/make.py found some. The library reads them at once.
		const FString ShelfFolder = FPaths::ProjectDir() / TEXT("Data/Made/shelf");
		TArray<FString> ShelfNames;
		IFileManager::Get().FindFiles(ShelfNames, *(ShelfFolder / TEXT("*.ffmap")), true, false);
		ShelfNames.Sort();
		TArray<TArray<uint8>> ShelfPacks;
		TArray<FfRoundMap> Shelf;
		for (const FString& Name : ShelfNames)
		{
			TArray<uint8> Bytes;
			if (FFileHelper::LoadFileToArray(Bytes, *(ShelfFolder / Name), FILEREAD_Silent) && !Bytes.IsEmpty())
			{
				ShelfPacks.Add(MoveTemp(Bytes));
				Shelf.Add(FfRoundMap{ShelfPacks.Last().GetData(), size_t(ShelfPacks.Last().Num())});
			}
		}
		How.shelf_maps = Shelf.GetData();
		How.shelf_map_count = Shelf.Num();
		Start = Lib.start_open(FF_CLIENT_VERSION, &How, Why, sizeof(Why));
		if (!Start)
		{
			UE_LOG(LogFFLink, Error, TEXT("No main menu: %s"), UTF8_TO_TCHAR(Why));
		}
		else if (FParse::Param(FCommandLine::Get(), TEXT("FFFirst")) && Lib.start_first(Start) != FF_OK)
		{
			UE_LOG(LogFFLink, Error, TEXT("No first world."));
		}
	}

	const FTCHARToUTF8 ServerText(*In.Server), NameText(*In.Name), TokenText(*In.Token), CodeText(*In.Code);
	FfOpen How = {};
	How.size = sizeof(How);
	How.team = In.Team;
	How.address = In.Server.IsEmpty() ? nullptr : ServerText.Get();
	How.name = NameText.Get();
	How.token = In.Token.IsEmpty() ? nullptr : TokenText.Get();
	How.code = In.Code.IsEmpty() ? nullptr : CodeText.Get();
	How.map = Land.IsEmpty() ? nullptr : Land.GetData();
	How.map_size = Land.Num();
	How.round_maps = Rounds.GetData();
	How.round_map_count = Rounds.Num();
	Running = Lib.open(FF_CLIENT_VERSION, &How, Why, sizeof(Why));
	if (!Running)
	{
		Wrong = UTF8_TO_TCHAR(Why);
		UE_LOG(LogFFLink, Error, TEXT("The game doesn't start: %s"), *Wrong);
		return;
	}
	const TCHAR* Options = FCommandLine::Get();
	HeldWeather.Reset();
	// false: up to the next space, commas and all.
	const bool bHeld = FParse::Value(Options, TEXT("FFWeather="), HeldWeather, false);
	bWantsWeather = (bHeld && In.Server.IsEmpty()) || !FApp::IsUnattended();
	if (bHeld && !In.Server.IsEmpty())
	{
		UE_LOG(LogFFLink, Warning, TEXT("With a server the weather is the server's; -FFWeather is left out."));
		HeldWeather.Reset();
	}
	if (!LookUp())
	{
		UE_LOG(LogFFLink, Error, TEXT("-FFWeather=%s can't be read, see ff_weather in ff_game.h."), *HeldWeather);
	}
	if (!In.Prepared.IsEmpty())
	{
		FString Steps;
		if (!FFileHelper::LoadFileToString(Steps, *In.Prepared))
		{
			UE_LOG(LogFFLink, Error, TEXT("%s can't be read."), *In.Prepared);
		}
		else if (Lib.prepare(Running, TCHAR_TO_UTF8(*Steps), Why, sizeof(Why)) != FF_OK)
		{
			UE_LOG(LogFFLink, Error, TEXT("Not everything of %s was built: %s"), *In.Prepared, UTF8_TO_TCHAR(Why));
		}
	}
}

void UFFLinkSubsystem::Close()
{
	if (Running)
	{
		Lib.close(Running);
		Running = nullptr;
	}
	// Only after the game is closed: a world of the player's own is saved and stops behind it.
	if (bFromMenu && Start)
	{
		Lib.start_leave(Start);
	}
	bFromMenu = false;
}

void UFFLinkSubsystem::Deinitialize()
{
	Close();
	if (Start)
	{
		if (Entering)
		{
			Lib.close(Entering);
			Entering = nullptr;
		}
		Lib.start_close(Start);
		Start = nullptr;
	}
	// Last: a closing world still says goodbye to friends through it.
	Steam.Reset();
	Super::Deinitialize();
}

void UFFLinkSubsystem::Enter(const FFFWayIn& There)
{
	In = There;
	if (const UWorld* World = GetGameInstance()->GetWorld())
	{
		// Inside the editor the running copy of a level has a name of its own.
		UGameplayStatics::OpenLevel(World, FName(*UWorld::RemovePIEPrefix(World->GetOutermost()->GetName())));
	}
}

void UFFLinkSubsystem::Advance(double Seconds)
{
	// What broke inside the library belongs in the game's log, also in the main menu.
	if (Lib.error_take)
	{
		char Broke[1024];
		while (Lib.error_take(Broke, sizeof(Broke)) == 1)
		{
			UE_LOG(LogFFLink, Error, TEXT("Inside the library: %s"), UTF8_TO_TCHAR(Broke));
		}
	}
	if (!Running)
	{
		return;
	}
	const uint64 Microseconds = uint64(FMath::Clamp(Seconds, 0.0, 1.0) * 1e6);
	Friends(Seconds);
	if (Start && !Entering)
	{
		if (FfClient* Given = Lib.start_update(Start, Microseconds))
		{
			// The level starts again, and then this game is the running one.
			Entering = Given;
			FFFWayIn There;
			Enter(There);
			return;
		}
		ANSICHAR Why[512] = {};
		if (bFromMenu && Lib.start_problem(Start, Why, sizeof(Why)) == 1)
		{
			UE_LOG(LogFFLink, Warning, TEXT("The world stopped: %s"), UTF8_TO_TCHAR(Why));
			Enter(FFFWayIn::Menu());
			return;
		}
	}
	Lib.update(Running, Microseconds);
	const FfFrame* Now = Lib.frame(Running);
	if (!Now)
	{
		return;
	}
	if (Now->state == FF_ENDED && Wrong.IsEmpty())
	{
		Wrong = Now->ended ? FString(UTF8_TO_TCHAR(Now->ended)) : TEXT("The game has ended.");
		UE_LOG(LogFFLink, Warning, TEXT("%s"), *Wrong);
	}
	FFPlace::WorldScale = FMath::Max(1u, Now->scale);
	LookUp();
	OnFrame.Broadcast(*Now);
}

void UFFLinkSubsystem::Friends(double Seconds)
{
	if (!Steam)
	{
		return;
	}
	Steam->Advance();
	if (const FString Line = Steam->Accepted(); !Line.IsEmpty())
	{
		Invited = Line;
		// Out of the world we are in first; the menu's level takes the invitation.
		if (bFromMenu)
		{
			Enter(FFFWayIn::Menu());
			return;
		}
	}
	if (!Invited.IsEmpty() && Start && !bFromMenu && !Entering)
	{
		if (Lib.start_join(Start, TCHAR_TO_UTF8(*Invited)) != FF_OK)
		{
			UE_LOG(LogFFLink, Warning, TEXT("The invitation from Steam can't be read."));
		}
		Invited.Empty();
	}
	SteamTold += Seconds;
	if (SteamTold >= 1.0)
	{
		SteamTold = 0.0;
		ANSICHAR Line[1024] = {};
		const bool bHas = bFromMenu && Running && Lib.invite_line(Running, Line, sizeof(Line)) == 1;
		Steam->Tell(bHas ? FString(UTF8_TO_TCHAR(Line)) : FString());
	}
}

bool UFFLinkSubsystem::LookUp()
{
	if (!bWantsWeather)
	{
		return true;
	}
	Sky.size = sizeof(Sky);
	const bool bRead = Lib.weather(Running, HeldWeather.IsEmpty() ? nullptr : TCHAR_TO_UTF8(*HeldWeather), &Sky) == FF_OK;
	// The hour is only known once the server has let the player in.
	const FfFrame* Now = Lib.frame(Running);
	bWeather = bRead && Now && Now->state != FF_CONNECTING;
	return bRead;
}

const FfFrame* UFFLinkSubsystem::Frame() const
{
	return Running ? Lib.frame(Running) : nullptr;
}

uint32 UFFLinkSubsystem::Send(const FfWish& Wish)
{
	return Running ? Lib.send(Running, &Wish) : 0;
}
