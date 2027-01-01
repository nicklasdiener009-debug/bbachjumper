#pragma once
#include "FFBetween.h"
#include "FFDoings.h"
#include "FFHitStop.h"
#include "FFPeople.h"
#include "FFPersonBody.h"
#include "FFPersonPose.h"
#include "FFRoutes.h"
#include "FFShed.h"
#include "FFSize.h"
#include "FFToolArm.h"
#include "FFToolParts.h"
#include "FFVillagers.h"

DECLARE_LOG_CATEGORY_EXTERN(LogFFPeople, Log, All);

/// One colour for each team, on the people and on the plain figures.
inline const FLinearColor FFTeamColours[] = {{.55f, .09f, .06f}, {.05f, .16f, .45f}, {.06f, .30f, .08f}, {.55f, .38f, .03f}, {.25f, .06f, .35f}};

/// Somebody's armour as it was last seen: tier and state of head, body and limbs.
struct FFPlates
{
	uint32 Tier[3] = {}, State[3] = {};
	bool bKnown = false;
};

/// A tool arm that somebody wears: how it stands, and which set of pieces shows it.
struct FFWornArm
{
	FFPerson::ToolArm Arm;
	int32 Set = INDEX_NONE;
	/// Where the library last said that its head is.
	FVector At = FVector::ZeroVector;
};

/// A tool that is put together from parts, ready to be shown.
struct FFHeldTool
{
	UStaticMesh* Head = nullptr;
	UStaticMesh* Haft = nullptr;
	/// Null: nothing is bound around the haft.
	UStaticMesh* Wrap = nullptr;
	FFToolParts::Tool Is;
	bool bRod = false;
};

struct AFFPeople::FPerson
{
	TUniquePtr<FFPerson::PersonPose> Pose;
	int32 Body = INDEX_NONE;
	int32 Level = INDEX_NONE;
	/// What is drawn, on the way from pose to pose.
	FFPerson::InBetween Shown;
	bool bRode = false;
	/// Where they last stood and last rode, for the way up to a horse and down from it.
	FVector Stood = FVector::ZeroVector, Rode = FVector::ZeroVector;
	/// What they last fought with, and whether it is on its way back over the shoulder.
	FFPerson::Fighting Weapon;
	bool bArmed = false, bStows = false;
	bool bDraws = false;    // reaching for the weapon, which is not in the hand yet
	/// They hold what they hold in both arms.
	bool bInBoth = false;
	/// It is a dowsing rod that they listen to.
	bool bRod = false;
	/// `Crafting` or `Stooping` while the thing itself is in the hands.
	FFPerson::Does Thing = FFPerson::Does::Nothing;
	/// How far they have fallen, 0 standing to 1 lying, and reel back.
	float Down = 0.f, Back = 0.f;
	/// What the last blow does to the weapon and to the body.
	FFPerson::HitStop Stop;
	FFPerson::Flinch Jerk;
	/// The weapon that they fight with, -1 while they don't.
	int32 Fights = -1;
	uint32 Team = MAX_uint32;
	/// For plates that come off.
	FFPlates Plates;
	FFWornArm ToolArm;
	/// Seconds since the pose was worked out, and since the person came.
	float Waited = 0.f;
	float Here = 0.f;
	bool bStillThere = true;
	/// Somebody of a village: what they wear, how tall they are, and whether they look at somebody who came near.
	TOptional<FFVillage::Clothes> Wears;
	double Tall = 1.0, Wide = 1.0;
	/// From the world to the metres of this body, which are smaller for somebody who ate a Millcap Bite.
	FFPerson::BodySpace Space;
	bool bMeets = false;
};

