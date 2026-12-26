#include "FFPersonBody.h"

#include "Animation/AnimInstanceProxy.h"
#include "Animation/AnimNodeBase.h"
#include "Engine/SkeletalMesh.h"
#include "FFInside.h"

namespace
{
	/// The same as for the fighters (FFFighterBody of the module FFCombat).
	struct FPersonProxy : public FAnimInstanceProxy
	{
		explicit FPersonProxy(UAnimInstance* Of) : FAnimInstanceProxy(Of) {}

		virtual void PreUpdate(UAnimInstance* Of, float DeltaSeconds) override
		{
			FAnimInstanceProxy::PreUpdate(Of, DeltaSeconds);
			Bones = CastChecked<UFFPersonBody>(Of)->Bones;
		}

		virtual bool Evaluate(FPoseContext& Output) override
		{
			Output.ResetToRefPose();
			const FBoneContainer& Known = Output.Pose.GetBoneContainer();
			for (const FCompactPoseBoneIndex Bone : Output.Pose.ForEachBoneIndex())
			{
				const int32 Me = Known.MakeMeshPoseIndex(Bone).GetInt();
				const FCompactPoseBoneIndex Above = Known.GetParentBoneIndex(Bone);
				if (Bones.IsValidIndex(Me) && Above.GetInt() != INDEX_NONE)
				{
					Output.Pose[Bone] = Bones[Me].GetRelativeTransform(Bones[Known.MakeMeshPoseIndex(Above).GetInt()]);
				}
				else if (Bones.IsValidIndex(Me))
				{
					Output.Pose[Bone] = Bones[Me];
				}
			}
			return true;
		}

		TArray<FTransform> Bones;
	};
}

FAnimInstanceProxy* UFFPersonBody::CreateAnimInstanceProxy()
{
	return new FPersonProxy(this);
}

std::string FFBoneName(const FReferenceSkeleton& Skeleton, int32 Bone)
{
	return TCHAR_TO_UTF8(*Skeleton.GetBoneName(Bone).ToString().ToLower());
}

bool FFFPersonSuit::Load(const FFPerson::Moves& Moves, const USkeletalMesh& Mesh)
{
	const FReferenceSkeleton& Skeleton = Mesh.GetRefSkeleton();
	Rest = Skeleton.GetRefBonePose();
	TArray<FTransform> Whole = Rest;
	int32 Known = 0;
	for (int32 I = 0; I < Rest.Num(); ++I)
	{
		Above.Add(Skeleton.GetParentIndex(I));
		if (Above[I] != INDEX_NONE)
		{
			Whole[I] = Rest[I] * Whole[Above[I]];
		}
		From.Add(Moves.Find(FFBoneName(Skeleton, I)));
		// However the import turned the bones: only what changes against the rest is handed on.
		Between.Add(From[I] < 0 ? FTransform::Identity : Whole[I] * FFPersonSpace::To(Moves.Rest[From[I]]).Inverse());
		Known += From[I] >= 0;
	}
	for (size_t I = 0; I < Moves.Bones.size(); ++I)
	{
		if (!From.Contains(int32(I)))
		{
			UE_LOG(LogFFPeople, Warning, TEXT("%s has no bone %s"), *Mesh.GetName(), UTF8_TO_TCHAR(Moves.Bones[I].Name.c_str()));
		}
	}
	return Known == int32(Moves.Bones.size());
}

void FFFPersonSuit::Fill(const std::vector<FFPerson::Place>& Joints, TArray<FTransform>& Out) const
{
	Out.SetNum(Rest.Num());
	for (int32 I = 0; I < Rest.Num(); ++I)
	{
		Out[I] = From[I] >= 0 ? Between[I] * FFPersonSpace::To(Joints[From[I]]) : Above[I] == INDEX_NONE ? Rest[I] : Rest[I] * Out[Above[I]];
	}
}
