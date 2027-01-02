#pragma once
#include "CoreMinimal.h"
#include "FFAct.h"
#include "FFAim.h"
#include "FFHands.h"
#include "FFWalk.h"
#include "FFWatch.h"
#include "GameFramework/PlayerController.h"
#include "FFPlayerController.generated.h"

class UFFLinkSubsystem;
struct FfPoint;

/// Everything a player can do in one frame. Keys fill it, and so can a test.
struct FFFWish
{
	double Right = 0.0;
	double Forward = 0.0;
	/// Degrees to turn the view by.
	double TurnRight = 0.0;
	double TurnUp = 0.0;
	bool bJump = false;
	bool bSprint = false;
	bool bCrouch = false;
	/// Takes the weapon in the hand or puts it away. Only in the frame in which the key went down.
	bool bWeapon = false;
	/// With a weapon in the hand: a sum of FF_STRIKE, FF_GUARD and FF_STEP_ASIDE, and 1 for a thrust.
	uint32 Blows = 0;
	int32 Thrust = 0;
	FFFFingers Fingers;
};

/// How the player likes to look around. Kept on this computer.
struct FFPLAYER_API FFFLooking
{
	/// Degrees from left to right.
	double View = 94.0;
	/// Percent.
	double Mouse = 100.0;
	/// Percent of the head's movement while walking.
	double Camera = 100.0;
	bool bUpsideDown = false;
	/// Third person: on, how far behind and over which shoulder. Metres of the own body.
	bool bBehind = false;
	double Distance = 2.5;
	bool bLeftShoulder = false;

	void Load();
	void Keep() const;
};

/// A key asks for a screen of the menus, by its name. An empty name closes it.
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnScreenWanted, const TCHAR*);
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnPhoto, bool);
DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnTalk, bool);

/// Turns input into wishes and puts the eyes where the Rust library says they are.
///
///     -FFWalk               the fixed walk of Data/walk.json, then quit; no input
///     -FFWalkFile=file      another path than Data/walk.json
///     -FFPictures=folder    with it: only save its fixed moments; with -FFAct or behind the menu: what the player sees, screens too
///     -FFWatchFor=seconds   behind the main menu: then quit
///     -FFAct[=file]         the player does by itself what Data/act.json says, then quit; no input
UCLASS()
class FFPLAYER_API AFFPlayerController : public APlayerController
{
	GENERATED_BODY()

public:
	virtual void BeginPlay() override;
	virtual void PlayerTick(float DeltaTime) override;

	/// The one way in for all input.
	void Act(const FFFWish& Wish, double Seconds);

	/// Every frame this instead of the keys, also while a screen is open. Nothing gives the keys back. For tests.
	void Hold(TOptional<FFFWish> Wish) { Held = MoveTemp(Wish); }

	/// False while a screen has the mouse. Then the body stands still.
	void SetInControl(bool bNow);
	bool IsInControl() const { return bInControl; }

	/// Uses it from now on and keeps it.
	void SetLooking(const FFFLooking& New);
	const FFFLooking& HowLooking() const { return Looking; }

	FFFOnScreenWanted OnScreenWanted;
	/// What the key of this action of FFKeys does, for whoever chose it in the menus.
	void Do(const FString& Action);
	/// Photo mode began or ended: whatever lies over the picture goes or comes back.
	FFFOnPhoto OnPhoto;
	/// The key to talk went down or up.
	FFFOnTalk OnTalk;

