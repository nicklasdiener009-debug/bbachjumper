#pragma once
#include "CoreMinimal.h"
#include "FFLinkSubsystem.h"
#include "GameFramework/Actor.h"
#include "FFSpiders.generated.h"

/// Clockwork spiders out of plain shapes: a brass ball with a wheel on its back, a lens in front and eight legs that
/// go as fast as it does. One that has stopped for good lies tilted with its legs drawn in. The one that the player
/// steers is not drawn: they look out of it.
UCLASS()
class FFPLAYER_API AFFSpiders : public AActor
{
	GENERATED_BODY()

public:
	AFFSpiders();
	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Why) override;

private:
	struct FSpiderShape
	{
		TWeakObjectPtr<USceneComponent> Root, Wheel, Legs[8];
		FVector At = FVector::ZeroVector;
		/// Metres it has gone, for its legs.
		double Way = 0.0;
	};

	void OnFrame(const FfFrame& Frame);
	FSpiderShape Make();

	/// By their number.
	TMap<uint32, FSpiderShape> Spiders;
	FDelegateHandle Listening;
};
