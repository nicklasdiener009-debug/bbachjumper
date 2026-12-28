#include "FFSky.h"

#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Components/PostProcessComponent.h"
#include "Components/SkyAtmosphereComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Dom/JsonObject.h"
#include "Camera/PlayerCameraManager.h"
#include "Engine/Engine.h"
#include "Engine/GameInstance.h"
#include "Engine/GameViewportClient.h"
#include "Engine/StaticMesh.h"
#include "Engine/Texture.h"
#include "Engine/World.h"
#include "FFLinkSubsystem.h"
#include "FFShade.h"
#include "GameFramework/PlayerController.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "HAL/IConsoleManager.h"
#include "Misc/App.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "UnrealClient.h"

DEFINE_LOG_CATEGORY_STATIC(LogFFSky, Log, All);

namespace
{
	/// Seconds after the world is uncovered until the first look at it, between two while it is black, and until the last one.
	constexpr float LookFirst = 1.5f, LookAgain = 2.f, LookLast = 15.f;
	/// Of 255. The palette leaves no place this dark, not even at night, so a whole picture of it is a fault.
	constexpr uint8 AsBlack = 2;
	/// How many things Help() can try.
	constexpr int32 Helps = 4;

	// Radius of the sky in centimetres: 100 km, the land is 8 km wide.
	constexpr double SkyFar = 1.0e7;

	/// Seconds between two looks at the hour: the sun takes two for one of its steps.
	constexpr float Every = 0.25f;
	/// Degrees: the sun or the moon gives its full light from here up. The moon is never drawn lower than the second.
	constexpr float FullFrom = 8.f;
	constexpr float MoonLowest = 15.f;
	/// Degrees. Every change makes Unreal draw all shadows of the land anew, and between two of them it keeps them.
	constexpr float SunStep = 0.2f;
	/// The air near the horizon takes nearly all blue. Giving all of it back would light up the whole sky.
	constexpr float AirLeast = 0.35f;

	bool Three(const TSharedPtr<FJsonObject>& From, const TCHAR* Name, FFMood::FThree& Out)
	{
		const TArray<TSharedPtr<FJsonValue>>* C = nullptr;
		if (!From->TryGetArrayField(Name, C) || C->Num() != 3)
		{
			return false;
		}
		Out = {float((*C)[0]->AsNumber()), float((*C)[1]->AsNumber()), float((*C)[2]->AsNumber())};
		return true;
	}

	/// One of `hours`, or `overcast`.
	bool Mood(const TSharedPtr<FJsonObject>& From, FFMood& Out)
	{
		return Three(From, TEXT("sun"), Out.Sun) && Three(From, TEXT("sky"), Out.Sky) && Three(From, TEXT("fog"), Out.Fog)
			&& Three(From, TEXT("glow"), Out.Glow) && Three(From, TEXT("shadows"), Out.Shadows) && Three(From, TEXT("lights"), Out.Lights)
			&& From->TryGetNumberField(TEXT("lux"), Out.Lux) && From->TryGetNumberField(TEXT("light"), Out.Light)
			&& From->TryGetNumberField(TEXT("air"), Out.Air) && From->TryGetNumberField(TEXT("exposure"), Out.Exposure)
			&& From->TryGetNumberField(TEXT("contrast"), Out.Contrast) && From->TryGetNumberField(TEXT("colour"), Out.Colour);
	}

	FLinearColor Linear(const FFMood::FThree& C) { return FLinearColor(C.R, C.G, C.B); }
	FVector4 Gain(const FFMood::FThree& C) { return FVector4(C.R, C.G, C.B, 1.0); }

	/// From light.json's height above the horizon and direction on the compass.
	FRotator Away(float Height, float From) { return FRotator(-Height, From + 180.f, 0.f); }
}

