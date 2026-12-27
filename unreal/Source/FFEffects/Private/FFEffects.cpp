#include "FFEffects.h"

#include "Components/DirectionalLightComponent.h"
#include "Components/InstancedStaticMeshComponent.h"
#include "Components/SkyAtmosphereComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/GameInstance.h"
#include "Engine/StaticMesh.h"
#include "Engine/Texture2D.h"
#include "Engine/World.h"
#include "FFLinkSubsystem.h"
#include "FFPlace.h"
#include "GameFramework/PlayerController.h"
#include "Kismet/KismetMaterialLibrary.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialParameterCollection.h"
#include "Modules/ModuleManager.h"
#include "UObject/UObjectIterator.h"

IMPLEMENT_MODULE(FDefaultModuleImpl, FFEffects)
DEFINE_LOG_CATEGORY_STATIC(LogFFEffects, Log, All);

namespace
{
/** The clock of the effects starts anew after so many seconds, as in crates/drawing. */
constexpr double Period = 4096.0;
constexpr double TicksPerSecond = 20.0;
/** The map of heights: so many cells of half a metre to each side. */
constexpr int32 Cells = 64;
constexpr int32 CellMm = 500;
/** Seconds between two looks at the light and at the roofs. */
constexpr double LightEvery = 0.25;
constexpr double RoofsEvery = 0.4;
/** Centimetres a second: air that hardly moves, and what a full storm adds. */
constexpr float Breeze = 40.f;
constexpr float Storm = 460.f;
/** Less than this can't be seen, so it isn't drawn. */
constexpr float Little = 0.01f;
/** The clouds of flasks: the mesh, the look it is for (CloudSeen's), and how far in cm it reaches unscaled (looks.py). */
struct FCloudMesh
{
	const TCHAR* Name;
	uint32 Look;
	float Mouth;
};
const FCloudMesh CloudMeshes[] = {{TEXT("cloud_smoke"), 0, 260.f}, {TEXT("cloud_tar"), 1, 270.f}, {TEXT("cloud_fire"), 2, 250.f},
	{TEXT("cloud_reek"), 2, 220.f}, {TEXT("cloud_blast"), 3, 210.f}, {TEXT("cloud_frost"), 4, 270.f}, {TEXT("cloud_chime"), 5, 220.f}};
/** FfSpell::spell of a flask's mark, and the looks there are; a higher number is a flask that still lies. */
constexpr uint32 FlaskMark = 3;
constexpr uint32 Looks = 6;
/** Seconds that a cloud takes to thin away, as cloud.hlsl has it. */
constexpr float Thins = 1.5f;
}

AFFEffects::AFFEffects()
{
	PrimaryActorTick.bCanEverTick = true;
	// After the camera has moved, or the rain would hang behind it.
	PrimaryActorTick.TickGroup = TG_PostUpdateWork;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
	RootComponent->SetMobility(EComponentMobility::Movable);
}

void AFFEffects::BeginPlay()
{
	Super::BeginPlay();
	Air = LoadObject<UMaterialParameterCollection>(nullptr, TEXT("/Game/Made/Effects/Air.Air"), nullptr, LOAD_NoWarn);
	if (!Air)
	{
		UE_LOG(LogFFEffects, Warning, TEXT("No rain and no leaves: run unreal/make.py models assets"));
		return;
	}
	Heights = UTexture2D::CreateTransient(Cells, Cells, PF_R32_FLOAT, TEXT("RoofHeights"));
	Heights->SRGB = false;
	Heights->Filter = TF_Nearest;
	Heights->AddressX = TA_Clamp;
	Heights->AddressY = TA_Clamp;
	Heights->UpdateResource();
	Rain = Falling(TEXT("rain"));
	Leaves = Falling(TEXT("leaves"));
	for (const FCloudMesh& Each : CloudMeshes)
	{
		UInstancedStaticMeshComponent* Made = NewObject<UInstancedStaticMeshComponent>(this);
		// The actor goes with the eye; a cloud stays where it burst.
		Made->SetUsingAbsoluteLocation(true);
		Made->SetMobility(EComponentMobility::Movable);
		Made->bAffectDistanceFieldLighting = false;
		Made->SetStaticMesh(LoadObject<UStaticMesh>(nullptr, *FString::Printf(TEXT("/Game/Made/Effects/%s.%s"), Each.Name, Each.Name), nullptr, LOAD_NoWarn));
		Made->SetCollisionEnabled(ECollisionEnabled::NoCollision);
		Made->SetGenerateOverlapEvents(false);
		Made->SetCanEverAffectNavigation(false);
		Made->SetCastShadow(false);
		Made->SetNumCustomDataFloats(4);
		Made->SetupAttachment(RootComponent);
		Made->RegisterComponent();
		Puffs.Add(Made);
	}
}

