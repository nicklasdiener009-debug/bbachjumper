#pragma once
#include "CoreMinimal.h"
#include "FFMood.h"
#include "GameFramework/Actor.h"
#include "FFSky.generated.h"

class FJsonObject;
class UDirectionalLightComponent;
class UExponentialHeightFogComponent;
class UMaterialInstanceDynamic;
class UPostProcessComponent;
class USkyAtmosphereComponent;
class USkyLightComponent;
class UStaticMeshComponent;
class UTexture;
class APlayerController;

struct FfWeather;

/// Sun, moon, sky, air and the colours of the picture, from Data/light.json. In the running game they follow its hour
/// and weather; films and measurements without weather keep one late afternoon.
UCLASS()
class FFLOOK_API AFFSky : public AActor
{
	GENERATED_BODY()

public:
	AFFSky();
	virtual void BeginPlay() override;
	virtual void Tick(float Seconds) override;
	virtual void EndPlay(const EEndPlayReason::Type Why) override;

private:
	bool Read(const TSharedPtr<FJsonObject>& Light);
	/// Where sun or moon stand, and how much of the sky is covered.
	void Turn(const FfWeather& Weather);
	/// Gives the engine the light of this moment. `Share`: how much of sun or moon is above the horizon.
	void Wear(const FFMood& Mood, float Share);
	/// 1 where a roof is overhead, in between at its edge.
	float Roofed() const;
	/// Gives the picture the light of places without sun, when it is drawn with our own.
	void Shade();
	/// Puts the palette on once its picture is really there: with an empty one everything is black.
	void Colours();
	/// Looks at the drawn world after it was uncovered. If it is all black, tries what may help, one thing after the other.
	void Look(float Seconds);
	void Looked(int32 Width, int32 Height, const TArray<FColor>& Drawn);
	void Help();

	UPROPERTY() TObjectPtr<UDirectionalLightComponent> Sun;
	UPROPERTY() TObjectPtr<USkyAtmosphereComponent> Sky;
	UPROPERTY() TObjectPtr<USkyLightComponent> SkyLight;
	UPROPERTY() TObjectPtr<UExponentialHeightFogComponent> Fog;
	UPROPERTY() TObjectPtr<UStaticMeshComponent> Clouds;
	UPROPERTY() TObjectPtr<UMaterialInstanceDynamic> Paint;
	UPROPERTY() TObjectPtr<UPostProcessComponent> Picture;
	UPROPERTY() TObjectPtr<UTexture> Palette;
	/// The light of films, and that of the running game.
	FFMood Still;
	FFDay Day;
	FFMood Worn;
	bool bReady = false;
	float Dense = 0.f;
	float Seen = 1.f;
	float Rays = 0.f;
	float UnderRoof = 0.f;
	float UnderLeaves = 0.f;
	/// Seconds until the next look at hour and roofs.
	float Next = 0.f;
	float Roof = 0.f;
	float RoofHere = 0.f;
	/// The same under trees, and how much lighter the picture is for the darker of the two.
	float Leaves = 0.f;
	float Dark = 0.f;
	/// Seconds since the world was uncovered, when to look next, how many looks were good, and what was tried.
	float Open = 0.f;
	float LookAt = 0.f;
	int32 Good = 0;
	int32 Tried = 0;
	bool bNoPalette = false;
	bool bNoShade = false;
	FDelegateHandle Looking;
	FRotator Turned = FRotator(MAX_flt, 0.f, 0.f);
};