/// What the pieces of this module share and Unreal need not know. The poses keep pointing at Moves, so it never moves.
struct AFFPeople::FInside
{
	FFPerson::Moves Moves;
	TArray<FFFPersonSuit> Suits;
	TMap<uint32, FPerson> People;
	/// Which mesh each body was last painted for, and with which look.
	TMap<const USkeletalMeshComponent*, TPair<const USkeletalMesh*, uint32>> Toned;
	/// The same for the metal of each weapon.
	TMap<const UMeshComponent*, TPair<const UObject*, uint32>> Painted;
	/// Haft and binding beside a hand's component, which shows the head. They belong to the actor.
	struct FMade
	{
		const UStaticMesh* Head = nullptr;
		UStaticMeshComponent* Haft = nullptr;
		UStaticMeshComponent* Wrap = nullptr;
		bool bWrap = false;
	};
	TMap<UStaticMeshComponent*, FMade> Made;
	TMap<int32, FString> ItemNames;
	/// Which armour each piece shows and how many of its plates are gone; nothing for what shows everything.
	TMap<const USkeletalMeshComponent*, TPair<const USkeletalMesh*, uint32>> Plated;
	/// What fell off somebody and still lies about, in the order of `AFFPeople::Fallen`. `Where` is the point it was reckoned from.
	struct FFallen { FFPerson::Shed Way; FVector Where; double Size = 1.0; float Age = 0.f; bool bLies = false; };
	TArray<FFallen> Fallen;
	uint32 Fell = 0;
	FFPlates OwnPlates;
	FFWornArm OwnToolArm;
	/// Which sets of `AFFPeople::ArmPieces` somebody wears.
	TArray<bool> ArmSets;
	/// Everything that stands in sight, for hands that work at it. In the space of the poses, metres. Kept only if the library
	/// says what somebody works at. North, up and east, as the poses count.
	struct FThing { double Low[3], High[3]; };
	TMap<uint32, FThing> Things;
	/// Half of the size of what can be built, by list and number, in millimetres as in the library.
	TMap<TPair<uint32, int32>, FIntVector> Sizes;
	const FfClient* Of = nullptr;
	/// Transports that carry their rider on their back.
	TSet<int32> Mounts;
	/// Rowing boats: their rider sits in them.
	TSet<int32> Skiffs;
	TSet<int32> Wagons;
	bool bMountsKnown = false;
	/// The villages and the town, where villagers walk.
	TArray<FfSettlement> Places;
	/// Where each villager is shown beside their way, when that was worked out, and whether they talk (`FFVillage::Talks`).
	struct FBeside { FFAnimal::Aside Way; double Then = 0.0; int32 Talks = 0; };
	TMap<uint32, FBeside> Beside;
	bool bPlacesKnown = false;
	/// Somebody broad in front and somebody slim behind them, and where and when they began. Only with -FFRoutes.
	FFPerson::Walker Walkers[2];
	FVector WalkFrom = FVector::ZeroVector;
	double WalkSince = -1.0;

	FFFPersonSuit ArmsSuit;
	FFFPersonSuit GuardSuit, ApprenticeSuit;
	TUniquePtr<FFPerson::PersonPose> ArmsPose;
	FFPerson::HitStop ArmsStop;
	/// The own weapon, as it was last held, for putting it away.
	FFPerson::Fighting OwnWeapon;
	bool bOwnArmed = false;
	/// How far the arms are up in the picture, 0 to 1, and how far they are lifted into view, in degrees.
	float ArmsUp = 0.f;
	float ArmsLift = 0.f;
	/// Everybody who swims in sight: where, how fast in metres a second, and how far the stroke is, 0 to 1.
	struct FSwimmer { FVector At = FVector::ZeroVector; float Speed = 0.f, Stroke = 0.f; bool bStillThere = true; };
	TMap<int64, FSwimmer> Swimmers;
	/// The ring on the water that is laid next, and the seconds since the last one.
	int32 NextRing = 0;
	float LastRing = 1000.f;
	/// The hands while nothing keeps them busy.
	FFPerson::Ready ArmsReady;
	/// How far below the eyes the hands are in each kind of work, in degrees.
	float Below[int32(FFPerson::Does::Many)] = {};
	/// The view that the arms follow a little late.
	FRotator Late = FRotator::ZeroRotator;
};
