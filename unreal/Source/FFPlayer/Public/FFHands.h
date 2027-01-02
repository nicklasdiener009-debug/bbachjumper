#pragma once
#include "CoreMinimal.h"
#include "FFLibrary.h"
#include "GameFramework/Actor.h"
#include "FFHands.generated.h"

class UFFLinkSubsystem;
class UInstancedStaticMeshComponent;
class UMaterialInterface;
class UPostProcessComponent;
class UStaticMesh;

/// What the fingers do in one frame. The keys are FF_KEY_PLACE and so on.
struct FFFFingers
{
	uint32 Held = 0;
	/// Of those that went down since the last frame, even if they are up again.
	uint32 Pressed = 0;
	int32 Raise = 0;
	/// A number key that went down, from 0.
	int32 Slot = INDEX_NONE;
	/// The number keys that are down, a bit for each from 0.
	uint32 SlotsHeld = 0;
};

/// What there is to read about the hands on the screen.
struct FFFHandsShown
{
	/// What the number keys take in hand: kind and id, with the words of the menus.
	TArray<TPair<FString, FString>> Slots;
	TPair<FString, FString> Held;
	/// One line of help, and whether it says that something can't be done.
	FString Hint;
	bool bHintIsBad = false;
	/// How far taking away has come: 0 to 1.
	float TakingAway = 0.f;

	bool operator==(const FFFHandsShown&) const = default;
};

DECLARE_MULTICAST_DELEGATE_OneParam(FFFOnHandsShown, const FFFHandsShown&);
DECLARE_MULTICAST_DELEGATE_TwoParams(FFFOnHandsUse, const TCHAR*, uint32);

/// Things that are seen as thin lines of light, because they aren't there yet or shall go. One set of copies for each model.
USTRUCT()
struct FFFOutline
{
	GENERATED_BODY()

	UPROPERTY()
	TMap<TObjectPtr<UStaticMesh>, TObjectPtr<UInstancedStaticMeshComponent>> Copies;
	/// What is drawn, to draw it again only when it changes.
	TArray<float> Drawn;
	TArray<const UStaticMesh*> Shapes;
	/// Which kind of line, as M_Outline in unreal/Make/player.py knows them.
	int32 Mark = 0;
	/// When it goes, by the clock of the hands.
	double Until = 0.0;
};

/// The building tool as one sees it: the thing itself as thin lines of light where it would stand, with its openings, and
/// a line of help. What fits where, rows, lines and taking away are worked out by the Rust library.
UCLASS()
class FFPLAYER_API AFFHands : public AActor
{
	GENERATED_BODY()

public:
	AFFHands();
	virtual void BeginPlay() override;

	/// Once a frame, after the game's time has passed. `bAway`: a screen has the mouse.
	void Follow(UFFLinkSubsystem& Game, const FVector& Eyes, const FVector& Way, const FFFFingers& Fingers, double Seconds, bool bAway);
	/// Asks to be taken home by the team's Homing Stone. The server decides.
	void GoHome(UFFLinkSubsystem& Game);
	/** The nearest free horse of the team comes. */
	void CallHorse(UFFLinkSubsystem& Game);
	/** A throw, a war cry, bracing the walls and so on: the server knows which. */
	void UseSkill(UFFLinkSubsystem& Game);
	/** How: 0 throws the chosen flask, 1 lays it, 2 chooses the next one. */
	void Flask(UFFLinkSubsystem& Game, uint32 How);
	/** Which: 0 winds, 1 lets the spring go, 2 is the tool arm, 3 changes its head. */
	void GearKey(UFFLinkSubsystem& Game, uint32 Which);

	/// Takes something in hand, with the words of the menus: "machine", "junction", "structure",
	/// "line" or "remove", and the id. Anything else empties the hands.
	void Hold(UFFLinkSubsystem& Game, const FString& Kind, const FString& Id);
	/// The same, for a choice from a menu: a thing that is on no number key yet takes the first free one.
	void Pick(UFFLinkSubsystem& Game, const FString& Kind, const FString& Id);
	/// Lays something on a number key, from 0, or clears it with two empty words. "item" is a tool or a weapon.
	void Lay(int32 Slot, const FString& Kind, const FString& Id);

