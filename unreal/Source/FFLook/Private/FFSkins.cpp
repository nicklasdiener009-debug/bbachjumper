#include "FFSkins.h"

#include "Components/StaticMeshComponent.h"
#include "Engine/GameInstance.h"
#include "Engine/StaticMesh.h"
#include "Engine/World.h"
#include "GameFramework/PlayerController.h"
#include "Materials/MaterialInterface.h"
#include "MeshDescription.h"
#include "StaticMeshAttributes.h"

#include "FFLinkSubsystem.h"
#include "FFPlace.h"
#include "FFSkinShape.h"

namespace
{
/** Seconds between two looks at the skins. */
constexpr double Every = 0.25;

UStaticMeshComponent* Build(AActor& Owner, const FFSkinShape::Shape& Shape, UMaterialInterface* Material)
{
	const FName Slot(TEXT("Skin"));
	FMeshDescription Mesh;
	FStaticMeshAttributes Table(Mesh);
	Table.Register();
	auto Places = Table.GetVertexPositions();
	auto Normals = Table.GetVertexInstanceNormals();
	auto Tangents = Table.GetVertexInstanceTangents();
	auto Signs = Table.GetVertexInstanceBinormalSigns();
	auto Colours = Table.GetVertexInstanceColors();
	auto Pictures = Table.GetVertexInstanceUVs();
	TArray<FVertexInstanceID> Uses;
	Uses.Reserve(int32(Shape.Points.size()));
	for (const FFSkinShape::Point& One : Shape.Points)
	{
		const FVertexID Point = Mesh.CreateVertex();
		Places[Point] = FVector3f(One.X, One.Y, One.Z);
		const FVertexInstanceID Use = Mesh.CreateVertexInstance(Point);
		const FVector3f Up(One.Nx, One.Ny, One.Nz);
		Normals[Use] = Up;
		// Any direction that lies in the face: on a wall that looks north, north is not one.
		const FVector3f Along = FMath::Abs(Up.X) < 0.9f ? FVector3f(1.f, 0.f, 0.f) : FVector3f(0.f, 1.f, 0.f);
		Tangents[Use] = (Along - Up * FVector3f::DotProduct(Along, Up)).GetSafeNormal();
		Signs[Use] = 1.f;
		// Bent back as the land's colours are, so that the numbers arrive as they are.
		Colours[Use] = FVector4f(FLinearColor::FromSRGBColor(FColor(
			uint8(One.Grows * 255.f + .5f), uint8(One.Down * 255.f + .5f), uint8(One.Wall * 255.f + .5f), 255)));
		Pictures.Set(Use, 0, FVector2f(One.Y / 100.f, -One.X / 100.f));
		Uses.Add(Use);
	}
	const FPolygonGroupID Group = Mesh.CreatePolygonGroup();
	Table.GetPolygonGroupMaterialSlotNames()[Group] = Slot;
	for (size_t i = 0; i + 2 < Shape.Triangles.size(); i += 3)
	{
		const FVertexInstanceID Three[] = {Uses[Shape.Triangles[i]], Uses[Shape.Triangles[i + 1]], Uses[Shape.Triangles[i + 2]]};
		Mesh.CreateTriangle(Group, Three);
	}

	UStaticMeshComponent* Part = NewObject<UStaticMeshComponent>(&Owner);
	UStaticMesh* Model = NewObject<UStaticMesh>(Part, NAME_None, RF_Transient);
	FStaticMaterial Look(Material, Slot);
#if WITH_EDITORONLY_DATA
	Look.ImportedMaterialSlotName = Slot;
#endif
	Look.UVChannelData = FMeshUVChannelInfo(100.f);
	Model->GetStaticMaterials().Add(Look);
	UStaticMesh::FBuildMeshDescriptionsParams How;
	How.bMarkPackageDirty = false;
	How.bBuildSimpleCollision = false;
	How.bCommitMeshDescription = false;
	How.bFastBuild = true;
	Model->BuildFromMeshDescriptions({&Mesh}, How);

	Part->SetMobility(EComponentMobility::Movable);
	Part->SetStaticMesh(Model);
	Part->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Part->SetCanEverAffectNavigation(false);
	Part->SetupAttachment(Owner.GetRootComponent());
	Part->RegisterComponent();
	return Part;
}
}

AFFSkins::AFFSkins()
{
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
	RootComponent->SetMobility(EComponentMobility::Movable);
}

void AFFSkins::BeginPlay()
{
	Super::BeginPlay();
	Material = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Made/Factory/M_Skin.M_Skin"), nullptr, LOAD_NoWarn);
	UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	if (!Material)
	{
		UE_LOG(LogTemp, Warning, TEXT("No skin for Hedgeweavers: run unreal/make.py models assets"));
	}
	else if (Link)
	{
		Listening = Link->OnFrame.AddUObject(this, &AFFSkins::OnFrame);
	}
}

