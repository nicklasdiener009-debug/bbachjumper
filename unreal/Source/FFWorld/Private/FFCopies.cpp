#include "FFCopies.h"

#include "Components/HierarchicalInstancedStaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "GameFramework/Actor.h"

static TAutoConsoleVariable<float> CVarPlants(TEXT("ff.Land.Plants"), 1.f, TEXT("Share of grass and small plants that is put up, 0 to 1."), ECVF_Scalability);
static TAutoConsoleVariable<float> CVarReach(TEXT("ff.Land.Reach"), 1.f, TEXT("How far small plants are drawn, 1 as made."), ECVF_Scalability);
static TAutoConsoleVariable<int32> CVarPlantShadows(TEXT("ff.Land.PlantShadows"), 1, TEXT("0: ferns, reeds and other small plants throw no shadow."), ECVF_Scalability);
static TAutoConsoleVariable<int32> CVarSimpleShades(TEXT("ff.Land.SimpleShades"), 0, TEXT("1: trees throw the shadow of a simpler shape."), ECVF_Scalability);
static TAutoConsoleVariable<int32> CVarClutter(TEXT("ff.Land.Clutter"), 1, TEXT("0: no straw, mushrooms, daisies, camps and the like."), ECVF_Scalability);
static TAutoConsoleVariable<float> CVarWind(TEXT("ff.Land.Wind"), 1.f, TEXT("How far off grass and leaves are seen to move in the wind, 1 as made; 0: nothing moves."), ECVF_Scalability);
static TAutoConsoleVariable<int32> CVarPlainWater(TEXT("ff.Land.PlainWater"), 0, TEXT("1: water that can't be looked into."), ECVF_Scalability);

FFFSpare FFFSpare::Now()
{
	FFFSpare Out;
	Out.Plants = FMath::Clamp(CVarPlants.GetValueOnGameThread(), 0.f, 1.f);
	Out.Reach = FMath::Clamp(CVarReach.GetValueOnGameThread(), .1f, 1.f);
	Out.Shadows = CVarPlantShadows.GetValueOnGameThread() != 0;
	Out.SimpleShades = CVarSimpleShades.GetValueOnGameThread() != 0;
	Out.PlainWater = CVarPlainWater.GetValueOnGameThread() != 0;
	Out.Wind = FMath::Clamp(CVarWind.GetValueOnGameThread(), 0.f, 2.f);
	Out.Clutter = CVarClutter.GetValueOnGameThread() != 0;
	return Out;
}

FConsoleVariableSinkHandle FFFSpare::Listen(FConsoleCommandDelegate Then)
{
	return IConsoleManager::Get().RegisterConsoleVariableSink_Handle(Then);
}

bool FFFSpare::Keeps(uint32 Number) const
{
	return float((Number * 2654435769u) >> 16) < Plants * 65536.f;
}

double FFFSpare::Size() const
{
	return FMath::Pow(FMath::Max(Plants, .1f), -.25f);
}

/// Marks what is seen but has a simpler shape for its shadow, and that shape.
static const FName Seen(TEXT("Seen")), Shaded(TEXT("Shade"));

void FFFCopies::SwitchShades(const AActor* Owner, bool Simple)
{
	Owner->ForEachComponent<UInstancedStaticMeshComponent>(false, [Simple](UInstancedStaticMeshComponent* One)
	{
		if (One->ComponentHasTag(Seen))
		{
			One->SetCastShadow(!Simple);
		}
		else if (One->ComponentHasTag(Shaded))
		{
			One->SetCastHiddenShadow(Simple);
		}
	});
}

UInstancedStaticMeshComponent* FFFCopies::PutUp(AActor* Owner, UStaticMesh* Shape, UInstancedStaticMeshComponent** Throws) const
{
	if (Shade && Shadow)
	{
		UInstancedStaticMeshComponent* Copies = Add(Owner, Shade, true);
		if (Throws)
		{
			*Throws = Copies;
		}
	}
	return Add(Owner, Shape, false);
}

UInstancedStaticMeshComponent* FFFCopies::Add(AActor* Owner, UStaticMesh* Shape, bool OnlyShade) const
{
	const bool Simple = Shade && Shadow && FFFSpare::Now().SimpleShades;
	// Shapes with lighter versions need the kind of copies that picks one for each group by distance.
	UHierarchicalInstancedStaticMeshComponent* Grouped =
		Shape->GetNumLODs() > 1 && !Shape->HasValidNaniteData() ? NewObject<UHierarchicalInstancedStaticMeshComponent>(Owner) : nullptr;
	UInstancedStaticMeshComponent* Copies = Grouped ? Grouped : NewObject<UInstancedStaticMeshComponent>(Owner);
	if (Grouped)
	{
		Grouped->bAutoRebuildTreeOnInstanceChanges = false;
	}
	Copies->SetMobility(Moves ? EComponentMobility::Movable : EComponentMobility::Static);
	Copies->SetStaticMesh(Shape);
	// One lid that could move makes Unreal work out the rough shape of the land for the light anew in every picture.
	Copies->bAffectDistanceFieldLighting = !Moves && !Leafy;
	Copies->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Copies->SetCanEverAffectNavigation(false);
	Copies->SetCastShadow(OnlyShade || (Shadow && !Simple));
	if (OnlyShade)
	{
		Copies->SetHiddenInGame(true);
		Copies->SetCastHiddenShadow(Simple);
	}
	if (Shade && Shadow)
	{
		Copies->ComponentTags.Add(OnlyShade ? Shaded : Seen);
	}
	// Whatever stands still is drawn the cheaper way. The kept shadows are not drawn anew for a few cm of wind.
	const bool Swaying = Sway > 0.f && !OnlyShade;
	Copies->SetEvaluateWorldPositionOffset(Swaying);
	Copies->SetWorldPositionOffsetDisableDistance(Swaying ? FMath::Max(1, FMath::RoundToInt32(Sway)) : 0);
	Copies->ShadowCacheInvalidationBehavior = EShadowCacheInvalidationBehavior::Rigid;
	Copies->SetNumCustomDataFloats(3);
	if (Reach > 0.f)
	{
		Copies->SetCullDistances(FMath::RoundToInt32(Reach * 0.7f), FMath::RoundToInt32(Reach));
	}
	Copies->SetupAttachment(Owner->GetRootComponent());
	Copies->AddInstances(Places, false, true);
	for (int32 i = 0; i < Places.Num(); ++i)
	{
		const FVector3f Tint = Tints.IsValidIndex(i) ? Tints[i] : FVector3f::OneVector;
		const float Numbers[] = {Tint.X, Tint.Y, Tint.Z};
		Copies->SetCustomData(i, Numbers, false);
	}
	if (Grouped)
	{
		Grouped->BuildTreeIfOutdated(false, true);
	}
	// Registered last: everything reaches the graphics card in one go.
	Copies->RegisterComponent();
	Owner->AddInstanceComponent(Copies);
	return Copies;
}
