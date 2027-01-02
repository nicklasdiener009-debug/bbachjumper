#pragma once
#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include <vector>

#include "FFPeople.generated.h"

class UCameraComponent;
class UMaterialInterface;
class USceneComponent;
class USkeletalMesh;
class USkeletalMeshComponent;
class UStaticMesh;
class UInstancedStaticMeshComponent;
class UStaticMeshComponent;
class UPointLightComponent;
class UFFLinkSubsystem;
struct FFHeldTool;
struct FFPlates;
struct FFWornArm;
struct FfBody;
struct FfFrame;
struct FfTool;
namespace FFToolParts
{
	struct Stuff;
}
namespace FFPerson
{
	enum class Does : uint32_t;
	struct ArmWork;
	struct Fighting;
	struct Place;
}

/// Everybody who isn't fighting, and the own player's arms. Make/people.py makes what it draws with.
/// It decides nothing: where people are and what they do comes from the library.
UCLASS()
class FFPEOPLE_API AFFPeople : public AActor
{
	GENERATED_BODY()

public:
	AFFPeople();
	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Why) override;
	virtual void Tick(float DeltaTime) override;

	/// Null while there is none.
	static AFFPeople* Of(const UWorld* World);

	/// Somebody else draws this player from now on, such as the one who draws fighters, or no longer.
	void Hide(uint32 Player, bool bByOthers);

	/// Whether there is a pack to draw bodies with.
	bool Draws() const { return !Meshes.IsEmpty(); }

