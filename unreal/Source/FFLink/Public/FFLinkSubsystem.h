#pragma once
#include "CoreMinimal.h"
#include "FFDoing.h"
#include "FFHorses.h"
#include "FFLibrary.h"
#include "Subsystems/GameInstanceSubsystem.h"
#include "FFLinkSubsystem.generated.h"

class UStaticMesh;
class FFFSteam;

FFLINK_API DECLARE_LOG_CATEGORY_EXTERN(LogFFLink, Log, All);
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnFrame, const FfFrame&);

/// A way into a world. Without a server it is a land of its own.
struct FFLINK_API FFFWayIn
{
	/// "host:port#fingerprint", as the server prints it.
	FString Server;
	FString Name = TEXT("player");
	/// A secret of at least 16 letters that proves who the player is.
	FString Token;
	/// Of a team that has members already. Only for a new player.
	FString Code;
	uint32 Team = 0;
	/// Files: a map pack, the same as the server's, and what stands there from the beginning.
	FString Map;
	FString Prepared;
	/// Only the picture behind the main menu: nobody is there.
	bool bMenu = false;

	static FFFWayIn FromCommandLine();
	/// The same land with the factory of Data/menu.json.
	static FFFWayIn Menu();
};

/// The running game: opens it, lets its time pass once a frame, and tells everyone who draws.
///
/// Options on the command line, all may be left out; without a server it is a land of its own:
///     -FFServer=host:port#fingerprint -FFName=Ada -FFTeam=0 -FFToken=... -FFCode=...
///     -FFMap=file     a map pack, the same as the server's; without it the main menu takes Data/Made/world.ffmap, and the rest a small made-up land
///     -FFPrepare=file what stands there from the beginning, without a server: ff_prepare in ff_game.h
///     -FFMenu         begins with the main menu. A finished game, without the editor, does so by itself
///                     unless there is a server or -FFPlay.
///     -FFFirst        with -FFMenu: goes on by itself into the last world of the player, or a new one
///     -FFWorlds=folder   with -FFMenu: where the worlds of the player are, instead of Saved/Worlds
///     -FFWeather=hour=18.5,rain=0.6   without a server: holds the sky still for a film, see ff_weather in ff_game.h
UCLASS()
class FFLINK_API UFFLinkSubsystem : public UGameInstanceSubsystem
{
	GENERATED_BODY()

public:
	virtual void Initialize(FSubsystemCollectionBase& Collection) override;
	virtual void Deinitialize() override;

	/// Opens the game anew. The game mode calls it for each level, before anything is there that asks for the game
	/// and after everything of the last level is gone.
	void Begin();

	/// Leaves this game and goes there: the level starts again, and with it everything that draws.
	void Enter(const FFFWayIn& There);

	/// The main menu is in front, and nobody walks here.
	bool IsMenu() const { return In.bMenu; }

	/// For the menus of the start; null when there was never a main menu.
	FfStart* Starting() const { return Start; }

	/// Called by the player's controller, once a frame and by nobody else.
	void Advance(double Seconds);

	/// Null when there is no game. What it holds is valid until the next `Advance`.
	const FfFrame* Frame() const;

	/// Day, night and weather at this moment, the same for every player. Null until the player is in, and in runs without a person that
	/// don't ask for weather, so that films and measurements keep the fixed light of Data/light.json.
	const FfWeather* Weather() const { return bWeather ? &Sky : nullptr; }

	/// Gives the number that the answer will carry, 0 for walking.
	uint32 Send(const FfWish& Wish);

	/// Empty while all is well, else what is wrong, for a person to read.
	const FString& Problem() const { return Wrong; }

	const FFFLibrary& Library() const { return Lib; }
	FfClient* Client() const { return Running; }

	/// What the own hands do. FFPlayer writes it, after OnFrame.
	FFFDoing Doing;

	/// How thick the leaves stand above the eyes, 0 to 1. FFLand writes it, FFSky lets the eyes get used to it.
	float Leaves = 0.f;
	/// The eyes are suddenly somewhere else: a new start, a journey, a measured view. FFSky then waits for nothing.
	bool bElsewhere = true;

	/// What the hands are about to build would fill this. FFHands writes it in every frame, FFLand lays the grass down
	/// there and empties it.
	FBox Site = FBox(ForceInit);

	/// The horses near the eyes, see FFHorses.h.
	FFFHorses Horses;

	/// The model of everything that can be built, by its id in the content. FFFactory writes it when it begins; empty
	/// without models.
	UPROPERTY()
	TMap<FString, TObjectPtr<UStaticMesh>> Shapes;

	/// After every `Advance`.
	FFFOnFrame OnFrame;

	/// Same order as the packs passed to the library. Entry zero is home.
	FString MapFile(uint32 Index) const { return Maps.IsValidIndex(Index) ? Maps[Index] : FString(); }

private:
	TArray<FString> Maps;
	void Close();

	FFFWayIn In;
	/// The worlds of the player and the way into one, from the first main menu to the end.
	FfStart* Start = nullptr;
	/// A game the main menu gave, until the level has started again for it.
	FfClient* Entering = nullptr;
	bool bFromMenu = false;
	/// Gives false when -FFWeather can't be read.
	bool LookUp();

	FFFLibrary Lib;
	/// Friends through Steam. Gone before the library is.
	TSharedPtr<FFFSteam> Steam;
	/// An invitation from Steam, until the main menu is there to take it.
	FString Invited;
	double SteamTold = 0.0;
	void Friends(double Seconds);
	FfClient* Running = nullptr;
	FString Wrong;
	FfWeather Sky = {};
	FString HeldWeather;
	bool bWantsWeather = false;
	bool bWeather = false;
};
