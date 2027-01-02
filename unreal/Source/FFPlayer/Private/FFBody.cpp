#include "FFBody.h"

#include "Camera/CameraTypes.h"
#include "Engine/Engine.h"

void UFFEyes::SetBody(double Size)
{
	Near = Size < 1.0 ? float(GNearClippingPlane * Size) : -1.f;
}

void UFFEyes::GetCameraView(float DeltaTime, FMinimalViewInfo& DesiredView)
{
	Super::GetCameraView(DeltaTime, DesiredView);
	DesiredView.PerspectiveNearClipPlane = Near;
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
