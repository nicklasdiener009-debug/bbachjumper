#pragma once
#include "CoreMinimal.h"

class AActor;
class UFFLandLooks;
class UFFLinkSubsystem;
class UInstancedStaticMeshComponent;
class UMaterialParameterCollection;
class UStaticMesh;

/// The trees and rocks of AFFLand that players have taken down. Hides them where they stood, lets those that go down
/// near the eyes fall or burst, leaves a stump, and puts them back when they have grown again. Which ones are down is
/// ff_fallen's business.
class FFFFelled
{
public:
	/// Metres up at a place in cm, or nothing where there is no land.
	using FHeight = TFunction<TOptional<double>(const FVector&)>;

	/// AFFLand has put up all things of one shape in a square: what is seen, and what throws the shadow, if anything.
	void Stand(FIntPoint Square, UInstancedStaticMeshComponent* Shown, UInstancedStaticMeshComponent* Shade, bool Rock, float Size);
	void Tick(AActor& Land, const UFFLinkSubsystem& Link, const UFFLandLooks& Looks, const FVector& Eyes, const FHeight& Height, float Seconds);
	/// Whether what has its foot there is down, or picked bare if it is a bush: cm on the map, x and z.
	bool IsDown(FIntPoint Foot) const { return Feet.Contains(Foot); }
	/// The feet of what went down or came back at the last Tick.
	TArray<FIntPoint> Changed;
	/// Other land: all that stood on it is gone already.
	void Clear();

private:
	struct FStanding
	{
		TWeakObjectPtr<UInstancedStaticMeshComponent> Seen, Shade;
		bool Rock = false;
		/// The scale of a thing of size 1.
		float Size = 1.f;
	};
	struct FDown
	{
		FVector Foot;
		float Turn = 0.f;
		/// Seconds since it went down, for one that is seen to.
		double Since = 0.0;
		bool Falls = false, Landed = false;
		/// Its trunk is there to be sawn up, so it doesn't sink in yet.
		bool Lies = false;
		FStanding Of;
		int32 Index = INDEX_NONE;
		FTransform Stood;
		/// Degrees from upright at which it comes to rest.
		double Rest = 90.0;
		/// The tree that falls, or the bits of the rock.
		TArray<TWeakObjectPtr<UInstancedStaticMeshComponent>> Parts;
		TWeakObjectPtr<UInstancedStaticMeshComponent> Stump, Dust;
	};

	bool Look(FDown& One) const;
	static void Show(const FDown& One, bool Stands);
	void Begin(AActor& Land, const UFFLandLooks& Looks, FDown& One, const FHeight& Height) const;
	void Move(AActor& Land, FDown& One, const FHeight& Height) const;
	void Raise(AActor& Land, FDown& One) const;
	static void Away(FDown& One);

	TMap<FIntPoint, TArray<FStanding>> Standing;
	/// By the place in mm.
	TMap<FIntVector, FDown> Down;
	TSet<FIntPoint> Feet;
	double Next = 0.0, QuietUntil = 0.0;
	FVector Before = FVector::ZeroVector;
	bool First = true, NewOnes = false;
};