void AFFEffects::ShowClouds(const FfFrame& Frame, float Time)
{
	bool bChanged = false;
	TBitArray<> Told(false, Clouds.Num());
	const size_t Count = Frame.state == FF_PLAYING ? Frame.fights->spell_count : 0;
	for (size_t I = 0; I < Count; ++I)
	{
		const FfSpell& Is = Frame.fights->spells[I];
		if (Is.spell != FlaskMark || Is.by >= Looks)
		{
			continue;
		}
		const FVector At = FFPlace::Vector(Is.at);
		const int32 Known = Clouds.IndexOfByPredicate(
			[&](const FCloud& Each) { return Each.Ended < 0.f && Each.Look == Is.by && FVector::DistSquared(Each.At, At) < 100.0; });
		if (Known == INDEX_NONE)
		{
			Clouds.Add({At, Is.radius * 100.f, Is.by, Time, -1.f});
			Told.Add(true);
			bChanged = true;
		}
		else
		{
			Told[Known] = true;
		}
	}
	for (int32 I = Clouds.Num() - 1; I >= 0; --I)
	{
		FCloud& Each = Clouds[I];
		if (Each.Ended < 0.f && !Told[I])
		{
			Each.Ended = Time;
			bChanged = true;
		}
		else if (Each.Ended >= 0.f && FMath::Fmod(Time - Each.Ended + float(Period), float(Period)) > Thins)
		{
			Clouds.RemoveAt(I);
			bChanged = true;
		}
	}
	if (!bChanged)
	{
		return;
	}
	for (int32 Kind = 0; Kind < Puffs.Num(); ++Kind)
	{
		UInstancedStaticMeshComponent* Mesh = Puffs[Kind];
		Mesh->ClearInstances();
		for (const FCloud& Each : Clouds)
		{
			if (Each.Look != CloudMeshes[Kind].Look || !Mesh->GetStaticMesh())
			{
				continue;
			}
			const FTransform Where(FQuat::Identity, Each.At, FVector(Each.Wide / CloudMeshes[Kind].Mouth));
			const int32 Copy = Mesh->AddInstance(Where, true);
			// Its own number comes from where it is, so every player sees the same cloud.
			const float Own = FMath::Frac(float(Each.At.X * 0.0013 + Each.At.Y * 0.0021));
			const float Numbers[] = {Own, 0.f, Each.Born, Each.Ended};
			Mesh->SetCustomData(Copy, MakeArrayView(Numbers), true);
		}
	}
}

UStaticMeshComponent* AFFEffects::Falling(const TCHAR* Name)
{
	UStaticMesh* Mesh = LoadObject<UStaticMesh>(nullptr, *FString::Printf(TEXT("/Game/Made/Effects/%s.%s"), Name, Name));
	if (!Mesh)
	{
		return nullptr;
	}
	UStaticMeshComponent* Made = NewObject<UStaticMeshComponent>(this);
	Made->SetMobility(EComponentMobility::Movable);
	Made->bAffectDistanceFieldLighting = false;
	Made->SetStaticMesh(Mesh);
	Made->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Made->SetGenerateOverlapEvents(false);
	Made->SetCanEverAffectNavigation(false);
	Made->SetCastShadow(false);
	Made->SetVisibility(false);
	Made->SetupAttachment(RootComponent);
	Made->RegisterComponent();
	if (UMaterialInstanceDynamic* Look = Made->CreateDynamicMaterialInstance(0))
	{
		Look->SetTextureParameterValue(TEXT("Heights"), Heights);
	}
	return Made;
}

void AFFEffects::Tell(const TCHAR* Name, float Value)
{
	if (Air)
	{
		UKismetMaterialLibrary::SetScalarParameterValue(this, Air, Name, Value);
	}
}

void AFFEffects::Tell(const TCHAR* Name, const FVector& Value)
{
	if (Air)
	{
		UKismetMaterialLibrary::SetVectorParameterValue(this, Air, Name, FLinearColor(Value));
	}
}

