#pragma once
#include "CoreMinimal.h"

class AActor;
class UFFLandLooks;
class UFFLinkSubsystem;
class UInstancedStaticMeshComponent;

/// Rocks that come down a slope, with the dust they raise. Where each one is comes from ff_rocks, picture by picture.
class FFFRocks
{
public:
	void Tick(AActor& Land, const UFFLinkSubsystem& Link, const UFFLandLooks& Looks, float Seconds);
	void Clear();

private:
	void Raise(AActor& Land, TConstArrayView<FVector> Where, float Seconds);
	void Settle(AActor& Land);

	/// One for each shape of a boulder.
	TArray<TWeakObjectPtr<UInstancedStaticMeshComponent>> Shown;
	TWeakObjectPtr<UInstancedStaticMeshComponent> Dust;
	/// When each cloud was raised, by the clock of the effects; and whether it still rises.
	TArray<float> Since;
	TArray<bool> Rises;
	int32 NextCloud = 0;
	float Wait = 0.f;
};