void AFFSkins::EndPlay(const EEndPlayReason::Type Reason)
{
	if (UFFLinkSubsystem* Link = GetGameInstance() ? GetGameInstance()->GetSubsystem<UFFLinkSubsystem>() : nullptr)
	{
		Link->OnFrame.Remove(Listening);
	}
	Super::EndPlay(Reason);
}

void AFFSkins::OnFrame(const FfFrame&)
{
	FVector Eye = FVector::ZeroVector;
	FRotator Way;
	if (const APlayerController* Player = GetWorld()->GetFirstPlayerController())
	{
		Player->GetPlayerViewPoint(Eye, Way);
	}
	Show(*GetGameInstance()->GetSubsystem<UFFLinkSubsystem>(), Eye, GetWorld()->GetTimeSeconds());
}

void AFFSkins::Drop(uint32 Loom)
{
	if (FView* View = Views.Find(Loom); View && View->Drawn.IsValid())
	{
		View->Drawn->DestroyComponent();
	}
	Views.Remove(Loom);
}

void AFFSkins::Show(const UFFLinkSubsystem& Link, const FVector& Eye, double Now)
{
	// Numbers of looms mean nothing in another game.
	const bool bOther = Game != Link.Client();
	if (!bOther && Now < Next)
	{
		return;
	}
	Next = Now + Every;
	Game = Link.Client();
	TArray<uint32> Gone;
	Views.GetKeys(Gone);
	if (bOther)
	{
		for (const uint32 Loom : Gone)
		{
			Drop(Loom);
		}
		Gone.Reset();
	}
	if (!Link.Client())
	{
		return;
	}
	for (size_t Index = 0;; ++Index)
	{
		FfSkin Head = {};
		if (!Link.Library().skin(Link.Client(), Index, &Head, nullptr, nullptr, nullptr, 0, nullptr, 0))
		{
			break;
		}
		Gone.Remove(Head.loom);
		if (Head.rows <= 0 || Head.columns <= 0 || Head.part < 0)
		{
			Drop(Head.loom);
			continue;
		}
		// How far the eye is from the middle of the field, in metres of a small builder.
		const double Half = FFSkinShape::Square / 2.0;
		const FVector Middle = FFPlace::Vector(FFPlace::FromMillimetres(Head.low_x + Head.columns * Half, 0.0, Head.low_z + Head.rows * Half));
		const int32 Level = FFSkinShape::Level(float(FFPlace::Metres(FVector::Dist2D(Eye, Middle))));
		if (const FView* View = Views.Find(Head.loom); View && View->Change == Head.change && View->Part == Head.part && View->Level == Level && View->Drawn.IsValid())
		{
			continue;
		}
		FFSkinShape::Field Field;
		Field.Rows = Head.rows;
		Field.Columns = Head.columns;
		const size_t Squares = size_t(Head.rows) * size_t(Head.columns), Corners = size_t(Head.rows + 1) * size_t(Head.columns + 1);
		std::vector<uint8_t> Kinds(Squares);
		Field.Top.resize(Squares);
		Field.Order.resize(Squares);
		Field.Land.resize(Corners);
		if (!Link.Library().skin(Link.Client(), Index, &Head, Kinds.data(), Field.Top.data(), Field.Order.data(), Squares, Field.Land.data(), Corners))
		{
			break;
		}
		Field.Kinds.resize(Squares);
		int32 Base = Field.Land[0];
		for (size_t i = 0; i < Squares; ++i)
		{
			FFSkinShape::EKind Kind = FFSkinShape::EKind(Kinds[i]);
			// What has not grown yet is not there.
			if ((Kind == FFSkinShape::EKind::Skin || Kind == FFSkinShape::EKind::Fringe) && int32(Field.Order[i]) > Head.part)
			{
				Kind = FFSkinShape::EKind::None;
			}
			Field.Kinds[i] = Kind;
		}
		for (const int32_t Height : Field.Land)
		{
			Base = FMath::Min(Base, Height);
		}
		Drop(Head.loom);
		const FFSkinShape::Shape Shape = FFSkinShape::Build(Field, FFSkinShape::Corners(Field), Base, Level);
		FView& View = Views.Add(Head.loom);
		View.Change = Head.change;
		View.Part = Head.part;
		View.Level = Level;
		if (Shape.Triangles.empty())
		{
			continue;
		}
		UStaticMeshComponent* Part = Build(*this, Shape, Material);
		Part->SetWorldLocationAndRotation(FFPlace::Vector(FFPlace::FromMillimetres(Head.low_x, Base, Head.low_z)), FQuat::Identity);
		Part->SetWorldScale3D(FVector(FFPlace::Built()));
		View.Drawn = Part;
	}
	for (const uint32 Loom : Gone)
	{
		Drop(Loom);
	}
}