void AFFEffects::Tick(float DeltaTime)
{
	Super::Tick(DeltaTime);
	const double Now = GetWorld()->GetTimeSeconds();
	if (Now >= NextLight)
	{
		NextLight = Now + LightEvery;
		LookForLight();
	}

	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	const FfWeather* Weather = Link ? Link->Weather() : nullptr;
	const FfFrame* Frame = Link ? Link->Frame() : nullptr;
	if (!Weather || !Frame)
	{
		// Films and measurements: the wind of the material collection, and nothing falls.
		for (UStaticMeshComponent* Each : {Rain.Get(), Leaves.Get()})
		{
			if (Each)
			{
				Each->SetVisibility(false);
			}
		}
		return;
	}
	const float To = FMath::DegreesToRadians(Weather->wind_to);
	const float Fast = Breeze + Storm * Weather->wind;
	Tell(TEXT("Wind"), FVector(FMath::Cos(To) * Fast, FMath::Sin(To) * Fast, 0.0));
	const float Time = float(FMath::Fmod((double(Frame->tick) + Frame->tick_part) / TicksPerSecond, Period));
	Tell(TEXT("Now"), Time);
	ShowClouds(*Frame, Time);
	Tell(TEXT("Wet"), Weather->wet);

	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	if (!Player)
	{
		return;
	}
	FVector Eye;
	FRotator Way;
	Player->GetPlayerViewPoint(Eye, Way);
	if (Now >= NextRoofs)
	{
		NextRoofs = Now + RoofsEvery;
		LookForRoofs(Eye);
	}
	Trees = FMath::FInterpTo(Trees, TreesHere, DeltaTime, 0.5f);
	// More of them come down while the year turns, and none once snow lies.
	const float Loose = FMath::Min(Trees * (0.25f + 0.75f * Weather->wind) * (1.f - 0.7f * Weather->rain)
		* (1.f + 0.8f * Weather->turned) * (1.f - Weather->snow), 1.f);
	Tell(TEXT("Rain"), Weather->rain);
	// What falls turns to snow as the snow comes to lie, and back to rain while it melts.
	Tell(TEXT("Snow"), FMath::SmoothStep(0.1f, 0.5f, Weather->snow));
	Tell(TEXT("Turned"), Weather->turned);
	Tell(TEXT("Leaves"), Loose);
	Tell(TEXT("Eye"), Eye);
	SetActorLocation(Eye);
	if (Rain)
	{
		Rain->SetVisibility(Weather->rain > Little);
	}
	if (Leaves)
	{
		Leaves->SetVisibility(Loose > Little);
	}
}

void AFFEffects::LookForLight()
{
	const auto Here = [this](const USceneComponent* Each) { return Each->GetWorld() == GetWorld() && Each->IsVisible(); };
	if (!Sun.IsValid() || !Here(Sun.Get()))
	{
		Sun = nullptr;
		for (TObjectIterator<UDirectionalLightComponent> Each; Each && !Sun.IsValid(); ++Each)
		{
			Sun = Here(*Each) ? *Each : nullptr;
		}
		for (TObjectIterator<USkyAtmosphereComponent> Each; Each && !Sky.IsValid(); ++Each)
		{
			Sky = Here(*Each) ? *Each : nullptr;
		}
	}
	if (!Sun.IsValid())
	{
		return;
	}
	// What arrives on the ground, after the air has taken its part.
	const FLinearColor Through = Sky.IsValid() ? Sky->GetAtmosphereTransmitanceOnGroundAtPlanetTop(Sun.Get()) : FLinearColor::White;
	const FLinearColor Light = Sun->GetLightColor() * Sun->Intensity * Through;
	const FVector ToSun = -Sun->GetForwardVector();
	const float Strength = Light.GetLuminance();
	Tell(TEXT("ToSun"), ToSun);
	Tell(TEXT("Sun"), FVector(Light.R, Light.G, Light.B));
	// A guess that fits clear days and nights: a quarter of the sunlight comes from all around, and bluer.
	const float Around = 0.10f + 0.28f * Strength;
	Tell(TEXT("Sky"), FVector(0.92, 1.0, 1.22) * Around);
}

void AFFEffects::LookForRoofs(const FVector& Eye)
{
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	// Whole cells, so that no drop sees a roof move.
	const auto Corner = [](double Cm) { return (FMath::FloorToInt32(Cm * 10.0 / CellMm) - Cells / 2) * CellMm; };
	FfCover About = {};
	About.size = sizeof(About);
	About.north = Corner(Eye.X);
	About.east = Corner(Eye.Y);
	About.cell = CellMm;
	About.cells = Cells;
	constexpr int32 Pitch = Cells * sizeof(float);
	float* Metres = static_cast<float*>(FMemory::Malloc(Pitch * Cells));
	if (!Heights || Link->Library().cover(Link->Client(), &About, Metres) != FF_OK)
	{
		FMemory::Free(Metres);
		return;
	}
	for (int32 i = 0; i < Cells * Cells; ++i)
	{
		Metres[i] *= 100.f;
	}
	TreesHere = FMath::Min(About.trees * 1.5f, 1.f);
	Tell(TEXT("Roofs"), FVector(About.north / 10.0, About.east / 10.0, Cells * CellMm / 10.0));
	FUpdateTextureRegion2D* Whole = new FUpdateTextureRegion2D(0, 0, 0, 0, Cells, Cells);
	Heights->UpdateTextureRegions(0, 1, Whole, Pitch, sizeof(float), reinterpret_cast<uint8*>(Metres),
		[](uint8* Data, const FUpdateTextureRegion2D* Regions)
		{
			FMemory::Free(Data);
			delete Regions;
		});
}
