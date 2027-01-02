#pragma once
#include "CoreMinimal.h"
#include "GameFramework/Actor.h"

#include "FFSkins.generated.h"

class UFFLinkSubsystem;
class UMaterialInterface;
class UStaticMeshComponent;
struct FfFrame;

/// Draws the skins that Hedgeweavers lay over workshops, from ff_skin and FFSkinShape.h. Nothing here stops anybody:
/// who walks on a skin is decided in the client core.
UCLASS()
class FFLOOK_API AFFSkins : public AActor
{
	GENERATED_BODY()

public:
	AFFSkins();

	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Reason) override;

private:
	struct FView
	{
		TWeakObjectPtr<UStaticMeshComponent> Drawn;
		uint32 Change = 0;
		int32 Part = 0;
		int32 Level = -1;
	};

	void OnFrame(const FfFrame& Frame);
	/// A few times a second is enough for something that grows slowly. `Eye` is in the world.
	void Show(const UFFLinkSubsystem& Link, const FVector& Eye, double Now);
	void Drop(uint32 Loom);

	UPROPERTY()
	TObjectPtr<UMaterialInterface> Material;

	/// By the entity of the loom.
	TMap<uint32, FView> Views;
	const void* Game = nullptr;
	double Next = 0.0;
	FDelegateHandle Listening;
};