AFFSky::AFFSky()
{
	PrimaryActorTick.bCanEverTick = true;
	Sun = CreateDefaultSubobject<UDirectionalLightComponent>(TEXT("Sun"));
	RootComponent = Sun;
	Sun->SetMobility(EComponentMobility::Movable);
	Sun->bAtmosphereSunLight = true;
	Sky = CreateDefaultSubobject<USkyAtmosphereComponent>(TEXT("Sky"));
	Sky->SetupAttachment(Sun);
	SkyLight = CreateDefaultSubobject<USkyLightComponent>(TEXT("SkyLight"));
	SkyLight->SetupAttachment(Sun);
	SkyLight->SetMobility(EComponentMobility::Movable);
	SkyLight->bRealTimeCapture = true;
	Fog = CreateDefaultSubobject<UExponentialHeightFogComponent>(TEXT("Fog"));
	Fog->SetupAttachment(Sun);
	// A ball around the whole land, seen from inside. Its material is made by Make/sky.py.
	Clouds = CreateDefaultSubobject<UStaticMeshComponent>(TEXT("Clouds"));
	Clouds->SetupAttachment(Sun);
	Clouds->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Clouds->SetCastShadow(false);
	Clouds->bAffectDynamicIndirectLighting = false;
	Clouds->bAffectDistanceFieldLighting = false;
	Clouds->SetVisibility(false);
	Picture = CreateDefaultSubobject<UPostProcessComponent>(TEXT("Picture"));
	Picture->SetupAttachment(Sun);
	Picture->bUnbound = true;
}

void AFFSky::BeginPlay()
{
	Super::BeginPlay();
	// -FFLight=file tries other light without touching the game's own.
	FString File = FPaths::ProjectDir() / TEXT("Data/light.json");
	FParse::Value(FCommandLine::Get(), TEXT("FFLight="), File);
	FString Text;
	TSharedPtr<FJsonObject> Light;
	if (!FFileHelper::LoadFileToString(Text, *File)
		|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Light) || !Light)
	{
		UE_LOG(LogTemp, Error, TEXT("%s can't be read."), *File);
		return;
	}
	bReady = Read(Light);
	UE_LOG(LogFFSky, Warning, TEXT("SEARCH begins: ready %d."), int32(bReady));
	if (!bReady)
	{
		UE_LOG(LogTemp, Error, TEXT("%s lacks something that the light needs."), *File);
		return;
	}
	Wear(Still, 1.f);
}