	/// How many things stand that the player knows of.
	int32 HowMany() const { return Standing.Num(); }
	const FFFHandsShown& Shown() const { return Now; }
	/// Only when something changed.
	FFFOnHandsShown OnShown;
	/// Open this: "machine" or "chest", and which one; or "slot" and the number key, from 0, that was pressed.
	FFFOnHandsUse OnUse;

private:
	/// Something that stands in the world, as far as its outline needs it.
	struct FStanding
	{
		uint32 List;
		int32 Id;
		uint32 Turn;
		FVector Place;
		TArray<FVector> Points;

		/// The same, with its places counted from `Middle`.
		FStanding From(const FVector& Middle) const
		{
			FStanding Near = *this;
			Near.Place = (Place - Middle) * FFPlace::Scale();
			for (FVector& Corner : Near.Points)
			{
				Corner = (Corner - Middle) * FFPlace::Scale();
			}
			return Near;
		}
	};
	/// Thin rods of light, and see-through things, in the space of what draws them.
	struct FSketch
	{
		struct FModel
		{
			UStaticMesh* Mesh;
			FTransform Where;
			/// How its two ends are cut, for pieces that meet in a bend.
			float Slants[2] = {0.f, 0.f};
		};
		TArray<FModel> Models;
		TArray<FTransform> Rods;
		TArray<float> Numbers;
		FLinearColor Colour;

		void Rod(const FVector& From, const FVector& To, double Thick);
		void Box(const FTransform& Where, const FVector& Half);
		/// With its model if there is one, or else as a box.
		void Thing(const FTransform& Where, const FVector& Half, UStaticMesh* Model);
		void Line(TConstArrayView<FVector> Points, uint32 Sort, UStaticMesh* Model = nullptr);
		void Arrow(const FVector& From, const FVector& Way);
		void Ring(const FVector& Middle);
		bool IsEmpty() const { return Rods.IsEmpty() && Models.IsEmpty(); }
	};

	void Remember(UFFLinkSubsystem& Game, const FfFrame& Frame);
	void Feel(const FfHands& Hands);
	void Tell(UFFLinkSubsystem& Game, const FfHands& Hands, bool bAway);
	void Help(UFFLinkSubsystem& Game, const FfFrame& Frame, const FfHands& Hands);
	/// What the thing in hand costs and how much of it the bag holds: empty if that isn't known.
	FString Lacking(UFFLinkSubsystem& Game, const FfFrame& Frame, const FfLook& Look) const;
	/// What is being dug by hand and how much of it the bag holds: empty while nothing is.
	FString Digging(UFFLinkSubsystem& Game, const FfFrame& Frame) const;
	/// What a tree, rock or vein in reach gives to these hands, and which tool is missing.
	FString Gathering(UFFLinkSubsystem& Game, const FfHands& Hands) const;
	void Say(const FString& Text, bool bBad);
	void Draw(const FfHands& Hands, double Seconds);
	/// Arrows along a planned belt or pipe: which way it will run.
	void DrawWay(FSketch& Sketch, TConstArrayView<FVector> Points, const FfLook& Look, const FfBuildable* Kind) const;
	/// Arrows spread along a way, in the order of its places or against it.
	void DrawArrows(FSketch& Sketch, TConstArrayView<FVector> Points, bool bBack) const;
	/// With empty hands: the way of the line looked at, or the openings of a splitter.
	void DrawLooked(FSketch& Sketch, const FfLook& Look, FTransform& Place) const;
	/// The feet it would get on uneven land, and the worst place of the land when that is too steep.
	void DrawFooting(FSketch& Sketch, const FfLook& Look, const FTransform& Place) const;
	/// What is still to come, and what leaves its place. It stands still while the sketch glides.
	void DrawPlanned(const FfHands& Hands);
	/// Both make something anew only when it changed.
	static void Put(UInstancedStaticMeshComponent& Copies, const FSketch& Sketch, TArray<float>& Before);
	/// `Stays`: where in the world it stands, or null for what glides with the rods.
	void PutModels(FFFOutline& Into, TConstArrayView<FSketch::FModel> Models, int32 Mark, const FTransform* Stays);
	static void Clear(FFFOutline& Which);
	/// The model of a kind of thing, or null: then it is drawn as lines.
	UStaticMesh* Shape(const FfBuildable* Kind) const;
	UStaticMesh* Shape(const FString& Name) const;
	/// The number bar as the player set it, or the usual one.
	void ReadBar(UFFLinkSubsystem& Game);
	/// Puts what was in hand on the number whose key stays down.
	void Pin(UFFLinkSubsystem& Game, uint32 SlotsHeld);
	/// Puts a thing on a number key and keeps it for the next time.
	void PutOnBar(int32 Slot, const TPair<FString, FString>& Thing);
	/// The outline of what was just placed stays until it has built itself inside it.
	void StartRising();
	void EndRising();
	/// Things that are planned, seen from `Place`.
	void DrawPieces(FSketch& Sketch, TConstArrayView<FfPiece> Pieces, const FTransform& Place, bool bAsLines) const;
	void DrawLine(FSketch& Sketch, TConstArrayView<FVector> Points, const FfBuildable* Kind, bool bAsLines) const;
	void DrawPorts(FSketch& Sketch, const FfBuildable& Kind) const;
	void DrawStanding(FSketch& Sketch, const FStanding& One) const;
	const FfBuildable* Buildable(uint32 List, int32 Id) const;
	TPair<FString, FString> Words(uint32 List, int32 Id) const;

