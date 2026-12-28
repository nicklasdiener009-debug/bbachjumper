// Tools of the hands that are put together from parts: head, haft and what is bound around it, each a mesh of its own
// that takes the look of what it is made of. Which parts there are is in FFToolParts.h.
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "FFInside.h"
#include "FFLinkSubsystem.h"
#include "Materials/MaterialInstanceDynamic.h"

using namespace FFPerson;

UStaticMesh* AFFPeople::ToolPart(const FString& Name)
{
	if (const TObjectPtr<UStaticMesh>* Known = ToolParts.Find(Name))
	{
		return *Known;
	}
	UStaticMesh* Mesh = LoadObject<UStaticMesh>(nullptr, *FString::Printf(TEXT("/Game/Made/People/%s.%s"), *Name, *Name), nullptr, LOAD_NoWarn | LOAD_Quiet);
	ToolParts.Add(Name, Mesh);
	return Mesh;
}

bool AFFPeople::PutTogether(const UFFLinkSubsystem& Link, int32 Item, const FfTool* Made, FFHeldTool& Out)
{
	if (Item < 0)
	{
		return false;
	}
	const FString* Id = In->ItemNames.Find(Item);
	if (!Id)
	{
		char Name[64] = {};
		Link.Library().name(Link.Client(), FF_ITEM, Item, Name, sizeof(Name));
		Id = &In->ItemNames.Add(Item, UTF8_TO_TCHAR(Name));
	}
	const FfTool Is = Made ? *Made : FfTool{};
	FFToolParts::Tool Tool;
	if (!FFToolParts::Find(TCHAR_TO_UTF8(**Id), Is.head, Is.metal, Is.haft, Is.binding, Tool))
	{
		return false;
	}
	const FString Shape = UTF8_TO_TCHAR(Tool.Shape);
	Out.Head = ToolPart(FString::Printf(TEXT("tool_head_%s"), UTF8_TO_TCHAR(Tool.Head)));
	Out.Haft = ToolPart(FString::Printf(TEXT("tool_haft_%s_%s"), *Shape, UTF8_TO_TCHAR(FFToolParts::HaftNames[Tool.Haft])));
	Out.Wrap = Tool.Wrap ? ToolPart(FString::Printf(TEXT("tool_wrap_%s_%s"), *Shape, UTF8_TO_TCHAR(FFToolParts::WrapNames[Tool.Wrap]))) : nullptr;
	Out.Is = Tool;
	Out.bRod = Shape == TEXT("rod");
	return Out.Head && Out.Haft; // an older pack has none
}

/// What the parts of a mesh are of goes to its materials, which are all M_tool_… of unreal/Make/people.py.
void AFFPeople::PaintTool(UStaticMeshComponent* On, UStaticMesh* Mesh, const FFToolParts::Stuff& Stuff, uint32 Known)
{
	TPair<const UObject*, uint32>& Done = In->Painted.FindOrAdd(On);
	const TPair<const UObject*, uint32> Now(Mesh, 0x80000000u | Known);
	if (On->GetStaticMesh() != Mesh)
	{
		On->SetStaticMesh(Mesh);
	}
	if (Done == Now)
	{
		return;
	}
	Done = Now;
	On->EmptyOverrideMaterials();
	const TArray<FName> Slots = On->GetMaterialSlotNames();
	for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
	{
		// Rings and wedges stay iron, and a ground edge is bright whatever it is of.
		const FString Name = Slots[Slot].ToString();
		if (!Name.StartsWith(TEXT("tool_")) || Name.StartsWith(TEXT("tool_fitting")))
		{
			continue;
		}
		if (UMaterialInstanceDynamic* With = On->CreateDynamicMaterialInstance(Slot))
		{
			With->SetVectorParameterValue(TEXT("Metal"), FLinearColor(Stuff.Colour[0], Stuff.Colour[1], Stuff.Colour[2]));
			With->SetScalarParameterValue(TEXT("Rough"), Stuff.Rough);
			With->SetScalarParameterValue(TEXT("Shine"), Stuff.Shine);
			With->SetScalarParameterValue(TEXT("Grain"), float(Stuff.Grain));
		}
	}
}

void AFFPeople::ShowTool(UStaticMeshComponent* Tool, const FFHeldTool& Held_)
{
	FInside::FMade& Made = In->Made.FindOrAdd(Tool);
	if (!Made.Haft)
	{
		for (UStaticMeshComponent** Part : {&Made.Haft, &Made.Wrap})
		{
			*Part = NewTool();
			(*Part)->AttachToComponent(Tool, FAttachmentTransformRules::KeepRelativeTransform);
			// Seen as the head is: before the own eyes, or on somebody up to the same distance.
			(*Part)->FirstPersonPrimitiveType = Tool->FirstPersonPrimitiveType;
			(*Part)->SetCastShadow(Tool->CastShadow);
			(*Part)->SetCullDistance(Tool->LDMaxDrawDistance);
			(*Part)->MarkRenderStateDirty();
		}
	}
	Made.Head = Held_.Head;
	Made.bWrap = Held_.Wrap != nullptr;
	PaintTool(Tool, Held_.Head, Held_.Is.Metal, Held_.Is.Of);
	PaintTool(Made.Haft, Held_.Haft, FFToolParts::Hafts[Held_.Is.Haft], Held_.Is.Haft);
	if (Held_.Wrap)
	{
		PaintTool(Made.Wrap, Held_.Wrap, FFToolParts::Wraps[Held_.Is.Wrap], Held_.Is.Wrap);
	}
}

/// Haft and wrap are there as long as the head is: whoever takes something else into the hand only changes that.
void AFFPeople::FollowTools()
{
	for (const TPair<UStaticMeshComponent*, FInside::FMade>& One : In->Made)
	{
		const bool bThere = One.Key->IsVisible() && One.Key->GetStaticMesh() == One.Value.Head;
		One.Value.Haft->SetVisibility(bThere);
		One.Value.Wrap->SetVisibility(bThere && One.Value.bWrap);
	}
}

/// A rod points ahead and a little up, from the right hand, its fork or needle level.
FTransform AFFPeople::RodInHand(const std::vector<Place>& Bones) const
{
	const Place Both = In->Moves.HeldInBoth(Bones);
	const Vec Across = Both.R * Vec{1, 0, 0}, Ahead = Both.R * Vec{0, 0, 1}, Upwards = Both.R * Vec{0, 1, 0};
	const Vec Along = Ahead * 0.96f + Upwards * 0.28f;
	return FFPersonSpace::To(Place{Quat::Of(Along, Across, Along.Cross(Across)), In->Moves.Held(Bones).P});
}
