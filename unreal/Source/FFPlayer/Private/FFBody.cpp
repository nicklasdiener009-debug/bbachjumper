#include "FFBody.h"

#include "Camera/CameraTypes.h"
#include "Engine/Engine.h"

void UFFEyes::SetBody(double Size)
{
	Near = Size < 1.0 ? float(GNearClippingPlane * Size) : -1.f;
}

void UFFEyes::SetBehind(const FVector& Out)
{
	Behind = Out;
	const FName Tag(TEXT("FFBehind"));
	if (Out.IsZero())
	{
		ComponentTags.Remove(Tag);
	}
	else
	{
		ComponentTags.AddUnique(Tag);
	}
}

void UFFEyes::GetCameraView(float DeltaTime, FMinimalViewInfo& DesiredView)
{
	Super::GetCameraView(DeltaTime, DesiredView);
	DesiredView.PerspectiveNearClipPlane = Near;
	DesiredView.Location += Behind;
}

AFFBody::AFFBody()
{
	Camera = CreateDefaultSubobject<UFFEyes>(TEXT("Camera"));
	RootComponent = Camera;
	// 62 degrees from top to bottom on a 16:9 screen.
	Camera->SetFieldOfView(93.8f);
	Camera->bConstrainAspectRatio = false;
	Camera->bUsePawnControlRotation = false;
	bUseControllerRotationYaw = false;
	SetActorEnableCollision(false);
}