	UPROPERTY()
	TObjectPtr<UInstancedStaticMeshComponent> Rods;
	UPROPERTY()
	TObjectPtr<UInstancedStaticMeshComponent> Planned;
	/// What is in hand. It hangs on the rods and glides with them.
	UPROPERTY()
	FFFOutline Held;
	/// What is still to come, and what is to go.
	UPROPERTY()
	FFFOutline ToCome;
	UPROPERTY()
	FFFOutline ToGo;
	UPROPERTY()
	TArray<FFFOutline> Rising;
	/// Draws them where M_Outline finds their edges, and nowhere else.
	UPROPERTY()
	TObjectPtr<UMaterialInterface> Ghost;
	/// Puts the lines into the picture, while there are any.
	UPROPERTY()
	TObjectPtr<UPostProcessComponent> Lines;
	/// Those of the game, which lives longer than this.
	const TMap<FString, TObjectPtr<UStaticMesh>>* Shapes = nullptr;

	/// By list and number. Its texts and tables live as long as the game.
	TMap<TPair<uint32, int32>, const FfBuildable*> Kinds;
	const FfClient* KindsOf = nullptr;
	TMap<uint32, FStanding> Standing;
	/// Goods on the ground that wait to be taken.
	TSet<uint32> Parcels;

	FFFHandsShown Now;
	double Clock = 0.0;
	double SaidUntil = 0.0;
	/// The number of the last wish to go home, and when the stone is done; 0 for neither.
	uint32 HomeWish = 0;
	double HomeAt = 0.0;
	/// What was opened, until its screen is closed again.
	uint32 Opened = 0;
	/// The item of the ore that the use key last pointed at: gathering goes on when the eyes leave it.
	int32 Dug = -1;
	/// The line about digging, made before the hands are asked; see Digging.
	FString DigLine;
	double OpenedAt = 0.0;
	bool bScreenCame = false;

	/// The number whose key went down and is still down, what was in hand before, and when.
	int32 Pinning = INDEX_NONE;
	TPair<FString, FString> HeldBefore;
	double PinningSince = 0.0;

	/// What a click would place, as it was last drawn; empty when nothing would be placed.
	FSketch LastGhost;
	FTransform LastPlace;
	/// Where the eyes are and look. While they stay on what was just placed, its successor's outline is not drawn.
	FVector EyesNow = FVector::ZeroVector, WayNow = FVector::ForwardVector;
	bool bWatches = false;
	TPair<FString, FString> WatchedHeld;
	FVector WatchedFrom = FVector::ZeroVector, WatchedWay = FVector::ForwardVector;
	/// When a click was last refused, and which way the red sketch shakes then.
	double ShookAt = -1.0;
	FVector ShakeSide = FVector::RightVector;

	/// The sketch glides from place to place instead of jumping along the grid.
	bool bVisible = false;
	/// What is drawn, to draw it again only when it changes.
	TArray<float> Drawn;
	TArray<float> DrawnPlanned;
};