bool AFFSky::Read(const TSharedPtr<FJsonObject>& Light)
{
	const TSharedPtr<FJsonObject> S = Light->GetObjectField(TEXT("sun")), K = Light->GetObjectField(TEXT("sky")), F = Light->GetObjectField(TEXT("fog")),
		G = Light->GetObjectField(TEXT("grade"));
	FFMood::FThree Below;
	if (!Three(S, TEXT("colour"), Still.Sun) || !Three(K, TEXT("colour"), Still.Sky) || !Three(K, TEXT("below"), Below) || !Three(F, TEXT("colour"), Still.Fog)
		|| !Three(F, TEXT("glow"), Still.Glow) || !Three(G, TEXT("shadows"), Still.Shadows) || !Three(G, TEXT("lights"), Still.Lights))
	{
		return false;
	}
	Still.Lux = S->GetNumberField(TEXT("lux"));
	Still.Light = K->GetNumberField(TEXT("light"));
	Still.Exposure = Light->GetNumberField(TEXT("exposure"));
	Still.Contrast = Light->GetNumberField(TEXT("contrast"));
	Still.Colour = G->GetNumberField(TEXT("colour"));
	Seen = K->GetNumberField(TEXT("seen"));
	Dense = F->GetNumberField(TEXT("density"));
	Rays = Light->GetNumberField(TEXT("rays"));
	UnderRoof = Light->GetNumberField(TEXT("under_roof"));
	UnderLeaves = Light->GetNumberField(TEXT("under_leaves"));
	for (const TSharedPtr<FJsonValue>& Each : Light->GetArrayField(TEXT("hours")))
	{
		FFDay::FHour One;
		if (!Each->AsObject()->TryGetNumberField(TEXT("hour"), One.Hour) || !Mood(Each->AsObject(), One.Mood))
		{
			return false;
		}
		Day.Hours.push_back(One);
	}
	if (!Day.Good() || !Mood(Light->GetObjectField(TEXT("overcast")), Day.Overcast))
	{
		return false;
	}

	SetActorRotation(Away(S->GetNumberField(TEXT("height")), S->GetNumberField(TEXT("from"))));
	Sun->SetLightSourceAngle(S->GetNumberField(TEXT("wide")));
	// Light that comes back from the land, also where the land isn't drawn.
	SkyLight->bLowerHemisphereIsBlack = true;
	SkyLight->SetLowerHemisphereColor(Linear(Below));
	Sky->SetSkyLuminanceFactor(FLinearColor(Seen, Seen, Seen));

	// -FFClouds=0 leaves the clouds out, to measure them.
	int32 Wanted = K->GetBoolField(TEXT("clouds")) ? 1 : 0;
	FParse::Value(FCommandLine::Get(), TEXT("FFClouds="), Wanted);
	if (Wanted)
	{
		UStaticMesh* Ball = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Sphere.Sphere"));
		UMaterialInterface* Look = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Made/Sky/M_Sky.M_Sky"));
		if (Ball && Look)
		{
			Clouds->SetStaticMesh(Ball);
			// The ball is a metre wide.
			Clouds->SetWorldScale3D(FVector(2.0 * SkyFar / 100.0));
			Paint = Clouds->CreateDynamicMaterialInstance(0, Look);
			for (const TCHAR* Name : {TEXT("Cover"), TEXT("High"), TEXT("Wind")})
			{
				double Value = 0.0;
				if (K->TryGetNumberField(FString(Name).ToLower(), Value))
				{
					Paint->SetScalarParameterValue(Name, Value);
				}
			}
			Paint->SetVectorParameterValue(TEXT("ToGlow"), FLinearColor(-GetActorForwardVector()));
			Clouds->SetVisibility(true);
		}
		else
		{
			UE_LOG(LogTemp, Warning, TEXT("No clouds: Make/sky.py has not run."));
		}
	}

	Fog->SetFogHeightFalloff(F->GetNumberField(TEXT("falloff")));
	Fog->SetStartDistance(F->GetNumberField(TEXT("start")) * 100.0);
	Fog->SetFogMaxOpacity(F->GetNumberField(TEXT("most")));
	// The same width as in the sky.
	Fog->SetDirectionalInscatteringExponent(6.f);
	Fog->SetDirectionalInscatteringStartDistance(F->GetNumberField(TEXT("start")) * 100.0);
	// The sky has its own haze.
	Fog->SetFogCutoffDistance(SkyFar / 2.0);

	FPostProcessSettings& P = Picture->Settings;
	P.bOverride_AutoExposureMethod = true;
	P.AutoExposureMethod = AEM_Manual;
	P.bOverride_AutoExposureApplyPhysicalCameraExposure = true;
	P.AutoExposureApplyPhysicalCameraExposure = false;
	P.bOverride_AutoExposureBias = true;
	P.bOverride_ColorContrast = true;
	P.bOverride_ColorSaturation = true;
	P.bOverride_ColorGainShadows = true;
	P.bOverride_ColorGainHighlights = true;
	P.bOverride_BloomIntensity = true;
	P.BloomIntensity = Light->GetNumberField(TEXT("bloom"));
	P.bOverride_VignetteIntensity = true;
	P.VignetteIntensity = Light->GetNumberField(TEXT("vignette"));
	Palette = LoadObject<UTexture>(nullptr, TEXT("/Game/Made/Sky/T_palette.T_palette"));
	if (!Palette)
	{
		UE_LOG(LogTemp, Warning, TEXT("No palette: Make/sky.py has not run."));
	}
	return true;
}