	/// What builds. Null before the game begins.
	AFFHands* Hands() const { return Tool; }
	/// Takes something in hand, see AFFHands::Hold.
	void Take(const FString& Kind, const FString& Id);

private:
	FFFWish FromKeys() const;
	FFFFingers FingersFromKeys() const;
	/// Notes which buttons went down while the holding button was down: they do their other thing until pressed again.
	void NotePad();
	bool PadFree(const FKey& Button) const;
	/// Whether the button of the action is down, or went down just now. See FFKeys::Pad.
	bool PadDown(const TCHAR* Action) const;
	bool PadPressed(const TCHAR* Action) const;
	bool PadMatches(const struct FFFPadButton& One) const;
	TSet<FKey> WithHold;
	/// The quick slot last chosen on a controller, whose pad goes from one to the next.
	mutable int32 PadSlot = 0;
	/// How long the View button of a controller has been down, or less than 0.
	double ViewHeld = -1.0;
	/// The keys for third person.
	void LookFromBehind();
	/// The wheel was turned while the key for third person was down: letting it go then switches nothing.
	bool bViewWheeled = false;
	/// Places the camera behind the body, or not, and marks what the eyes aim at.
	void FollowBehind(UFFLinkSubsystem& Game, const FfPoint& EyePlace, const FVector& Place, double Seconds);
	TSharedPtr<class SFFAimDot> AimDot;
	/// Eyes and hands, where the library says they are now.
	void FollowBody(UFFLinkSubsystem& Game, const FFFFingers& Fingers, double Seconds);
	/// Blows that concern the own player move the view.
	void FeelBlows(const FfFrame& Frame);
	void FollowWalk(double DeltaTime);
	void FollowWatch(const UFFLinkSubsystem& Game, double Seconds);
	/// Dark until new land and what stands on it can be seen: at the start and after a crossing.
	void Cover(const FfFrame* Frame);
	/// Everything has been loaded and seen once, or it took too long.
	bool IsLoaded();
	/// One with the screens and the bar on it, for a film leaves those out. Only with -FFPictures.
	void TakePicture();
	FFFWish FromAct(double Seconds);
	/// Adds the steps and turns towards the nearest tree, up to arm's reach of it.
	void GoToBeast(const FfFrame& Frame, double Seconds, FFFWish& Wish);
	void GoToTree(const UFFLinkSubsystem& Game, const FfFrame& Frame, double Seconds, FFFWish& Wish);
	void PutEyes(const FVector& Place, const FRotator& Way);
	UFFLinkSubsystem* Link() const;

	UPROPERTY()
	TObjectPtr<AFFHands> Tool;

	FFFLooking Looking;
	double ViewYaw = 0.0;
	double ViewPitch = 0.0;
	/// Where the weapon hand points, seen from the body.
	FFFeel::Aim Hand;
	/// What blows do to the view.
	FFFeel::Kick Kick;
	/// How far a bow is drawn, 0 to 1: the eyes narrow with it.
	double Drawn = 0.0;
	bool bInControl = true;
	TOptional<FFFWish> Held;

	bool bWalking = false;
	FFFWalk Walk;
	double WalkTime = 0.0;
	/// Behind the main menu nobody walks, and no key does anything.
	bool bWatching = false;
	/// While set, the body stands still and this camera flies to where a picture is to be taken.
	UPROPERTY()
	TObjectPtr<class ACameraActor> Photo;
	UPROPERTY()
	TObjectPtr<AActor> BeforePhoto;
	FVector PhotoStart = FVector::ZeroVector;
	void SetPhoto(bool bOn);
	void FlyPhoto(const FFFWish& Wish, double Seconds);
	FFFWatch Watch;
	double WatchTime = 0.0;
	/// Seconds until it quits by itself, for a film. 0: never.
	float WatchFor = 0.f;
	bool bActing = false;
	bool bTalks = false;
	FFFAct Script;
	double ActTime = 0.0;
	/// Where the script's first walk to a place began, in metres: east, north.
	TOptional<FVector2D> ActFrom;
	/// On the way to an animal: where the body was when last looked at (east, north), when that was,
	/// and until when it steps round something that stops it, to which side.
	FVector2D BeastFrom = FVector2D::ZeroVector;
	double BeastLooked = 0.0;
	double BeastRound = 0.0;
	double BeastSide = -1.0;
	/// The foot of the tree the script goes to, in metres: east, up, north. And how thick it is.
	TOptional<FVector> Tree;
	double TreeWide = 0.0;
	/// The walk begins when everything is loaded, or after some patience.
	bool bLoaded = false;
	double Waiting = 0.0;
	/// The land that was last covered, since when it has been dark (0: it is light), and when to look again.
	TOptional<uint32> Land;
	double DarkSince = 0.0;
	double NextLook = 0.0;
	FString Pictures;
	int32 NextPicture = 0;
};
