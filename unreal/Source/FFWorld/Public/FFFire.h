#pragma once
#include "CoreMinimal.h"

class AActor;
class UFFLinkSubsystem;
class UInstancedStaticMeshComponent;
class UMaterialInstanceDynamic;
class UPointLightComponent;
class UTexture2D;

/// Grass that burns: flames, the smoke over them and their light, and the ground that is black afterwards. Which squares
/// burn comes from ff_burnt, picture by picture.
class FFFFire
{
public:
	using FHeight = TFunctionRef<TOptional<double>(const FVector&)>;
	/// Gives the squares, in cm, where another share of the grass stands than in the picture before.
	TArray<FBox2D> Tick(AActor& Land, const UFFLinkSubsystem& Link, UMaterialInstanceDynamic* Soil, FHeight Height, float Seconds);
	void Clear();
	/// How burnt the ground is at a place, 0 to 1, going over from square to square.
	float Black(const FVector& Foot) const;

private:
	struct FSquare
	{
		float Black = 0.f, Heat = 0.f;
		/// The share of the grass that is gone, in steps, as it was last put up.
		int32 Step = 0;
		/// Where its flames stand, -1 while it doesn't burn.
		int32 Slot = -1;
		bool Seen = true;
	};
	UInstancedStaticMeshComponent* PutUp(AActor& Land, const TCHAR* Name, int32 Count) const;
	bool Ready(AActor& Land);
	void Light(AActor& Land, float Seconds);
	void Paint(UMaterialInstanceDynamic* Soil);

	TMap<FIntPoint, FSquare> Squares;
	TWeakObjectPtr<UInstancedStaticMeshComponent> Flames, Smoke;
	TWeakObjectPtr<UPointLightComponent> Glow;
	TWeakObjectPtr<UTexture2D> Ground;
	/// Room for the flames and the smoke of a square, and for how many seconds more its smoke drifts off after the fire.
	struct FSlot
	{
		float Until = 0.f;
		bool Used = false;
	};
	TArray<FSlot> Slots;
	bool Painted = false;
	float Flicker = 0.f;
};