private:
	struct FInside;
	struct FPerson;

	bool Load();
	void OnFrame(const FfFrame& Frame);
	USkeletalMeshComponent* NewBody(USkeletalMesh* Mesh);
	/// Something that is worn over a body and moves with it. Hidden.
	USkeletalMeshComponent* NewWorn(USkeletalMeshComponent* Body);
	UStaticMeshComponent* NewTool();
	/// What is drawn for an item in somebody's hand, or null.
	UStaticMesh* InHand(const UFFLinkSubsystem& Link, int32 Item);
	/// A part of a tool by its name, or null while the pack has none.
	UStaticMesh* ToolPart(const FString& Name);
	/// The parts of a tool that is put together from some; `Made` is null for a plain one. False: it isn't such goods.
	bool PutTogether(const UFFLinkSubsystem& Link, int32 Item, const FfTool* Made, FFHeldTool& Out);
	void PaintTool(UStaticMeshComponent* On, UStaticMesh* Mesh, const FFToolParts::Stuff& Stuff, uint32 Known);
	/// Shows it in the hand that this component is in.
	void ShowTool(UStaticMeshComponent* Tool, const FFHeldTool& Held_);
	void FollowTools();
	FTransform RodInHand(const std::vector<FFPerson::Place>& Bones) const;
	void Learn(const UFFLinkSubsystem& Link);
	void Remember(const FfFrame& Frame);
	/// Weapons stick for a moment in what they meet, and who is struck jerks away.
	void FeelBlows(const FfFrame& Frame);
	int32 TakeBody();
	void Leave(FPerson& One);
	/// The mesh of a weapon as the fight rules count them, or null for fists.
	UStaticMesh* Weapon(uint32 Which) const;
	/// Puts the weapon of somebody who fights into the hand, of what it is made: its metal, its length, and in `Extra` the
	/// shield, the arrow on the string or the fitting. `Bones` are those of the body.
	void Arm(UStaticMeshComponent* Tool, UStaticMeshComponent* Extra, const FFPerson::Fighting& Is, const std::vector<FFPerson::Place>& Bones);
	/// Gives metal, handle and wrap of a weapon, or shell and cloth of armour, the colours of what they are made of: places in
	/// the list of `Paint`, 0 is as the mesh has it. `Mesh` is what the component shows now.
	/// Where the thing is that somebody makes or picks up, small enough for the hands.
	FTransform ThingInHand(const UStaticMesh* Mesh, FFPerson::Does What, const std::vector<FFPerson::Place>& Bones) const;
	void Paint(UMeshComponent* On, const UObject* Mesh, uint32 Metal, uint32 Handle = 0, uint32 Cloth = 0, uint32 Worn = 0);
	/// The same for a piece of armour of this tier. `State` is how worn it is, see `FFPerson::Fighting::Plates`.
	void PaintShell(UMeshComponent* On, const UObject* Mesh, uint32 Tier, uint32 Shell, uint32 State);
	/// The models of what falls off armour.
	void FindPlates();
	/// Hides what is gone of a piece of armour. Without a mesh the component shows everything again, for what isn't armour.
	void ShowPlates(USkeletalMeshComponent* Piece, const USkeletalMesh* Mesh, uint32 State);
	/// Lets fall what came off since `Known`.
	void LosePlates(const UFFLinkSubsystem& Link, FFPlates& Known, const FFPerson::Fighting& Wears, const FVector& Feet, const FQuat& Stands, double Size, const std::vector<FFPerson::Place>& Bones);
	void MoveFallen(float Time);
	/// The models of the tool arm.
	void FindToolArm();
	/// Shows the tool arm of somebody who stands at `Stands` in the world: attached to their body `On`, or, without one,
	/// before the own eyes. `Back` takes the worker at rest to where the upper back is.
	void DrawToolArm(const UFFLinkSubsystem& Link, FFWornArm& Worn, const FFPerson::ArmWork& Is, const FFPerson::Place& Back, const FTransform& Stands, USceneComponent* On, float Time);
	void DrawOwnToolArm(const UFFLinkSubsystem& Link, const FfFrame& Frame, const UCameraComponent* Camera, float Time);
	void DropToolArm(FFWornArm& Worn);
	/// The team's cloth, and the armour that somebody who fights wears.
	void Dress(FPerson& One, const FfBody& Is, const FFPerson::Fighting* Wears, bool bNear);
	/// The body with its cap or without it, and the colours of skin and clothes.
	void Undress(FPerson& One, uint32 Look, bool bHeadwear);
	/// A piece of `Folk`, or none, in a dye.
	void Wear(USkeletalMeshComponent* Piece, int32 Which, uint32 Dye);
	/// Hat, cape, skirt and so on, in their dyes.
	void DressVillager(FPerson& One, const FfBody& Is);
	/// Skin and clothes as somebody chose them, `FfBody.look`.
	void Tone(USkeletalMeshComponent* Body, uint32 Look);
	void Draw(const UFFLinkSubsystem& Link, const FfFrame& Frame, float Time);
	void AddVillagers(const UFFLinkSubsystem& Link, const FfFrame& Frame, const FVector& From, TArray<FfBody>& To) const;
	/// The own player, while they look at themselves from behind: the camera then has the tag `FFBehind`.
	void AddSelf(const FfFrame& Frame, TArray<FfBody>& To) const;
	void AddLineup(const UFFLinkSubsystem& Link, const FfFrame& Frame, TArray<FfBody>& To);
	/// Made-up players who go the ways of FFRoutes.h before the camera. Only with -FFRoutes.
	void AddWalkers(const UFFLinkSubsystem& Link, const FfFrame& Frame, TArray<FfBody>& To);
	/// Where it stands, metres east and north.
	TOptional<FVector2D> Lineup;
	void DrawArms(const UFFLinkSubsystem& Link, const FfFrame& Frame, float Time);
	void MakeRipples();
	void DrawRipples(const FfFrame& Frame, const FVector& From, float Time);

	/// Near, farther, far.
	UPROPERTY() TArray<TObjectPtr<USkeletalMesh>> Meshes;
	UPROPERTY() TArray<TObjectPtr<UStaticMesh>> HandTools;
	/// Longsword, axe, mace, dagger, none for fists, bow, the sword beside a shield, gale, frost and ember staff.
	UPROPERTY() TArray<TObjectPtr<UStaticMesh>> Weapons;
	/// Counterweight, heavy, broad.
	UPROPERTY() TArray<TObjectPtr<UStaticMesh>> Fittings;
	UPROPERTY() TObjectPtr<UStaticMesh> Shield;
	UPROPERTY() TObjectPtr<UStaticMesh> Arrow;
	/// Takes the colour of a metal. Null when the pack is older.
	UPROPERTY() TObjectPtr<UMaterialInterface> Metals;
	/// The same with scratches, dents and dirt, for armour. Null when the pack is older.
	UPROPERTY() TObjectPtr<UMaterialInterface> WornMetals;
	/// In the order of `FFPerson::LoosePlates`, null when the pack is older; and those that fell off somebody.
	UPROPERTY() TArray<TObjectPtr<UStaticMesh>> LoosePlates;
	UPROPERTY() TArray<TObjectPtr<UStaticMeshComponent>> Fallen;
	/// The tool arm: frame, upper, fore, hook, cable, claw, finger, drill, bit, null when the pack is older; and the pieces of
	/// all who wear one, in sets.
	UPROPERTY() TArray<TObjectPtr<UStaticMesh>> ArmModels;
	UPROPERTY() TArray<TObjectPtr<UStaticMeshComponent>> ArmPieces;
	/// The team's cloth: the kerchief of work clothes, and on the left hip over armour.
	UPROPERTY() TArray<TObjectPtr<USkeletalMeshComponent>> Sashes;
	UPROPERTY() TObjectPtr<USkeletalMesh> Kerchief;
	UPROPERTY() TObjectPtr<USkeletalMesh> HipCloth;
	/// The bodies without their cap, for those who wear something on the head; or null.
	UPROPERTY() TArray<TObjectPtr<USkeletalMesh>> Bares;
	/// The bodies of players with another face than the worker, without the cap, in the order of `FFLook`; or null.
	UPROPERTY() TArray<TObjectPtr<USkeletalMesh>> OtherFaces;
	/// What the Smith and then the Millwright wear, `GuildParts` for each, in the order of `GuildNames`; or null.
	UPROPERTY() TArray<TObjectPtr<USkeletalMesh>> Guild;
	/// The bodies of villagers, a man, a woman and an old man; or null.
	UPROPERTY() TArray<TObjectPtr<USkeletalMesh>> VillageBodies;
	/// What villagers wear, in the order of `FFVillage::Folk`; null when the pack has none.
	UPROPERTY() TArray<TObjectPtr<USkeletalMesh>> Folk;
	/// The clockwork guard of a ruin, one body at every distance; or null.
	UPROPERTY() TObjectPtr<USkeletalMesh> Guard;
	/// The body of a clockwork apprentice, or null.
	UPROPERTY() TObjectPtr<USkeletalMesh> Apprentice;
	/// Padded, riveted and plate, each for head, body and limbs; and what each body has on, three a body.
	UPROPERTY() TArray<TObjectPtr<USkeletalMesh>> Armour;
	UPROPERTY() TArray<TObjectPtr<USkeletalMeshComponent>> Worn;
	/// The beard of each body, hidden for most.
	UPROPERTY() TArray<TObjectPtr<USkeletalMeshComponent>> Beards;
	/// By item, as far as somebody held it. Null when the pack has none.
	UPROPERTY() TMap<int32, TObjectPtr<UStaticMesh>> Held;
	/// Heads, hafts and bindings of tools by their names, null when the pack has none.
	UPROPERTY() TMap<FString, TObjectPtr<UStaticMesh>> ToolParts;
	/// Bodies with what they hold in the right hand; those that nobody uses are hidden.
	UPROPERTY() TArray<TObjectPtr<USkeletalMeshComponent>> Bodies;
	UPROPERTY() TArray<TObjectPtr<UStaticMeshComponent>> Tools;
	/// One a body, see Arm.
	UPROPERTY() TArray<TObjectPtr<UStaticMeshComponent>> Extras;
	UPROPERTY() TObjectPtr<USkeletalMeshComponent> Arms;
	UPROPERTY() TObjectPtr<UStaticMeshComponent> ArmsTool;
	UPROPERTY() TObjectPtr<UStaticMeshComponent> ArmsExtra;
	/// From the own hands to the bit of the horse they ride, left and right.
	UPROPERTY() TArray<TObjectPtr<UStaticMeshComponent>> Reins;
	/// The gleam of a stolen key part: whoever carries one is seen from afar, also in the dark.
	UPROPERTY() TObjectPtr<UPointLightComponent> Gleam;
	/// Rings on the water, or null when the effects are not made.
	UPROPERTY() TObjectPtr<UInstancedStaticMeshComponent> Ripples;
	TWeakObjectPtr<UCameraComponent> Eyes;
	TSharedPtr<FInside> In;
	TSet<uint32> Hidden;
	FDelegateHandle Listening;
	bool bOrdered = false;
};