void AFFSky::Wear(const FFMood& Mood, float Share)
{
	Worn = Mood;
	// The air takes its part of the light, most of the blue. What light.json says is what arrives on things.
	const FLinearColor Air = Sky->GetAtmosphereTransmitanceOnGroundAtPlanetTop(Sun);
	FLinearColor Sent = Linear(Mood.Sun);
	for (int32 i = 0; i < 3; ++i)
	{
		Sent.Component(i) /= FMath::Max(Air.Component(i), AirLeast);
	}
	const float Most = FMath::Max3(Sent.R, Sent.G, Sent.B);
	Sun->SetLightColor(Sent / Most);
	Sun->SetIntensity(Mood.Lux * Most * Share);
	SkyLight->SetIntensity(Mood.Light);
	SkyLight->SetLightColor(Linear(Mood.Sky));
	Fog->SetFogDensity(Dense * Mood.Air);
	Fog->SetFogInscatteringColor(Linear(Mood.Fog));
	// The engine takes this from where its one light stands. When that goes over from sun to moon it is at nothing.
	Fog->SetDirectionalInscatteringColor(Linear(Mood.Glow) * Share);

	FPostProcessSettings& P = Picture->Settings;
	P.ColorContrast = FVector4(1.0, 1.0, 1.0, Mood.Contrast);
	P.ColorSaturation = FVector4(1.0, 1.0, 1.0, Mood.Colour);
	P.ColorGainShadows = Gain(Mood.Shadows);
	P.ColorGainHighlights = Gain(Mood.Lights);
	P.AutoExposureBias = Mood.Exposure + Dark;
	if (Paint)
	{
		Paint->SetVectorParameterValue(TEXT("SunLux"), Linear(Mood.Sun) * (Mood.Lux * Share));
		Paint->SetVectorParameterValue(TEXT("Haze"), Linear(Mood.Fog));
		Paint->SetVectorParameterValue(TEXT("Glow"), Linear(Mood.Glow));
	}
	// Light that streams past what stands before the sun. The moon is too weak for it.
	const float Stream = Rays * FMath::Clamp((Mood.Lux * Share - 3.f) / 6.f, 0.f, 1.f);
	Sun->SetEnableLightShaftBloom(Stream > 0.f);
	Sun->SetBloomScale(Stream);
}

void AFFSky::Turn(const FfWeather& Weather)
{
	// One light is sun by day and moon by night. It changes over at the horizon, where both give nothing.
	const bool bDay = Weather.sun_height > 0.f;
	const float Height = bDay ? Weather.sun_height : FMath::Max(Weather.moon_height, MoonLowest);
	const FRotator Way = Away(FMath::GridSnap(Height, SunStep), FMath::GridSnap(bDay ? Weather.sun_from : Weather.moon_from, SunStep));
	if (!Way.Equals(Turned, SunStep / 4.f))
	{
		Turned = Way;
		Sun->SetWorldRotation(Way);
	}
	const float Share = FMath::Clamp(FMath::Abs(Weather.sun_height) / FullFrom, 0.f, 1.f);
	const FFMood Now = Day.At(Weather.hour, Weather.night, Weather.cloud, Weather.rain, Weather.fog);
	Wear(FFMood::Season(Now, Weather.turned, Weather.snow), Share);
	if (Paint)
	{
		Paint->SetScalarParameterValue(TEXT("Night"), Weather.night);
		Paint->SetScalarParameterValue(TEXT("Moon"), bDay ? 0.f : FMath::Max(Share, 0.001f));
		Paint->SetScalarParameterValue(TEXT("Cover"), 0.32f + 0.63f * Weather.cloud);
		// Where the sun has gone down the sky still glows, so this never follows the moon.
		Paint->SetVectorParameterValue(TEXT("ToGlow"), FLinearColor(-Away(FMath::Max(Weather.sun_height, 0.f), Weather.sun_from).Vector()));
	}
}

float AFFSky::Roofed() const
{
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	if (!Link || !Link->Client() || !Player)
	{
		return 0.f;
	}
	FVector Eye;
	FRotator Way;
	Player->GetPlayerViewPoint(Eye, Way);
	// Four by four metres around the eye.
	constexpr uint32 Cells = 4;
	FfCover About = {};
	About.size = sizeof(About);
	About.cell = 1000;
	About.cells = Cells;
	About.north = FMath::RoundToInt32(Eye.X * 10.0) - 2000;
	About.east = FMath::RoundToInt32(Eye.Y * 10.0) - 2000;
	float Metres[Cells * Cells];
	if (Link->Library().cover(Link->Client(), &About, Metres) != FF_OK)
	{
		return 0.f;
	}
	int32 Under = 0;
	for (const float Each : Metres)
	{
		Under += Each * 100.f > Eye.Z + 30.f;
	}
	return FFMood::Smooth(0.3f, 0.9f, float(Under) / (Cells * Cells));
}

