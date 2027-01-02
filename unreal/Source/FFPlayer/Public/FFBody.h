#pragma once
#include "Camera/CameraComponent.h"
#include "CoreMinimal.h"
#include "GameFramework/Pawn.h"
#include "FFBody.generated.h"

/// Eyes that also see what is close before somebody small.
UCLASS()
class FFPLAYER_API UFFEyes : public UCameraComponent
{
	GENERATED_BODY()

public:
	/// The size of the body that looks, beside a tall one. Nothing nearer than that body's ten centimetres is drawn.
	void SetBody(double Size);

	/// Third person: looks from so far beside the eyes, in the world, in the same direction. Zero is first person.
	/// Others find the tag `FFBehind` on the camera while it does, and then draw the own body.
	void SetBehind(const FVector& Out);

	virtual void GetCameraView(float DeltaTime, FMinimalViewInfo& DesiredView) override;

private:
	/// Centimetres; below 0 it is the engine's own.
	float Near = -1.f;
	FVector Behind = FVector::ZeroVector;
};

/// The player's own eyes. Has no movement of its own: the Rust library says where it is.
UCLASS()
class FFPLAYER_API AFFBody : public APawn
{
	GENERATED_BODY()

public:
	AFFBody();

	UPROPERTY(VisibleAnywhere, Category = "Factory fighter")
	TObjectPtr<UFFEyes> Camera;
};
