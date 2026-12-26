#pragma once
#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "FFAnimals.generated.h"

class UPrimitiveComponent;
class USkeletalMesh;
class UStaticMesh;
struct FfFrame;

/// Sheep in the pasture, geese in their pen, dogs at the kennel, those of the villages and farmsteads, the game in the wild, and
/// the horses near the eyes.
/// Each is one skin on bones that FFBeast moves; without the pack a plain ball stands for it. Only to look at.
UCLASS()
class FFPEOPLE_API AFFAnimals : public AActor
{
	GENERATED_BODY()

public:
	AFFAnimals();
	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Why) override;
	virtual void Tick(float DeltaTime) override;

private:
	struct FInside;
	struct FYard;
	struct FBeast;
	struct FWild;

	void OnFrame(const FfFrame& Frame);
	void Settle();
	void Load();
	void Fill(FYard& Yard);
	void Empty(FYard& Yard);
	/// `Kind` as FFBeast counts them.
	void Make(FBeast& Beast, int32 Kind, uint32 Seed, double Size);
	void Remove(FBeast& Beast);
	/// Where it is now, in centimetres and degrees.
	void Move(FBeast& Beast, const FVector& At, double Yaw, float Time, float Graze, bool bAlert, double LookAt, bool bFalls, bool bOnLand, float Rest = 0.f, float Growls = 0.f, bool bWound = true);
	void DrawHorses(class UFFLinkSubsystem& Link, const FfFrame& Frame, const FVector& Eyes, float Time);
	void DrawClockworks(const FfFrame& Frame, const FVector& Eyes, float Time);
	uint32 NearestKennel(const FVector& At) const;
	void DrawWild(const FfFrame& Frame, const FVector& Eyes, float Time);

	UPROPERTY() TObjectPtr<UStaticMesh> Ball;
	UPROPERTY() TArray<TObjectPtr<USkeletalMesh>> Meshes;
	/// Everything made, so that it is not collected.
	UPROPERTY() TArray<TObjectPtr<UPrimitiveComponent>> Parts;
	TSharedPtr<FInside> In;
	FDelegateHandle Listening;
};