void AFFSky::Shade()
{
	// For the search only: how far it gets.
	static int32 Calls = 0;
	const bool bTell = FMath::IsPowerOfTwo(++Calls) || Calls % 500 == 0;
	UE_CLOG(bTell, LogFFSky, Warning, TEXT("SEARCH call %d: on %d."), Calls, int32(FFFShade::IsOn()));
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	if (!FFFShade::IsOn())
	{
		return;
	}
	if (!Link || !Link->Client() || !Player)
	{
		UE_CLOG(!bNoShade, LogFFSky, Warning, TEXT("No shade without a game (%d) and a player (%d)."), Link && Link->Client(), Player != nullptr);
		bNoShade = true;
		return;
	}
	FVector Eye;
	FRotator Way;
	Player->GetPlayerViewPoint(Eye, Way);
	const FVector ToSun = -Sun->GetForwardVector();
	// The library has east, up and north, in metres.
	FfShade Light = {};
	Light.size = sizeof(Light);
	Light.eye = {Eye.Y / 100.0, Eye.Z / 100.0, Eye.X / 100.0};
	Light.sun[0] = ToSun.Y;
	Light.sun[1] = ToSun.Z;
	Light.sun[2] = ToSun.X;
	const int32 Found = Link->Library().shade(Link->Client(), &Light);
	UE_CLOG(bTell || Found != 0, LogFFSky, Warning, TEXT("SEARCH call %d: found %d, level %d."), Calls, Found, Light.level);
	// Before the models are there it has nothing to go by yet.
	UE_CLOG(Found == FF_BAD_CALL && !bNoShade, LogFFSky, Warning, TEXT("The library gives no shade here (yet): eye %s, sun %s."), *Eye.ToString(), *ToSun.ToString());
	bNoShade = Found == FF_BAD_CALL;
	if (Found == 1)
	{
		const FfPoint& Corner = Light.corner;
		FFFShade::Put(Light.level, FVector(Corner.z, Corner.x, Corner.y) * 100.0, Light.cell * 100.f, FIntVector(FF_SHADE_WIDE, FF_SHADE_WIDE, FF_SHADE_HIGH), Light.sky, Light.back);
	}
}

void AFFSky::Colours()
{
	bool bThere = Palette && !bNoPalette && Palette->GetResource() && !Palette->HasPendingInitOrStreaming();
#if WITH_EDITOR
	// Only the editor makes pictures ready while it runs.
	bThere = bThere && !Palette->IsDefaultTexture();
#endif
	FPostProcessSettings& P = Picture->Settings;
	if (bThere == bool(P.bOverride_ColorGradingLUT))
	{
		return;
	}
	P.bOverride_ColorGradingLUT = bThere;
	P.ColorGradingLUT = bThere ? Palette.Get() : nullptr;
	P.bOverride_ColorGradingIntensity = bThere;
	P.ColorGradingIntensity = bThere ? 1.f : 0.f;
}

void AFFSky::Look(float Seconds)
{
	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	const APlayerCameraManager* Camera = Player ? Player->PlayerCameraManager.Get() : nullptr;
	// Films and measurements take their pictures themselves.
	if (!Camera || !GEngine || !GEngine->GameViewport || GIsDumpingMovie || FApp::IsBenchmarking())
	{
		return;
	}
	if (Camera->bEnableFading && Camera->FadeAmount > 0.f)
	{
		Open = 0.f;
		LookAt = LookFirst;
		Good = Tried = 0;
		return;
	}
	Open += Seconds;
	if (LookAt <= 0.f || Open < LookAt || Looking.IsValid() || FScreenshotRequest::IsScreenshotRequested())
	{
		return;
	}
	Looking = UGameViewportClient::OnScreenshotCaptured().AddUObject(this, &AFFSky::Looked);
	FScreenshotRequest::RequestScreenshot(false);
}

