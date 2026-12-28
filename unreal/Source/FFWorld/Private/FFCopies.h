#pragma once
#include "CoreMinimal.h"
#include "HAL/IConsoleManager.h"

class AActor;
class UInstancedStaticMeshComponent;
class UStaticMesh;

/// How much of the small growth is put up, and how the water is drawn. A slower computer leaves some away;
/// make.py costs changes these while the game runs, to see what each costs.
struct FFFSpare
{
	/// The share of the plants, how far they reach, and whether they may throw shadows.
	float Plants = 1.f, Reach = 1.f;
	bool Shadows = true;
	/// Trees throw the shadow of a simpler shape.
	bool SimpleShades = false;
	/// Water that nobody looks into, but that costs hardly more than ground.
	bool PlainWater = false;
	/// The small things that only make the land look lived in.
	bool Clutter = true;
	/// How far off things are seen to move in the wind, 1 as made; at 0 nothing moves.
	float Wind = 1.f;

	/// By ff.Land.Wind, ff.Land.Clutter, ff.Land.Plants, ff.Land.Reach, ff.Land.PlantShadows, ff.Land.SimpleShades and
	/// ff.Land.PlainWater.
	static FFFSpare Now();
	/// Calls once after any setting changed.
	static FConsoleVariableSinkHandle Listen(FConsoleCommandDelegate Then);
	bool operator==(const FFFSpare& Other) const = default;

	/// Whether the plant with this number stays. The same ones every time, and less leaves away only more of them.
	bool Keeps(uint32 Number) const;
	/// Fewer plants are a little larger, or the ground shows through.
	double Size() const;
};

/// Many copies of one shape in one go.
struct FFFCopies
{
	/// Copies are grouped by squares of this many cm, so that whole groups out of sight cost nothing.
	static constexpr double Square = 102400.0;

	TArray<FTransform> Places;
	/// As many as places, or none.
	TArray<FVector3f> Tints;
	/// In cm; 0 is as far as it is seen.
	float Reach = 0.f;
	bool Shadow = true;
	/// Up to so many cm it moves in the wind; 0 never.
	float Sway = 0.f;
	/// Leaves and stalks. The rough shapes that Lumen's light runs into are closed: a crown would let none through.
	bool Leafy = false;
	/// Single copies may be moved later.
	bool Moves = false;
	/// A simpler shape that is never seen, but may throw the shadow instead.
	UStaticMesh* Shade = nullptr;

	/// Lets all that stands with a second shape throw the shadow of that, or its own.
	static void SwitchShades(const AActor* Owner, bool Simple);

	/// `Throws` gets the copies that throw the shadow instead, if there are any.
	UInstancedStaticMeshComponent* PutUp(AActor* Owner, UStaticMesh* Shape, UInstancedStaticMeshComponent** Throws = nullptr) const;

private:
	UInstancedStaticMeshComponent* Add(AActor* Owner, UStaticMesh* Shape, bool OnlyShade) const;
};
