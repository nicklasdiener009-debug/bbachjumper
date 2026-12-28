#pragma once
#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "InputCoreTypes.h"
#include "FFMenus.generated.h"

class SFFMenus;
struct FFFMenusLibrary;

/// What the display during play shows; the player's side fills it.
struct FFFMenusPlay
{
	/// What the number keys take in hand: kind and id.
	TArray<TPair<FString, FString>> Slots;
	TPair<FString, FString> Held;
	/// One line of help, and whether it says that something can't be done.
	FString Hint;
	bool bHintIsBad = false;
	/// How far taking away has come: 0 to 1.
	float TakingAway = 0.f;
};

/// What the player can set of the body and the eyes; how loud it is and the size of the menus are
/// kept in here. What isn't given isn't on the page, so leave out what does nothing yet.
struct FFFMenusSettings
{
	/// Degrees from left to right: 70 to 120.
	TOptional<double> View;
	/// Percent: 20 to 400.
	TOptional<double> Mouse;
	/// Percent of the camera's movement while walking: 0 to 100.
	TOptional<double> Camera;
	TOptional<bool> UpsideDown;
	/// What is written on the key of each action, such as "bag": "I". The actions are the
	/// settings.key.* of crates/menus/text/settings.json.
	TMap<FString, FString> Keys;
	/// The same keys, for each action that can get another one. Whoever fills it carries out OnKeys
	/// and OnUsualKeys.
	TMap<FString, FKey> Changeable;
	/// Keys that do something fixed, so that no action can get them.
	TArray<FKey> Taken;
	/// The controller's button for each action that has one, "Hold+" before it when held with another.
	/// Whoever fills it carries out OnPad and OnUsualKeys.
	TMap<FString, FString> Pad;
};

DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnMenusOpen, bool);
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnMenusSettings, const FFFMenusSettings&);
DECLARE_MULTICAST_DELEGATE(FFFOnMenusLeave);
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnMenusAct, const FString&);
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnMenusSound, const FString&);
using FFFChangedKeys = TMap<FString, FKey>;
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnMenusKeys, const FFFChangedKeys&);
DECLARE_MULTICAST_DELEGATE(FFFOnMenusUsualKeys);
// The macro takes a comma inside a template for the next argument.
using FFFPadNames = TMap<FString, FString>;
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnMenusPad, const FFFPadNames&);
DECLARE_MULTICAST_DELEGATE_TwoParams(FFFOnMenusHold, const FString&, const FString&);
DECLARE_MULTICAST_DELEGATE_ThreeParams(FFFOnMenusSlot, int32, const FString&, const FString&);

/// The screens and the display during play. All of it is drawn in crates/menus.
///
///     -FFMenusSample[=folder of the repository]   a made-up game answers, to look at the screens
///     -FFMenusShow=build_menu, or machine:106     opens this screen at the start
///
/// Without the first one the running game answers.
UCLASS()
class FFMENUS_API AFFMenus : public AActor
{
	GENERATED_BODY()

public:
	AFFMenus();
	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Why) override;

	/// Null when this world has none.
	static AFFMenus* Of(const UWorld* World);

	/// "build_menu", "bag", "craft", "stage", "health", "notebook", "map", "planner", "blueprints", "settings", or about an entity
	/// "machine" or "chest" (tanks too). "slot" is no screen: the number key `About`, from 0, was pressed, and what is
	/// on it comes into the hand, except what is built.
	bool Show(const FString& Screen, uint64 About = 0);
	void Hide();
	bool IsOpen() const;
	void SetPlay(const FFFMenusPlay& Play);
	void SetSettings(const FFFMenusSettings& New);
	/// The microphones and speakers that are there, by their names, for the settings page.
	void SetSoundDevices(const TArray<FString>& Microphones, const TArray<FString>& Speakers);
	/// The open settings wait for a key for this action, as after a click on it.
	bool ChangeKey(const FString& Action);
	/// Why something was refused, by its word in crates/api such as "no_room".
	void Refuse(const FString& Why);
	/// Takes everything the menus draw off the picture, for a photo, or puts it back.
	void SetHidden(bool bHide);

	/// True: give us the mouse and let the body stand still. False: take it back.
	FFFOnMenusOpen OnOpen;
	/// Something to build was chosen: its kind ("machine", "structure", "line", ...) and its id.
	FFFOnMenusHold OnHold;
	/// The player laid something on a number key, from 0, or took it off: then both words are empty. Keep it and
	/// pass it in with SetPlay. Its kind is one of those of OnHold, or "item" for goods from the bag.
	FFFOnMenusSlot OnSlot;
	/// Something was pressed: the name of the sound to play.
	FFFOnMenusSound OnSound;
	/// The player changed something; this is all of it as it is now. Carry it out and keep it.
	FFFOnMenusSettings OnSettings;
	/// The player leaves the game.
	FFFOnMenusLeave OnLeave;
	/// The world is over for this player: back to the main menu.
	FFFOnMenusLeave OnHome;
	/// The player chose an action in the menus; the name is that of FFKeys.
	FFFOnMenusAct OnAct;
	/// These actions, by their names in settings.key.*, got another key. Keep it and pass in what
	/// is written on it with SetSettings.
	FFFOnMenusKeys OnKeys;
	/// Every action gets its first key and button back. Pass them in afterwards too.
	FFFOnMenusUsualKeys OnUsualKeys;
	/// These actions got another button. Keep it and pass in what they have now with SetSettings.
	FFFOnMenusPad OnPad;

private:
	void Hear(const FString& News);

	FFFMenusSettings Settings;
	/// Percent, by the names of the settings page: "sound", "machines", "music" and "text".
	TMap<FString, double> Own;
	/// The chosen sound devices by the names of the settings page, "microphone" and "speaker", and what there is.
	TMap<FString, FString> Devices;
	TArray<FString> FoundMicrophones;
	TArray<FString> FoundSpeakers;
	bool bMicTest = false;
	TSharedPtr<SFFMenus> Widget;
	/// Only its functions; the widget owns what is behind them.
	TSharedPtr<FFFMenusLibrary> Library;
};
