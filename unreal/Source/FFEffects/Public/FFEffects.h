#pragma once

#include "GameFramework/Actor.h"
#include "FFEffects.generated.h"

class UDirectionalLightComponent;
class UInstancedStaticMeshComponent;
class UMaterialParameterCollection;
class USkyAtmosphereComponent;
class UStaticMeshComponent;
class UTexture2D;

/**
 * Rain and falling leaves around the eye, the smoke and fire of burst flasks, and the numbers that every effect needs:
 * wind, and the light of sun and sky. All of it comes from the running game, so every player sees the same. The meshes
 * and materials are made by Make/effects.py; without them there is no rain, no leaves and no cloud. Sun, moon and air
 * are FFLook's.
 */
UCLASS()
class FFEFFECTS_API AFFEffects : public AActor
{
	GENERATED_BODY()

public:
	AFFEffects();

	virtual void BeginPlay() override;
	virtual void Tick(float DeltaTime) override;

private:
	UStaticMeshComponent* Falling(const TCHAR* Name);
	void LookForLight();
	/** Hands over how high land and roofs are around the eye. */
	void LookForRoofs(const FVector& Eye);
	void Tell(const TCHAR* Name, float Value);
	void Tell(const TCHAR* Name, const FVector& Value);
	/** Draws the clouds of the flasks that have burst. `Time`: the clock `Now` of the materials. */
	void ShowClouds(const struct FfFrame& Frame, float Time);

	/** One cloud as this screen has it: it bursts when it is first seen, and thins once the game no longer tells it. */
	struct FCloud
	{
		FVector At;
		float Wide;
		uint32 Look;
		float Born;
		/** When it was last told, or -1 while it is. */
		float Ended;
	};
	TArray<FCloud> Clouds;

	UPROPERTY()
	TArray<TObjectPtr<UInstancedStaticMeshComponent>> Puffs;

	UPROPERTY()
	TObjectPtr<UMaterialParameterCollection> Air;

	UPROPERTY()
	TObjectPtr<UStaticMeshComponent> Rain;

	UPROPERTY()
	TObjectPtr<UStaticMeshComponent> Leaves;

	UPROPERTY()
	TObjectPtr<UTexture2D> Heights;

	TWeakObjectPtr<UDirectionalLightComponent> Sun;
	TWeakObjectPtr<USkyAtmosphereComponent> Sky;

	double NextLight = 0.0;
	double NextRoofs = 0.0;
	/** The share of forest around the eye, as shown: it changes slowly. */
	float Trees = 0.f;
	float TreesHere = 0.f;
};
