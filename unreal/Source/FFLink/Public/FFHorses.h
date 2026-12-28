#pragma once
#include "CoreMinimal.h"

/// The horses near the eyes, between who knows where they are drawn (FFFactory, together with their carts) and who draws
/// them with bones (FFPeople). Centimetres.
struct FFFHorses
{
	struct FHorse
	{
		/// Of the horse, or of the cart it pulls.
		uint32 Entity = 0;
		FVector At = FVector::ZeroVector;
		/// Degrees.
		double Yaw = 0.0;
		bool bCart = false;
	};
	/// FFFactory fills it with those nearer than `Within`, and leaves them out itself.
	TArray<FHorse> Near;
	/// FFPeople sets it when it has the models. At 0 FFFactory draws them all.
	double Within = 0.0;
	/// The height of the hips of whoever sits on it above the place of the horse, in metres: it goes up and down with the gait.
	TMap<uint32, float> Seats;
	/// Where the reins are tied to its bit, on the left and on the right, from its place and turned with it.
	struct FBit
	{
		FVector Left = FVector::ZeroVector, Right = FVector::ZeroVector;
	};
	TMap<uint32, FBit> Bits;
	/// The rowing boats that are near, by their entity. FFFactory fills it and draws them.
	struct FSkiff
	{
		FVector At = FVector::ZeroVector;
		/// Degrees.
		double Yaw = 0.0;
		/// Where its oars are in their stroke, 0 to 1, and how many strokes they do in a second.
		float Oars = 0.f, Strokes = 0.f;
	};
	TMap<uint32, FSkiff> Skiffs;
};
