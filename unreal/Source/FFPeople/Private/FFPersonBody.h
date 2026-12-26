#pragma once
#include "Animation/AnimInstance.h"
#include "CoreMinimal.h"
#include "FFMoves.h"
#include <string>
#include "FFPersonBody.generated.h"

class USkeletalMesh;
struct FReferenceSkeleton;

/// From the space of a body in our models (x left, y up, z forward, metres) to Unreal's import of it, which faces +Y.
namespace FFPersonSpace
{
	inline FVector To(const FFPerson::Vec& V) { return FVector(V.X, V.Z, V.Y) * 100.0; }
	inline FQuat To(const FFPerson::Quat& Q) { return FQuat(-Q.X, -Q.Z, -Q.Y, Q.W).GetNormalized(); }
	inline FTransform To(const FFPerson::Place& P) { return FTransform(To(P.R), To(P.P)); }
	/// The turn that makes a body look along a yaw.
	inline FQuat Facing(double Yaw) { return FRotator(0.0, Yaw - 90.0, 0.0).Quaternion(); }
}

/// Shows on a skeleton what FFPersonPose worked out: gives Unreal every bone as it is.
UCLASS(Transient, NotBlueprintable)
class UFFPersonBody : public UAnimInstance
{
	GENERATED_BODY()

public:
	/// In the space of the component, in the order of the mesh. Empty: at rest.
	TArray<FTransform> Bones;

protected:
	virtual FAnimInstanceProxy* CreateAnimInstanceProxy() override;
};

/// A bone's name in small letters, as all of ours are written. The packaged game keeps one spelling per name for
/// everybody: our "head" comes back as the engine's "Head".
std::string FFBoneName(const FReferenceSkeleton& Skeleton, int32 Bone);

/// How the bones of one mesh belong to those of the movements.
struct FFFPersonSuit
{
	bool Load(const FFPerson::Moves& Moves, const USkeletalMesh& Mesh);
	/// The whole skeleton for UFFPersonBody.
	void Fill(const std::vector<FFPerson::Place>& Joints, TArray<FTransform>& Out) const;

private:
	/// For each bone of the mesh its number in the movements, or -1, and what is between the two turns at rest.
	TArray<int32> From;
	TArray<FTransform> Between;
	/// Beside the parent, at rest, for bones that the movements don't know.
	TArray<FTransform> Rest;
	TArray<int32> Above;
};