void AFFSky::Looked(int32 Width, int32 Height, const TArray<FColor>& Drawn)
{
	UGameViewportClient::OnScreenshotCaptured().Remove(Looking);
	Looking.Reset();
	int32 Brightest = 0;
	// Every pixel would take longer than it is worth.
	for (int32 i = 0; i < Drawn.Num(); i += 37)
	{
		Brightest = FMath::Max3(Brightest, int32(Drawn[i].G), FMath::Max(int32(Drawn[i].R), int32(Drawn[i].B)));
	}
	if (Drawn.IsEmpty() || Brightest > AsBlack)
	{
		UE_LOG(LogFFSky, Display, TEXT("The world is seen: brightest %d of 255, %d x %d, after %.1f s, %d things tried."), Brightest, Width, Height, Open, Tried);
		LookAt = ++Good > 1 ? 0.f : LookLast;
		return;
	}
	Good = 0;
	UE_LOG(LogFFSky, Warning, TEXT("The world is drawn black after %.1f s. Palette there: %d, exposure %f, sun %f, sky light %f."), Open,
		int32(Picture->Settings.bOverride_ColorGradingLUT), Picture->Settings.AutoExposureBias, Sun->Intensity, SkyLight->Intensity);
	if (Tried >= Helps)
	{
		UE_LOG(LogFFSky, Error, TEXT("The world stays black, whatever is tried."));
		LookAt = 0.f;
		return;
	}
	Help();
	LookAt = Open + LookAgain;
}

void AFFSky::Help()
{
	const auto Put = [](const TCHAR* Name, int32 To)
	{
		if (IConsoleVariable* Found = IConsoleManager::Get().FindConsoleVariable(Name))
		{
			Found->Set(To, ECVF_SetByGameOverride);
		}
	};
	// One at a time, so that the log says which one helped.
	switch (Tried++)
	{
	case 0:
		UE_LOG(LogFFSky, Display, TEXT("Trying: forget the pictures before."));
		if (APlayerController* Player = GetWorld()->GetFirstPlayerController(); Player && Player->PlayerCameraManager)
		{
			Player->PlayerCameraManager->SetGameCameraCutThisFrame();
		}
		break;
	case 1:
		UE_LOG(LogFFSky, Display, TEXT("Trying: without the palette."));
		bNoPalette = true;
		break;
	case 2:
		UE_LOG(LogFFSky, Display, TEXT("Trying: the light of the sky anew."));
		SkyLight->MarkRenderStateDirty();
		Sky->MarkRenderStateDirty();
		Fog->MarkRenderStateDirty();
		break;
	default:
		UE_LOG(LogFFSky, Display, TEXT("Trying: without bounced light and glow."));
		Put(TEXT("r.Lumen.DiffuseIndirect.Allow"), 0);
		Put(TEXT("r.Lumen.Reflections.Allow"), 0);
		Put(TEXT("r.BloomQuality"), 0);
	}
}

void AFFSky::EndPlay(const EEndPlayReason::Type Why)
{
	UGameViewportClient::OnScreenshotCaptured().Remove(Looking);
	Looking.Reset();
	FFFShade::Clear();
	Super::EndPlay(Why);
}

void AFFSky::Tick(float Seconds)
{
	Super::Tick(Seconds);
	static bool bFirst = true;
	UE_CLOG(bFirst, LogFFSky, Warning, TEXT("SEARCH first tick: ready %d."), int32(bReady));
	bFirst = false;
	if (bReady)
	{
		Shade();
		Colours();
		Look(Seconds);
	}
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	const FfWeather* Weather = Link ? Link->Weather() : nullptr;
	if (!bReady || !Weather)
	{
		return;
	}
	Next -= Seconds;
	if (Next <= 0.f)
	{
		Next = Every;
		Turn(*Weather);
		RoofHere = Roofed();
	}
	// Eyes take a moment to get used to a dark room.
	Roof = FMath::FInterpTo(Roof, RoofHere, Seconds, 1.5f);
	// By night the wood is as dark as the meadow. A house in the wood is a dark room, not twice as dark.
	Leaves = FMath::FInterpTo(Leaves, Link->Leaves * (1.f - Weather->night), Seconds, 1.f);
	Dark = FMath::Max(UnderRoof * Roof, UnderLeaves * Leaves);
	Picture->Settings.AutoExposureBias = Worn.Exposure + Dark;
}
