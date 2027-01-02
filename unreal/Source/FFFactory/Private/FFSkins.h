#pragma once
#include "CoreMinimal.h"

class AActor;
class UFFLinkSubsystem;
class UMaterialInterface;
class UStaticMeshComponent;

/// Draws the skins that Hedgeweavers lay over workshops, from ff_skin and FFSkinShape.h. The components belong to the
/// actor, which keeps them alive. Nothing here stops anybody: who walks on a skin is decided in the client core.
class FFFSkins
{
public:
	/// A few times a second is enough for something that grows slowly. `Eye` is in the world.
	void Show(AActor& Owner, const UFFLinkSubsystem& Link, UMaterialInterface* Material, const FVector& Eye, double Now);

private:
	struct FView
	{
		TWeakObjectPtr<UStaticMeshComponent> Drawn;
		uint32 Change = 0;
		int32 Part = 0;
		int32 Level = -1;
	};

	void Drop(uint32 Loom);

	/// By the entity of the loom.
	TMap<uint32, FView> Views;
	const void* Game = nullptr;
	double Next = 0.0;
};
