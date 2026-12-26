#pragma once
#include "CoreMinimal.h"

struct FFFWish;

/// What a player does by itself, from Data/act.json: real input, so the real body walks and builds.
struct FFPLAYER_API FFFAct
{
	bool Load();
	/// Everything wished between two moments.
	FFFWish Between(double From, double To) const;
	/// The eyes stay on whoever is armed and nearest.
	bool Faces(double Time) const;

	/// The body goes to the nearest tree and looks at its trunk.
	bool ToTree(double Time) const;
	/// Where to walk to now (`to`): metres east and north of where the first such walk began.
	const FVector2D* WalkTo(double Time) const;
	/// The body walks up to the nearest wild animal and keeps looking at it.
	bool ToBeast(double Time) const;
	/// The screen to open between two moments; empty text closes it, null leaves all as it is.
	const FString* Screen(double From, double To) const;

	double Seconds = 0.0;

private:
	struct FDeed
	{
		double At = 0.0;
		double For = 0.0;
		double Right = 0.0;
		double Forward = 0.0;
		double TurnRight = 0.0;
		double TurnUp = 0.0;
		bool bJump = false;
		bool bSprint = false;
		bool bCrouch = false;
		uint32 Press = 0;
		uint32 Hold = 0;
		int32 Slot = INDEX_NONE;
		/// A sum of FF_STRIKE, FF_GUARD and FF_STEP_ASIDE.
		uint32 Blows = 0;
		bool bThrust = false;
		bool bWeapon = false;
		bool bFace = false;
		bool bToBeast = false;
		bool bToTree = false;
		TOptional<FVector2D> To;
		TOptional<FString> Screen;
	};
	TArray<FDeed> Deeds;
};
