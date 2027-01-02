#pragma once

#include "FFFires.h"
#include "GameFramework/Actor.h"
#include "FFFactory.generated.h"

class FFFSkins;
class UFFFactoryModels;
class UInstancedStaticMeshComponent;
class UMaterialInterface;
class UMaterialParameterCollection;
class UPointLightComponent;
class USceneComponent;
class UStaticMesh;
struct FfBatch;
struct FfDraw;
struct FfFrame;
struct FfGood;
struct FfRow;

/** All copies of one model in one square of land. */
USTRUCT()
struct FFFBatchView
{
	GENERATED_BODY()

	/** None while the square is far: then its copies are in an FFFFarView. */
	UPROPERTY()
	TObjectPtr<UInstancedStaticMeshComponent> Copies;
	/** Where the copies stand from the square's corner, and four numbers for each. */
	TArray<FTransform> Places;
	TArray<float> Numbers;
	/** The square, for how far away it is. */
	FIntPoint Square = FIntPoint::ZeroValue;
	/** Its parts move in its shadow too. */
	bool bShadowMoves = true;
	bool bMachine = false;
	bool bEffect = false;
	bool bFar = false;
};

/** All copies of one model in many far squares together. Each group costs the graphics chip time for every level and
 *  material, however little is in it. */
USTRUCT()
struct FFFFarView
{
	GENERATED_BODY()

	UPROPERTY()
	TObjectPtr<UInstancedStaticMeshComponent> Copies;
	/** Its squares, by their number in Batches. */
	TSet<uint64> Squares;
	enum class ENeeds : uint8 { Nothing, Numbers, Places, PlacesNow } Needs = ENeeds::Nothing;
	void Ask(ENeeds What) { Needs = FMath::Max(Needs, What); }
};

/** All goods of one item. Has more copies than are used; those left over have size 0. */
USTRUCT()
struct FFFPileView
{
	GENERATED_BODY()

	UPROPERTY()
	TObjectPtr<UInstancedStaticMeshComponent> Copies;

	TArray<FTransform> Now;
	TArray<FTransform> Before;
	/** The heat each copy was given last. */
	TArray<float> Hot;
	int32 Used = 0;
};

/** All horses or carts of one model, in the same way. */
USTRUCT()
struct FFFMovedView
{
	GENERATED_BODY()

	UPROPERTY()
	TObjectPtr<UInstancedStaticMeshComponent> Copies;

	TArray<FTransform> Now;
	TArray<FTransform> Before;
	int32 Used = 0;
	int32 Count = 0;
};

/** Everything of one size: what was built, or the land's own things. Inside it a centimetre is one of a builder there, so
 *  that distances, shadows and levels of detail look the same at every size; only its root is smaller than the world. */
USTRUCT()
struct FFFSizedView
{
	GENERATED_BODY()

	UPROPERTY()
	TObjectPtr<USceneComponent> Root;

	/** By kind, model, and the square's place east and north, in one number. */
	UPROPERTY()
	TMap<uint64, FFFBatchView> Batches;

	/** In the same way, by the place of the large square. */
	UPROPERTY()
	TMap<uint64, FFFFarView> Fars;

	/** By item, and whether they throw a shadow: only those near by do. */
	UPROPERTY()
	TMap<uint64, FFFPileView> Piles;

	/** By model. */
	UPROPERTY()
	TMap<uint32, FFFMovedView> Moved;

	/** Every fire that burns, by its square. */
	TMap<FIntPoint, TArray<FVector>> Burning;
	/** FfDraw.scale, 0 before the first list, and its nought in squares north and east. */
	int32 Scale = 0;
	FIntPoint Origin = FIntPoint::ZeroValue;
	/** The eye, from the root and in its centimetres. */
	FVector Seen = FVector::ZeroVector;
	FIntPoint ShadowsFor = FIntPoint(MIN_int32, MIN_int32);
	int32 ShadowsWithin = -1;
	bool bNewBatches = false;
};

/**
 * Draws a factory from the lists of the client core. It decides nothing: which model stands where,
 * what moves and how is all in FfDraw. Machines and belts cost nothing here until they change,
 * because their material moves them.
 */
UCLASS()
class FFFACTORY_API AFFFactory : public AActor
{
	GENERATED_BODY()

public:
	AFFFactory();

	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Reason) override;
	/** Only runs with -FFFactorySample. */
	virtual void Tick(float DeltaTime) override;

	/** Once for every picture, with what ff_draw gave for it. */
	void Show(const FfDraw& Draw, const FVector& From);

	/** Fires that light up what is around them; the nearest ones. The others only glow. */
	UPROPERTY(EditAnywhere, Category = "Factory")
	int32 MostLights = 16;

private:
	/// Gives the models by name to everyone who draws, such as the hands for what they are about to build.
	void TellShapes() const;
	/** What Hedgeweavers have woven over workshops, and what it is made of. */
	TSharedPtr<FFFSkins> Skins;
	UPROPERTY()
	TObjectPtr<UMaterialInterface> SkinLook;
	void OnFrame(const FfFrame& Frame);
	FVector Eye() const;
	/** The text id behind the number of an item. */
	FString ItemName(uint32 Item) const;
	/** One of the two lists of a picture. */
	void ShowList(FFFSizedView& In, const FfDraw& Draw);
	/** Takes away all that is in it. */
	void Drop(FFFSizedView& In);
	void ShowBatch(FFFSizedView& In, const FfBatch& Batch, const FfRow* Rows);
	void ShowGoods(FFFSizedView& In, const FfDraw& Draw);
	void ShowPile(FFFSizedView& In, uint32 Item, bool bShadow, TConstArrayView<const FfGood*> Goods);
	void ShowMoved(FFFSizedView& In, const FfDraw& Draw);
	void ShowLights(const FVector& From, float Clock);
	void SetClock(float Clock);
	/** Unreal draws a shadow anew for every picture in which its thing moves. Only near machines are worth that. Far squares stand still and are drawn together. */
	void SortByDistance(FFFSizedView& In);
	bool IsFar(const FFFBatchView& View, const FVector& From) const;
	/** Gives a near square copies of its own. */
	void PutUp(FFFSizedView& In, uint64 Key, FFFBatchView& View);
	void FillFar(FFFSizedView& In, uint64 Key, FFFFarView& View);
	UInstancedStaticMeshComponent* NewCopies(FFFSizedView& In, UStaticMesh* Mesh, const FVector& At, int32 Numbers);
	UStaticMesh* MeshOf(uint32 Kind, uint32 Model) const;
	bool IsCalled(uint32 Model, const TCHAR* Name) const;

	UPROPERTY()
	TObjectPtr<UFFFactoryModels> Models;

	/** What machines give off, by its FF_DRAW_ number. Made by Make/effects.py. */
	UPROPERTY()
	TMap<uint32, TObjectPtr<UStaticMesh>> Effects;

	/** Numbers for all effects; this one keeps the clock of the machines in it. */
	UPROPERTY()
	TObjectPtr<UMaterialParameterCollection> Air;

	/** What was built, and in a world with a scale the land's own things. In every other they are in the first too. */
	UPROPERTY()
	FFFSizedView Built;
	UPROPERTY()
	FFFSizedView Land;

	UPROPERTY()
	TArray<TObjectPtr<UPointLightComponent>> Lights;
	/** Which fire each of them is at. */
	FFFires::Lights Shining;

	/** Items that were looked for and have no model, each told once. */
	TSet<uint32> Unknown;

	FDelegateHandle Listening;
	float LastClock = 0.f;
	FVector Seen = FVector::ZeroVector;
	double SampleTime = 0.0;
};
