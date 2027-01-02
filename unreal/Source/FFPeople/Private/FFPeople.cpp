#include "FFPeople.h"

#include "Camera/CameraComponent.h"
#include "Camera/PlayerCameraManager.h"
#include "Components/PointLightComponent.h"
#include "Components/SkeletalMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/GameInstance.h"
#include "Engine/SkeletalMesh.h"
#include "Engine/StaticMesh.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "FFInside.h"
#include "FFLinkSubsystem.h"
#include "FFLook.h"
#include "FFVillagers.h"
#include "GameFramework/Pawn.h"
#include "GameFramework/PlayerController.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Modules/ModuleManager.h"

IMPLEMENT_MODULE(FDefaultModuleImpl, FFPeople)
DEFINE_LOG_CATEGORY(LogFFPeople);

using namespace FFPerson;

namespace
{
	/// From here on the next simpler body, in centimetres.
	constexpr double SimplerFrom[] = {1200.0, 3500.0};
	/// Nobody is drawn beyond this.
	constexpr float SeenTo = 40000.f;
	/// Height of a saddle above the ground, in metres.
	constexpr float Saddle = 1.35f;
	/// Height of the deck of a steam wagon, in metres.
	constexpr float WagonDeck = 0.9f;
	/// Villagers are numbered from here on, above any player and below the guards. Nearer than this a place is peopled.
	constexpr uint32 Villagers = 0x40000000u;
	/// The clockwork apprentices, by their stands, below them (`FF_APPRENTICES`). They are smaller than a grown worker.
	constexpr double ApprenticeTall = 0.9;
	bool IsApprentice(uint32 Player) { return Player >= FF_APPRENTICES && Player < Villagers; }
	constexpr double Peopled = 90.0; // metres
	/// What the Smith and the Millwright have each: with hair, with the cap and for under a helmet, the same for under armour,
	/// then the armour, and what fills its gaps.
	constexpr const TCHAR* GuildNames[] = {TEXT(""), TEXT("_cap"), TEXT("_helm"), TEXT("_field"), TEXT("_cap_field"), TEXT("_helm_field"),
		TEXT("_padded_head"), TEXT("_padded_body"), TEXT("_padded_limbs"), TEXT("_riveted_head"), TEXT("_riveted_body"), TEXT("_riveted_limbs"),
		TEXT("_plate_head"), TEXT("_plate_body"), TEXT("_plate_limbs"), TEXT("_liner_body"), TEXT("_liner_limbs"), TEXT("_liner_team")};
	constexpr int32 GuildParts = UE_ARRAY_COUNT(GuildNames), GuildField = 3, GuildArmour = 6, GuildLiner = 15, GuildTeam = 17;

	template <class T> T* Asset(const TCHAR* Name)
	{
		return LoadObject<T>(nullptr, *FString::Printf(TEXT("/Game/Made/People/%s.%s"), Name, Name), nullptr, LOAD_NoWarn | LOAD_Quiet);
	}
}

AFFPeople::AFFPeople()
{
	PrimaryActorTick.bCanEverTick = true;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
	RootComponent->SetMobility(EComponentMobility::Movable);
	Gleam = CreateDefaultSubobject<UPointLightComponent>(TEXT("Gleam"));
	Gleam->SetupAttachment(RootComponent);
	Gleam->SetMobility(EComponentMobility::Movable);
	Gleam->SetIntensityUnits(ELightUnits::Candelas);
	Gleam->SetIntensity(90.f);
	Gleam->SetLightColor(FLinearColor(1.f, 0.62f, 0.18f));
	Gleam->SetAttenuationRadius(900.f);
	Gleam->SetSourceRadius(12.f);
	Gleam->SetCastShadows(false);
	Gleam->SetVisibility(false);
}

AFFPeople* AFFPeople::Of(const UWorld* World)
{
	const TActorIterator<AFFPeople> Found(World);
	return Found ? *Found : nullptr;
}

void AFFPeople::Hide(uint32 Player, bool bByOthers)
{
	if (bByOthers)
	{
		Hidden.Add(Player);
	}
	else
	{
		Hidden.Remove(Player);
	}
}

void AFFPeople::BeginPlay()
{
	Super::BeginPlay();
	if (!Load())
	{
		SetActorTickEnabled(false);
		return;
	}
	if (UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>())
	{
		Listening = Link->OnFrame.AddUObject(this, &AFFPeople::OnFrame);
	}
}

void AFFPeople::EndPlay(const EEndPlayReason::Type Why)
{
	if (UFFLinkSubsystem* Link = GetGameInstance() ? GetGameInstance()->GetSubsystem<UFFLinkSubsystem>() : nullptr)
	{
		Link->OnFrame.Remove(Listening);
	}
	Super::EndPlay(Why);
}

/// Says in one line what is missing.
bool AFFPeople::Load()
{
	const TSharedPtr<FInside> New = MakeShared<FInside>();
	const auto Missing = [](const FString& What)
	{
		UE_LOG(LogFFPeople, Warning, TEXT("No people: %s. Run unreal/make.py models assets with the pack `people-1`"), *What);
		return false;
	};
	TArray<uint8> Bytes;
	std::string Why;
	if (!FFileHelper::LoadFileToArray(Bytes, *(FPaths::ProjectDir() / TEXT("Data/Made/models/people/motion.bin")), FILEREAD_Silent))
	{
		return Missing(TEXT("motion.bin is missing"));
	}
	if (!New->Moves.Read(Bytes.GetData(), Bytes.Num(), Why))
	{
		return Missing(FString(TEXT("motion.bin: ")) + UTF8_TO_TCHAR(Why.c_str()));
	}
	for (const TCHAR* Name : {TEXT("SK_worker"), TEXT("SK_worker_1"), TEXT("SK_worker_2")})
	{
		USkeletalMesh* Mesh = Asset<USkeletalMesh>(Name);
		FFFPersonSuit Suit;
		if (!Mesh && !Meshes.IsEmpty())
		{
			break; // The nearer body goes on.
		}
		if (!Mesh || !Suit.Load(New->Moves, *Mesh))
		{
			Meshes.Reset();
			return Missing(FString(Name) + (Mesh ? TEXT(" has other bones than motion.bin") : TEXT(" is missing")));
		}
		Meshes.Add(Mesh);
		New->Suits.Add(MoveTemp(Suit));
	}
	for (const TCHAR* Name : {TEXT("SK_worker_bare"), TEXT("SK_worker_1_bare"), TEXT("SK_worker_2_bare")})
	{
		Bares.Add(Asset<USkeletalMesh>(Name));
	}
	for (const TCHAR* Name : {TEXT("hat"), TEXT("straw"), TEXT("headcloth"), TEXT("coif"), TEXT("hood"), TEXT("cape"), TEXT("shawl"), TEXT("kirtle"), TEXT("basket"), TEXT("bundle"), TEXT("hair"), TEXT("bun"), TEXT("beard"), TEXT("longbeard"), TEXT("tunic"), TEXT("cropped"), TEXT("bob"), TEXT("braid"), TEXT("moustache"), TEXT("workcap")})
	{
		Folk.Add(Asset<USkeletalMesh>(*FString::Printf(TEXT("SK_folk_%s"), Name)));
	}
	for (const TCHAR* Name : {TEXT("SK_player_woman"), TEXT("SK_player_old"), TEXT("SK_player_round"), TEXT("SK_player_matron")})
	{
		OtherFaces.Add(Asset<USkeletalMesh>(Name));
	}
	check(OtherFaces.Num() == FFLook::Faces - 1);
	for (const TCHAR* Who : {TEXT("smith"), TEXT("wright")})
	{
		for (const TCHAR* Name : GuildNames)
		{
			Guild.Add(Asset<USkeletalMesh>(*FString::Printf(TEXT("SK_guild_%s%s"), Who, Name)));
		}
	}
	for (const TCHAR* Name : {TEXT("SK_villager"), TEXT("SK_villager_soft"), TEXT("SK_villager_old")})
	{
		VillageBodies.Add(Asset<USkeletalMesh>(Name));
	}
	check(VillageBodies.Num() == int32(FFVillage::Face::Many));
	check(Folk.Num() == int32(FFVillage::Folk::Many));
	Apprentice = Asset<USkeletalMesh>(TEXT("SK_player_apprentice"));
	if (Apprentice && !New->ApprenticeSuit.Load(New->Moves, *Apprentice))
	{
		UE_LOG(LogFFPeople, Warning, TEXT("No apprentices' body: SK_player_apprentice has other bones than motion.bin"));
		Apprentice = nullptr;
	}
	Guard = Asset<USkeletalMesh>(TEXT("SK_guard"));
	if (Guard && !New->GuardSuit.Load(New->Moves, *Guard))
	{
		UE_LOG(LogFFPeople, Warning, TEXT("No guards' body: SK_guard has other bones than motion.bin"));
		Guard = nullptr;
	}
	// In the order of HandTool.
	HandTools = {nullptr, Asset<UStaticMesh>(TEXT("hammer")), Asset<UStaticMesh>(TEXT("tool_axe")), Asset<UStaticMesh>(TEXT("tool_pick")),
		Asset<UStaticMesh>(TEXT("food_bread")), Asset<UStaticMesh>(TEXT("food_mug")), Asset<UStaticMesh>(TEXT("bandage_roll"))};
	MakeRipples();
	// The longsword comes with the fighters' pack, if not with ours.
	UStaticMesh* Long = Asset<UStaticMesh>(TEXT("longsword"));
	Long = Long ? Long : LoadObject<UStaticMesh>(nullptr, TEXT("/Game/Made/Fighters/longsword.longsword"), nullptr, LOAD_NoWarn | LOAD_Quiet);
	Weapons = {Long, Asset<UStaticMesh>(TEXT("axe")), Asset<UStaticMesh>(TEXT("mace")), Asset<UStaticMesh>(TEXT("dagger")), nullptr,
		Asset<UStaticMesh>(TEXT("bow")), Long, Asset<UStaticMesh>(TEXT("staff_gale")), Asset<UStaticMesh>(TEXT("staff_frost")), Asset<UStaticMesh>(TEXT("staff_ember"))};
	Fittings = {Asset<UStaticMesh>(TEXT("fit_counterweight")), Asset<UStaticMesh>(TEXT("fit_heavy")), Asset<UStaticMesh>(TEXT("fit_broad"))};
	Shield = Asset<UStaticMesh>(TEXT("shield"));
	Arrow = Asset<UStaticMesh>(TEXT("arrow"));
	Metals = Asset<UMaterialInterface>(TEXT("M_steel"));
	WornMetals = Asset<UMaterialInterface>(TEXT("M_worn"));
	FindPlates();
	FindToolArm();
	Kerchief = Asset<USkeletalMesh>(TEXT("SK_sash"));
	HipCloth = Asset<USkeletalMesh>(TEXT("SK_sash_hip"));
	for (const TCHAR* Tier : {TEXT("padded"), TEXT("riveted"), TEXT("plate")})
	{
		for (const TCHAR* Part : {TEXT("head"), TEXT("body"), TEXT("limbs")})
		{
			Armour.Add(Asset<USkeletalMesh>(*FString::Printf(TEXT("SK_armour_%s_%s"), Tier, Part)));
		}
	}
	if (USkeletalMesh* Mesh = Asset<USkeletalMesh>(TEXT("SK_arms")); Mesh && New->ArmsSuit.Load(New->Moves, *Mesh))
	{
		New->ArmsPose = MakeUnique<PersonPose>(New->Moves, 0);
		for (uint32 I = 0; I < uint32(Does::Many); ++I)
		{
			// On a ladder the hands hold the rungs a little under the eyes: of somebody who looks level they are lifted into the picture.
			// A swing goes from behind the head to the feet, so what counts is where the blow lands: a little below the middle.
			New->Below[I] = I >= uint32(Does::Opening) && I <= uint32(Does::Shrinking) ? ActBelow(Does(I)) : Does(I) == Does::Climbing ? 52.f : Does(I) == Does::Chopping ? 59.f : Does(I) == Does::Mining || Does(I) == Does::Digging ? 66.f : Does(I) == Does::Reaping ? 62.f : FMath::RadiansToDegrees(New->Moves.Below(Does(I)));
		}
		Arms = NewBody(Mesh);
		ArmsTool = NewTool();
		ArmsExtra = NewTool();
		for (UPrimitiveComponent* Part : TArray<UPrimitiveComponent*>{Arms, ArmsTool, ArmsExtra})
		{
			// Drawn a little smaller and nearer to the eyes, so that no wall is in the way. Throws no shadow on the world.
			Part->FirstPersonPrimitiveType = EFirstPersonPrimitiveType::FirstPerson;
			Part->SetCastShadow(false);
			Part->MarkRenderStateDirty();
		}
		Reins = {NewTool(), NewTool()};
		for (UStaticMeshComponent* Strap : Reins)
		{
			Strap->SetStaticMesh(Asset<UStaticMesh>(TEXT("rein")));
			Strap->SetCastShadow(false);
		}
		Arms->VisibilityBasedAnimTickOption = EVisibilityBasedAnimTickOption::AlwaysTickPoseAndRefreshBones;
		Arms->SetBoundsScale(4.f); // they are lifted away from where the model has them
		ArmsTool->AttachToComponent(Arms, FAttachmentTransformRules::KeepRelativeTransform);
		ArmsExtra->AttachToComponent(Arms, FAttachmentTransformRules::KeepRelativeTransform);
	}
	In = New;
	return true;
}

/// Hidden, until somebody needs it.
USkeletalMeshComponent* AFFPeople::NewBody(USkeletalMesh* Mesh)
{
	USkeletalMeshComponent* Body = NewObject<USkeletalMeshComponent>(this);
	Body->SetSkeletalMeshAsset(Mesh);
	Body->SetAnimInstanceClass(UFFPersonBody::StaticClass());
	Body->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Body->VisibilityBasedAnimTickOption = EVisibilityBasedAnimTickOption::OnlyTickPoseWhenRendered;
	// Those of the model, with room for a run and a raised hammer: cheaper than looking at every bone.
	Body->bComponentUseFixedSkelBounds = true;
	Body->SetBoundsScale(1.5f);
	Body->SetVisibility(false);
	Body->SetupAttachment(RootComponent);
	Body->RegisterComponent();
	AddInstanceComponent(Body);
	// First we say how the bones are, then Unreal takes them.
	Body->AddTickPrerequisiteActor(this);
	return Body;
}

UStaticMeshComponent* AFFPeople::NewTool()
{
	UStaticMeshComponent* Tool = NewObject<UStaticMeshComponent>(this);
	Tool->SetMobility(EComponentMobility::Movable);
	Tool->bAffectDistanceFieldLighting = false;
	Tool->SetStaticMesh(HandTools[int32(HandTool::Hammer)]);
	Tool->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Tool->SetVisibility(false);
	Tool->SetupAttachment(RootComponent);
	Tool->RegisterComponent();
	AddInstanceComponent(Tool);
	return Tool;
}

int32 AFFPeople::TakeBody()
{
	TSet<int32> Used;
	for (const TPair<uint32, FPerson>& One : In->People)
	{
		Used.Add(One.Value.Body);
	}
	for (int32 I = 0; I < Bodies.Num(); ++I)
	{
		if (!Used.Contains(I))
		{
			return I;
		}
	}
	USkeletalMeshComponent* Body = NewBody(Meshes[0]);
	Body->SetCullDistance(SeenTo);
	Bodies.Add(Body);
	for (TArray<TObjectPtr<UStaticMeshComponent>>* To : {&Tools, &Extras})
	{
		UStaticMeshComponent* Tool = NewTool();
		Tool->SetCullDistance(5000.f);
		Tool->AttachToComponent(Body, FAttachmentTransformRules::KeepRelativeTransform);
		To->Add(Tool);
	}
	Sashes.Add(NewWorn(Body));
	Beards.Add(NewWorn(Body));
	for (int32 Part = 0; Part < 3; ++Part)
	{
		Worn.Add(NewWorn(Body));
	}
	return Bodies.Num() - 1;
}

USkeletalMeshComponent* AFFPeople::NewWorn(USkeletalMeshComponent* Body)
{
	USkeletalMeshComponent* Piece = NewObject<USkeletalMeshComponent>(this);
	Piece->SetCollisionEnabled(ECollisionEnabled::NoCollision);
	Piece->SetVisibility(false);
	Piece->SetupAttachment(Body);
	Piece->RegisterComponent();
	AddInstanceComponent(Piece);
	// It moves as the body under it does.
	Piece->SetLeaderPoseComponent(Body);
	Piece->SetCullDistance(SeenTo);
	return Piece;
}

void AFFPeople::Leave(FPerson& One)
{
	DropToolArm(One.ToolArm);
	if (One.Body != INDEX_NONE)
	{
		Bodies[One.Body]->SetVisibility(false);
		Tools[One.Body]->SetVisibility(false);
		Extras[One.Body]->SetVisibility(false);
		Sashes[One.Body]->SetVisibility(false);
		Beards[One.Body]->SetVisibility(false);
		for (int32 Part = 0; Part < 3; ++Part)
		{
			Worn[One.Body * 3 + Part]->SetVisibility(false);
		}
	}
	One.Body = One.Level = INDEX_NONE;
	One.Team = MAX_uint32;
}

UStaticMesh* AFFPeople::Weapon(uint32 Which) const
{
	return Weapons.IsValidIndex(int32(Which)) ? Weapons[Which].Get() : nullptr;
}

namespace FFStuffs
{
	/// The places in the list of `Paint` below. The first fourteen are the heads of FfSword.made.
	enum : uint32 { AsItIs = 0, Iron = 2, Bronze, Crucible, Damask, Sky, Copper, Brass, Lead, Silver, Gold, Birch, Pine, Steel, Rope, Linen, Wool, Silk, Hide };
	constexpr uint32 OfHandles[] = {AsItIs, AsItIs, Iron, Steel, Brass, Birch, Pine};
	constexpr uint32 OfWraps[] = {AsItIs, AsItIs, Rope, Linen, Wool, Silk, Silver, Sky};
	constexpr uint32 OfFittings[] = {AsItIs, Lead, Copper, Bronze, Brass, Steel, Silver, Gold};
	constexpr uint32 OfShells[] = {AsItIs, Iron, Bronze, Crucible, Damask, Sky, Copper, Brass, Silver, Gold};
	constexpr uint32 OfCloths[] = {AsItIs, Wool, Silk, Hide};

	template <uint32 N> constexpr uint32 Of(const uint32 (&List)[N], uint32 Which) { return Which < N ? List[Which] : uint32(AsItIs); }
}

FTransform AFFPeople::ThingInHand(const UStaticMesh* Mesh, FFPerson::Does What, const std::vector<FFPerson::Place>& Bones) const
{
	// Goods are drawn as they lie on a belt: some are larger than what a hand picks up or two hands work on.
	const float Most = What == Does::Crafting ? 20.f : What == Does::Stooping ? 24.f : 0.f;
	FTransform Is(FFPersonSpace::To(What == Does::Crafting ? In->Moves.HeldInBoth(Bones) : In->Moves.Held(Bones)));
	if (Mesh && Most > 0.f)
	{
		const FBox Box = Mesh->GetBoundingBox();
		const double Scale = FMath::Min(1.0, Most / FMath::Max(1.0, Box.GetSize().GetMax()));
		Is = FTransform(Is.GetRotation(), Is.TransformPosition(-Box.GetCenter() * Scale), FVector(Scale));
	}
	return Is;
}

void AFFPeople::Paint(UMeshComponent* On, const UObject* Mesh, uint32 Metal, uint32 Handle, uint32 Cloth, uint32 Worn_)
{
	TPair<const UObject*, uint32>& Done = In->Painted.FindOrAdd(On);
	const TPair<const UObject*, uint32> Now(Mesh, Metal | Handle << 8 | Cloth << 16 | Worn_ << 24);
	if (Done == Now)
	{
		return;
	}
	Done = Now;
	// Overrides go by number, and another mesh has other materials under the same numbers.
	On->EmptyOverrideMaterials();
	// The colour, how rough, how much of a metal.
	struct FStuff { FLinearColor Colour; float Rough, Shine; };
	static const FStuff All[] = {
		{{0.27f, 0.15f, 0.065f}, 0.72f, 0.f}, // oak
		{{0.20f, 0.19f, 0.19f}, 0.62f, 1.f},  // iron
		{{0.62f, 0.33f, 0.12f}, 0.38f, 1.f},  // bronze
		{{0.55f, 0.58f, 0.66f}, 0.26f, 1.f},  // crucible steel
		{{0.24f, 0.25f, 0.36f}, 0.30f, 1.f},  // damask
		{{0.42f, 0.68f, 0.78f}, 0.18f, 1.f},  // sky steel
		{{0.80f, 0.34f, 0.20f}, 0.36f, 1.f},  // copper
		{{0.72f, 0.52f, 0.20f}, 0.32f, 1.f},  // brass
		{{0.13f, 0.14f, 0.17f}, 0.74f, 1.f},  // lead
		{{0.86f, 0.85f, 0.82f}, 0.20f, 1.f},  // silver
		{{0.98f, 0.66f, 0.20f}, 0.22f, 1.f},  // gold
		{{0.56f, 0.42f, 0.25f}, 0.66f, 0.f},  // birch
		{{0.44f, 0.25f, 0.10f}, 0.74f, 0.f},  // pine
		{{0.45f, 0.45f, 0.46f}, 0.42f, 1.f},  // steel
		{{0.34f, 0.24f, 0.12f}, 0.95f, 0.f},  // rope
		{{0.46f, 0.40f, 0.30f}, 0.90f, 0.f},  // linen
		{{0.20f, 0.21f, 0.25f}, 0.95f, 0.f},  // wool
		{{0.36f, 0.05f, 0.08f}, 0.38f, 0.f},  // silk
		{{0.16f, 0.08f, 0.04f}, 0.60f, 0.f}}; // leather
	const bool bScratched = Worn_ && WornMetals;
	if (!Metals || !(Metal | Handle | Cloth | uint32(bScratched)))
	{
		return;
	}
	const TArray<FName> Slots = On->GetMaterialSlotNames();
	for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
	{
		const FString Name = Slots[Slot].ToString();
		const auto Is = [&Name](const TCHAR* Start) { return Name.StartsWith(Start); };
		// The longsword has its edges apart. Shafts are of wood or cast iron, and all fittings are cast.
		const bool bMail = Is(TEXT("mail")) || Is(TEXT("links"));
		const uint32 Which = bMail || Is(TEXT("steel")) || Is(TEXT("edge")) || Is(TEXT("plate")) || Is(TEXT("pewter")) ? Metal
			: Is(TEXT("wood")) || Is(TEXT("iron_cast")) ? Handle
			: Is(TEXT("leather")) || Is(TEXT("quilt")) || Is(TEXT("hide_dark")) || Is(TEXT("felt")) ? Cloth : 0;
		const bool bBlack = Is(TEXT("black")) || Is(TEXT("gunmetal")), bPlate = Is(TEXT("plate")) || Is(TEXT("pewter"));
		const bool bBare = bScratched && Which == 0 && (bBlack || bPlate || Is(TEXT("steel"))); // as the mesh has it
		if ((Which == 0 && !bBare) || Which > UE_ARRAY_COUNT(All))
		{
			continue;
		}
		if (UMaterialInstanceDynamic* With = On->CreateDynamicMaterialInstance(Slot, bScratched && !bMail ? WornMetals : Metals))
		{
			// As in unreal/Make/people.py.
			static const FStuff Black = {{0.035f, 0.035f, 0.04f}, 0.35f, 1.f}, Plate = {{0.30f, 0.30f, 0.32f}, 0.4f, 1.f}, Steel = {{0.45f, 0.45f, 0.46f}, 0.42f, 1.f};
			const FStuff& Stuff = Which ? All[Which - 1] : bBlack ? Black : bPlate ? Plate : Steel;
			if (bScratched)
			{
				With->SetScalarParameterValue(TEXT("Worn"), float(FMath::Min(Worn_, 3u)) / 3.f);
			}
			// Between the rings it is dark.
			With->SetVectorParameterValue(TEXT("Metal"), bMail ? Stuff.Colour * 0.5f : Stuff.Colour);
			With->SetScalarParameterValue(TEXT("Rough"), bMail ? FMath::Max(Stuff.Rough, 0.5f) : Stuff.Rough);
			With->SetScalarParameterValue(TEXT("Shine"), Stuff.Shine);
		}
	}
}

void AFFPeople::PaintShell(UMeshComponent* On, const UObject* Mesh, uint32 Tier, uint32 Shell, uint32 State)
{
	const bool bCloth = Tier == 1;
	Paint(On, Mesh, bCloth ? 0 : FFStuffs::Of(FFStuffs::OfShells, Shell), 0, bCloth ? FFStuffs::Of(FFStuffs::OfCloths, Shell) : 0, State);
}

void AFFPeople::Arm(UStaticMeshComponent* Tool, UStaticMeshComponent* Extra, const FFPerson::Fighting& Is, const std::vector<Place>& Bones)
{
	// Where the grip ends below the guard, in metres: of the longsword, axe, mace, dagger, fists, bow, sword and staves.
	static const float Ends[] = {0.30f, 0.37f, 0.36f, 0.13f, 0.f, 0.075f, 0.30f, 0.82f, 0.82f, 0.82f};
	const auto Put = [this](UStaticMeshComponent* On, UStaticMesh* Mesh, const Place& At, float Size, uint32 Metal, uint32 Handle, uint32 Wrap)
	{
		On->SetVisibility(Mesh != nullptr);
		if (!Mesh)
		{
			return;
		}
		if (On->GetStaticMesh() != Mesh)
		{
			On->SetStaticMesh(Mesh);
		}
		FTransform To = FFPersonSpace::To(At);
		To.SetScale3D(FVector(Size));
		On->SetRelativeTransform(To);
		Paint(On, Mesh, Metal, Handle, Wrap);
	};
	// A long shaft and a short grip, as content/source/fights.json has them. The sword beside a shield is a short one.
	const float Grip = Is.Made[1] == 2 ? 1.12f : Is.Made[1] == 3 ? 0.88f : 1.f;
	const float Size = Grip * (Is.Weapon == 6 ? 0.79f : 1.f);
	const Place At = In->Moves.Wielded(Bones);
	Put(Tool, Weapon(Is.Weapon), At, Size, Is.Made[0], FFStuffs::Of(FFStuffs::OfHandles, Is.Made[3]), FFStuffs::Of(FFStuffs::OfWraps, Is.Made[4]));
	if (Is.Weapon == 6)
	{
		Put(Extra, Shield, In->Moves.Strapped(Bones), 1.f, Is.Made[0], 0, 0);
	}
	else if (Is.Drawn > 0.f)
	{
		Put(Extra, Arrow, In->Moves.Nocked(Bones), 1.f, 0, 0, 0);
	}
	else
	{
		const bool bFitted = Weapon(Is.Weapon) && Fittings.IsValidIndex(int32(Is.Made[2]) - 1) && Is.Weapon < UE_ARRAY_COUNT(Ends);
		const Vec Off = bFitted && Is.Made[2] == 1 ? Vec{0, -Ends[Is.Weapon] * Size, 0} : Vec{};
		Put(Extra, bFitted ? Fittings[Is.Made[2] - 1].Get() : nullptr, Place{At.R, At * Off}, 1.f, 0, FFStuffs::Of(FFStuffs::OfFittings, Is.Made[5]), 0);
	}
}

void AFFPeople::Dress(FPerson& One, const FfBody& Is, const FFPerson::Fighting* Wears, bool bNear)
{
	const auto Put = [this](USkeletalMeshComponent* Piece, USkeletalMesh* Mesh)
	{
		if (Mesh && Piece->GetSkeletalMeshAsset() != Mesh)
		{
			Piece->SetSkeletalMeshAsset(Mesh);
			Piece->EmptyOverrideMaterials(); // a villager may have worn it before, in a dye
			In->Toned.Remove(Piece);
			In->Painted.Remove(Piece);
		}
		Piece->SetVisibility(Mesh != nullptr);
	};
	const auto Tier = [Wears, bNear](int32 Part) { return bNear && Wears && Wears->Armour[Part] <= 3 ? Wears->Armour[Part] : 0u; };
	using Cut = FFVillage::Folk;
	constexpr Cut Hairs[FFLook::Hairs] = {Cut::Hair, Cut::Cropped, Cut::Bob, Cut::Bun, Cut::Braid};
	constexpr Cut Chins[FFLook::Beards] = {Cut::Moustache, Cut::Beard, Cut::LongBeard};
	const FFLook::Choices Look = FFLook::Of(Is.look);
	const uint32 Tint = FFVillage::Dyes + FMath::Min(Look.Tint, FFVillage::Hairs - 1);
	// The body of the worker has a cap with brown hair of its own, also from afar.
	const bool bOwnCap = !Look.bBare && !Look.Face && !Look.Tint;
	// The Smith and the Millwright have their own of everything. Without their models they look like anybody else.
	const auto OfGuild = [this, &Look](int32 Which) -> USkeletalMesh*
	{
		const int32 At = (Look.Figure - 1) * GuildParts + Which;
		return Look.Figure > 0 && Guild.IsValidIndex(At) ? Guild[At].Get() : nullptr;
	};
	// Armour goes over clothes that are made for it, which also fill what has none.
	const bool bField = Tier(1) || Tier(2);
	USkeletalMesh* const Figure = OfGuild((bField ? GuildField : 0) + (Tier(0) ? 2 : Look.bBare ? 0 : 1));
	for (int32 Part = 0; Part < 3; ++Part)
	{
		if (!Figure && Part == 0 && !Tier(0) && !bOwnCap)
		{
			// No braid through a breastplate.
			const Cut Hair = Hairs[FMath::Min(Look.Hair, FFLook::Hairs - 1)];
			Wear(Worn[One.Body * 3], int32(!Look.bBare ? Cut::WorkCap : Hair == Cut::Braid && Tier(1) ? Cut::Bun : Hair), Tint);
			continue;
		}
		USkeletalMeshComponent* Piece = Worn[One.Body * 3 + Part];
		USkeletalMesh* Mesh = Tier(Part) ? Armour[(Tier(Part) - 1) * 3 + Part].Get() : nullptr;
		if (Figure)
		{
			Mesh = Tier(Part) ? OfGuild(GuildArmour + (Tier(Part) - 1) * 3 + Part) : bField && Part ? OfGuild(GuildLiner + Part - 1) : nullptr;
		}
		if (!Tier(Part))
		{
			ShowPlates(Piece, nullptr, 0); // it may have been worn armour
		}
		Put(Piece, Mesh);
		if (Mesh && Tier(Part))
		{
			PaintShell(Piece, Mesh, Tier(Part), Wears->Shell[Part], Wears->Plates[Part]);
			ShowPlates(Piece, Mesh, Wears->Plates[Part]);
		}
	}
	USkeletalMeshComponent* Cloth = Sashes[One.Body];
	USkeletalMesh* Sash = Figure && bField ? OfGuild(GuildTeam) : Tier(1) ? HipCloth.Get() : Kerchief.Get();
	const bool bAnew = One.Team != Is.team || Cloth->GetSkeletalMeshAsset() != Sash;
	Put(Cloth, Sash);
	if (bAnew && Sash)
	{
		One.Team = Is.team;
		if (UMaterialInstanceDynamic* Paint = Cloth->CreateAndSetMaterialInstanceDynamic(0))
		{
			Paint->SetVectorParameterValue(TEXT("Colour"), FFTeamColours[Is.team % UE_ARRAY_COUNT(FFTeamColours)]);
		}
	}
	// A helmet of iron closes over the chin.
	const bool bChin = !Figure && Look.Beard && FFLook::Bearded(Look.Face) && Tier(0) < 2;
	Wear(Beards[One.Body], bChin ? int32(Chins[Look.Beard - 1]) : INDEX_NONE, Tint);
	if (Figure)
	{
		// Close by and far off the same: Unreal has simpler ones of it.
		USkeletalMeshComponent* Body = Bodies[One.Body];
		if (Body->GetSkeletalMeshAsset() != Figure)
		{
			Body->SetSkeletalMeshAsset(Figure);
		}
		Tone(Body, Is.look);
		return;
	}
	Undress(One, Is.look, Tier(0) || !bOwnCap);
}

void AFFPeople::Undress(FPerson& One, uint32 Look, bool bHeadwear)
{
	USkeletalMeshComponent* Body = Bodies[One.Body];
	const int32 Face = FFLook::Of(Look).Face - 1;
	if (USkeletalMesh* Other = OtherFaces.IsValidIndex(Face) ? OtherFaces[Face].Get() : nullptr)
	{
		// Close by and far off the same: Unreal has simpler ones of it.
		if (Body->GetSkeletalMeshAsset() != Other)
		{
			Body->SetSkeletalMeshAsset(Other);
		}
	}
	else if (USkeletalMesh* Bare = Bares.IsValidIndex(One.Level) ? Bares[One.Level].Get() : nullptr)
	{
		// No cap under a helmet, a hood or hair.
		USkeletalMesh* Under = bHeadwear ? Bare : Meshes[One.Level].Get();
		if (Body->GetSkeletalMeshAsset() != Under)
		{
			Body->SetSkeletalMeshAsset(Under);
		}
	}
	Tone(Body, Look);
}

void AFFPeople::Wear(USkeletalMeshComponent* Piece, int32 Which, uint32 Dye)
{
	// Madder, woad, weld over woad, undyed grey, walnut, linen, ochre and faded plum: what the plants of this land give.
	// Then hair: brown, black, red, fair and grey.
	static const FLinearColor Dyes[] = {{.30f, .06f, .04f}, {.05f, .11f, .22f}, {.09f, .14f, .05f}, {.22f, .21f, .20f}, {.16f, .09f, .045f}, {.62f, .55f, .42f}, {.42f, .24f, .05f}, {.16f, .07f, .14f},
		{.09f, .045f, .02f}, {.02f, .015f, .012f}, {.24f, .09f, .03f}, {.36f, .24f, .11f}, {.30f, .29f, .28f}};
	static_assert(UE_ARRAY_COUNT(Dyes) == FFVillage::Dyes + FFVillage::Hairs);
	USkeletalMesh* Mesh = Folk.IsValidIndex(Which) ? Folk[Which].Get() : nullptr;
	Piece->SetVisibility(Mesh != nullptr);
	if (!Mesh)
	{
		return;
	}
	TPair<const USkeletalMesh*, uint32>& Done = In->Toned.FindOrAdd(Piece);
	const TPair<const USkeletalMesh*, uint32> Now(Mesh, Dye);
	if (Done == Now && Piece->GetSkeletalMeshAsset() == Mesh)
	{
		return;
	}
	Done = Now;
	if (Piece->GetSkeletalMeshAsset() != Mesh)
	{
		ShowPlates(Piece, nullptr, 0); // it may have been worn armour
		Piece->SetSkeletalMeshAsset(Mesh);
	}
	Piece->EmptyOverrideMaterials();
	const TArray<FName> Slots = Piece->GetMaterialSlotNames();
	for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
	{
		UMaterialInstanceDynamic* Paint = Slots[Slot].ToString().StartsWith(TEXT("folk")) ? Piece->CreateAndSetMaterialInstanceDynamic(Slot) : nullptr;
		if (Paint)
		{
			Paint->SetVectorParameterValue(TEXT("Colour"), Dyes[Dye % UE_ARRAY_COUNT(Dyes)]);
		}
	}
}

void AFFPeople::DressVillager(FPerson& One, const FfBody& Is)
{
	Sashes[One.Body]->SetVisibility(false); // of no team
	const FFVillage::Clothes& Has = *One.Wears;
	Wear(Worn[One.Body * 3], Has.Head, Has.Dye[0]);
	Wear(Worn[One.Body * 3 + 1], Has.Back, Has.Dye[1]);
	Wear(Worn[One.Body * 3 + 2], Has.Hips, Has.Dye[2]);
	Wear(Beards[One.Body], Has.Chin, Has.Dye[3]);
	// Close by and far off the same: Unreal has simpler ones of it.
	USkeletalMesh* Mesh = VillageBodies[int32(Has.Looks)].Get();
	USkeletalMeshComponent* Body = Bodies[One.Body];
	if (!Mesh)
	{
		Undress(One, Is.look, true);
		return;
	}
	if (Body->GetSkeletalMeshAsset() != Mesh)
	{
		Body->SetSkeletalMeshAsset(Mesh);
	}
	Tone(Body, Has.Skin);
}

void AFFPeople::Tone(USkeletalMeshComponent* Body, uint32 Look)
{
	TPair<const USkeletalMesh*, uint32>& Done = In->Toned.FindOrAdd(Body);
	const TPair<const USkeletalMesh*, uint32> Now(Body->GetSkeletalMeshAsset(), Look);
	if (Done == Now)
	{
		return;
	}
	Done = Now;
	// Overrides go by number, and another mesh has other materials under the same numbers.
	Body->EmptyOverrideMaterials();
	if (!Look)
	{
		return;
	}
	// What the character screen shows, `crates/menus/src/figure.rs`; the first is as painted.
	static const FColor Skin[] = {FColor(0xC0, 0x8A, 0x68), FColor(0xD9, 0xA9, 0x8A), FColor(0xA8, 0x70, 0x4C), FColor(0x7E, 0x4F, 0x35), FColor(0x57, 0x37, 0x2A)};
	static const FColor Dye[] = {FColor(0x8A, 0x7A, 0x5C), FColor(0x6E, 0x2A, 0x22), FColor(0x2E, 0x4A, 0x63), FColor(0x3F, 0x5A, 0x34), FColor(0x8C, 0x6A, 0x24), FColor(0x4A, 0x35, 0x50)};
	const auto Times = [](const FColor& Chosen, const FColor& Painted)
	{
		const FLinearColor A(Chosen), B(Painted);
		return FLinearColor(A.R / B.R, A.G / B.G, A.B / B.B);
	};
	const FFLook::Choices Chose = FFLook::Of(Look);
	const FLinearColor OnSkin = Times(Skin[FMath::Min<int32>(Chose.Skin, UE_ARRAY_COUNT(Skin) - 1)], Skin[0]);
	// The cloth is painted without a hue, so a dye goes over grey.
	const FLinearColor OnCloth = Chose.Dye ? Times(Dye[FMath::Min<int32>(Chose.Dye, UE_ARRAY_COUNT(Dye) - 1)], FColor(0x7B, 0x7B, 0x7B)) : FLinearColor::White;
	const TArray<FName> Slots = Body->GetMaterialSlotNames();
	for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
	{
		const FString Name = Slots[Slot].ToString();
		const bool bSkin = Name.StartsWith(TEXT("head")) || Name.StartsWith(TEXT("hand"));
		if (bSkin || Name.StartsWith(TEXT("cloth")))
		{
			if (UMaterialInstanceDynamic* Paint = Body->CreateAndSetMaterialInstanceDynamic(Slot))
			{
				Paint->SetVectorParameterValue(TEXT("Tone"), bSkin ? OnSkin : OnCloth);
			}
		}
	}
}

UStaticMesh* AFFPeople::InHand(const UFFLinkSubsystem& Link, int32 Item)
{
	if (Item < 0)
	{
		return nullptr;
	}
	if (const TObjectPtr<UStaticMesh>* Known = Held.Find(Item))
	{
		return *Known;
	}
	char Name[64] = {};
	Link.Library().name(Link.Client(), FF_ITEM, Item, Name, sizeof(Name));
	UStaticMesh* Mesh = Name[0] ? Asset<UStaticMesh>(UTF8_TO_TCHAR(Name)) : nullptr;
	// Tools of the hands have a model of their own for it: the other one lies on belts.
	Mesh = Mesh || !Name[0] ? Mesh : Asset<UStaticMesh>(*FString::Printf(TEXT("tool_%s"), UTF8_TO_TCHAR(Name)));
	// An iron one looks like the tools that everybody has at work.
	const FString Id = UTF8_TO_TCHAR(Name);
	Mesh = Mesh ? Mesh : Id.EndsWith(TEXT("_axe")) ? HandTools[int32(HandTool::Axe)].Get() : Id.EndsWith(TEXT("_pick")) ? HandTools[int32(HandTool::Pick)].Get() : nullptr;
	Held.Add(Item, Mesh);
	return Mesh;
}

/// What the catalogue says, once.
void AFFPeople::Learn(const UFFLinkSubsystem& Link)
{
	if (!In->bPlacesKnown && Link.Library().catalogue(Link.Client()))
	{
		In->Places.SetNumZeroed(int32(Link.Library().settlements(Link.Client(), nullptr, 0)));
		Link.Library().settlements(Link.Client(), In->Places.GetData(), size_t(In->Places.Num()));
		In->bPlacesKnown = true;
	}
	const FfCatalogue* All = In->bMountsKnown ? nullptr : Link.Library().catalogue(Link.Client());
	if (!All)
	{
		return;
	}
	for (size_t I = 0; I < All->buildable_count; ++I)
	{
		const FfBuildable& Is = All->buildables[I];
		if (Is.list == FF_TRANSPORT && Is.sort == FF_MOUNT)
		{
			In->Mounts.Add(Is.id);
		}
		if (Is.list == FF_TRANSPORT && Is.sort == FF_SKIFF)
		{
			In->Skiffs.Add(Is.id);
		}
		if (Is.list == FF_TRANSPORT && (Is.sort == FF_STEAM_WAGON || Is.sort == FF_AIRSHIP))
		{
			In->Wagons.Add(Is.id);
		}
		if (Is.extent.x > 0)
		{
			In->Sizes.Add(TPair<uint32, int32>(Is.list, Is.id), FIntVector(Is.extent.x, Is.extent.y, Is.extent.z));
		}
	}
	In->bMountsKnown = true;
}

/// Where the things are that hands may work at.
void AFFPeople::Remember(const FfFrame& Frame)
{
	for (size_t I = 0; I < Frame.gone_count; ++I)
	{
		In->Things.Remove(Frame.gone[I]);
	}
	for (size_t I = 0; I < Frame.built_count; ++I)
	{
		const FfBuilt& Is = Frame.built[I];
		const FIntVector* Size = In->Sizes.Find(TPair<uint32, int32>(Is.list, Is.id));
		if (!Size || Is.point_count)
		{
			continue;
		}
		const bool bAcross = Is.turn & 1;
		// The poses count x to the north, y up and z to the east.
		const double M = FFPerson::Metre() / 1000.0;
		const double Half[3] = {(bAcross ? Size->X : Size->Z) * M / 2.0, 0.0, (bAcross ? Size->Z : Size->X) * M / 2.0};
		const FVector Foot = FFPlace::Vector(Is.pos) / 100.0;
		const double At[3] = {Foot.X, Foot.Z, Foot.Y};
		FInside::FThing& Thing = In->Things.FindOrAdd(Is.entity);
		for (int32 K = 0; K < 3; ++K)
		{
			Thing.Low[K] = At[K] - Half[K];
			Thing.High[K] = K == 1 ? At[K] + Size->Y * M : At[K] + Half[K];
		}
	}
}

/// Notes and what was built are only there for one frame, so they are heard here and not while drawing.
void AFFPeople::OnFrame(const FfFrame& Frame)
{
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	if (In->Of != Link->Client())
	{
		// Another game: other people, things and numbers.
		In->Of = Link->Client();
		In->Things.Reset();
		In->Sizes.Reset();
		In->Mounts.Reset();
		In->Skiffs.Reset();
		In->Wagons.Reset();
		In->bMountsKnown = false;
		In->Places.Reset();
		In->bPlacesKnown = false;
		Held.Reset();
	}
	Learn(*Link);
	Remember(Frame);
	FeelBlows(Frame);
}

void AFFPeople::FeelBlows(const FfFrame& Frame)
{
	for (const FfBlow& Blow : MakeArrayView(Frame.fights->blows, Frame.fights->blow_count))
	{
		const bool bTouched = Blow.what == FF_TOUCHED;
		const bool bStruck = Blow.what == FF_STRUCK || (bTouched && Blow.part >= 0);
		// What this screen has shown when it landed is not shown again when the word on it comes.
		if (Blow.felt || (!bStruck && !bTouched && Blow.what != FF_BLOCKED_BLOW && Blow.what != FF_PARRIED && Blow.what != FF_CLASHED))
		{
			continue;
		}
		// How hard a blow between others was is not told; 30 points are a hard one.
		const float Hard = Blow.damage > 0.f ? FMath::Min(Blow.damage / 30.f, 1.f) : 0.4f;
		const FfSword* By = FFPerson::SwordOf(Frame, Blow.by);
		const auto Stick = [this, &Frame](uint32 Player, float Much)
		{
			if (int64(Player) == Frame.me.player)
			{
				In->ArmsStop.Stick(Much);
			}
			else if (FPerson* One = In->People.Find(Player))
			{
				One->Stop.Stick(Much);
			}
		};
		// An arrow or a spell leaves the hands that sent it alone.
		if (By && By->weapon != 5 && By->weapon < 7)
		{
			Stick(Blow.by, Hard);
		}
		if (Blow.what == FF_BLOCKED_BLOW || Blow.what == FF_PARRIED || (bTouched && !bStruck))
		{
			Stick(Blow.who, Hard);
		}
		FPerson* Struck = bStruck ? In->People.Find(Blow.who) : nullptr;
		if (!Struck)
		{
			continue;
		}
		for (const FfBody& Is : MakeArrayView(Frame.bodies, Frame.body_count))
		{
			if (Is.player == Blow.who)
			{
				const FVector Way = FFPlace::Vector(By ? By->feet : Blow.at) - FFPlace::Vector(Is.feet);
				Struck->Jerk.Struck(float(FMath::Atan2(Way.Y, Way.X) - FMath::DegreesToRadians(FFPlace::Yaw(Is.turn))), Hard);
			}
		}
	}
}

void AFFPeople::Tick(float DeltaTime)
{
	Super::Tick(DeltaTime);
	const UFFLinkSubsystem* Link = GetGameInstance()->GetSubsystem<UFFLinkSubsystem>();
	const FfFrame* Frame = Link ? Link->Frame() : nullptr;
	APlayerController* Player = GetWorld()->GetFirstPlayerController();
	if (Player && !bOrdered)
	{
		// The controller lets the game's time pass and moves the eyes. We come after it.
		AddTickPrerequisiteActor(Player);
		bOrdered = true;
	}
	if (!Frame || Frame->state != FF_PLAYING)
	{
		for (TPair<uint32, FPerson>& One : In->People)
		{
			Leave(One.Value);
		}
		In->People.Reset();
		if (Arms)
		{
			Arms->SetVisibility(false);
			ArmsTool->SetVisibility(false);
			ArmsExtra->SetVisibility(false);
		}
		FollowTools();
		return;
	}
	Draw(*Link, *Frame, DeltaTime);
	if (Arms)
	{
		DrawArms(*Link, *Frame, DeltaTime);
	}
	FollowTools();
}

/// Only with -FFLineup, for films: ten players in a row before the place where one began, each with another look.
void AFFPeople::AddLineup(const UFFLinkSubsystem& Link, const FfFrame& Frame, TArray<FfBody>& To)
{
	static const bool bWanted = FParse::Param(FCommandLine::Get(), TEXT("FFLineup"));
	if (!bWanted || Frame.me.player < 0)
	{
		return;
	}
	if (!Lineup.IsSet())
	{
		Lineup = FVector2D(Frame.me.feet.x, Frame.me.feet.z);
	}
	// Skin, dye, face, build, hair, its colour, beard, bare head.
	static constexpr FFLook::Choices Looks[] = {
		{0, 0, 0, 0, 0, 0, 0, false}, {1, 2, 1, 1, 4, 2, 0, true}, {3, 3, 0, 2, 1, 1, 2, true}, {0, 5, 4, 0, 3, 4, 0, true}, {2, 1, 2, 0, 0, 4, 3, true},
		{4, 4, 1, 0, 2, 1, 0, true}, {1, 1, 3, 2, 1, 3, 1, true}, {2, 3, 4, 2, 2, 0, 0, false}, {0, 2, 3, 1, 3, 2, 2, false}, {3, 0, 1, 1, 0, 3, 0, false}};
	static constexpr uint32 Doings[] = {FF_IDLE, FF_IDLE, FF_BUILDING, FF_IDLE, FF_WORKING, FF_LISTENING, FF_CRAFTING, FF_CHOPPING, FF_GATHERING, FF_MINING};
	static_assert(UE_ARRAY_COUNT(Looks) == UE_ARRAY_COUNT(Doings));
	for (int32 I = 0; I < int32(UE_ARRAY_COUNT(Looks)); ++I)
	{
		const double X = Lineup->X + (I - 4.5) * 1.1 / FFPerson::Metre(), Z = Lineup->Y + 5.0 / FFPerson::Metre();
		FfBody Body = {};
		Body.player = FF_APPRENTICES - 1 - uint32(I); // the highest of players: above are the apprentices and the villagers
		Body.team = uint32(I / 5);
		Body.feet.x = float(X);
		Body.feet.z = float(Z);
		Body.feet.y = float(Link.Library().height(Link.Client(), FMath::RoundToInt32(X * 1000.0), FMath::RoundToInt32(Z * 1000.0)) / 1000.0);
		Body.turn = 32768; // to the south, where the eyes are
		Body.doing = Doings[I];
		Body.in_hand = Doings[I] == FF_LISTENING ? Link.Library().find(Link.Client(), FF_ITEM, "star_rod") : -1;
		for (int32& Piece : Body.worn)
		{
			Piece = -1;
		}
		Body.look = FFLook::Packed(Looks[I]);
		To.Add(Body);
	}
}

/// Only with -FFRoutes=eight, taps or sizes, for films: two players go that way across the view of somebody who looks north.
void AFFPeople::AddSelf(const FfFrame& Frame, TArray<FfBody>& To) const
{
	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	const APawn* Pawn = Player ? Player->GetPawn() : nullptr;
	const UCameraComponent* Camera = Pawn && Player->GetViewTarget() == Pawn ? Pawn->FindComponentByClass<UCameraComponent>() : nullptr;
	const FfMe& Me = Frame.me;
	if (!Camera || !Camera->ComponentHasTag(TEXT("FFBehind")) || Me.player < 0)
	{
		return;
	}
	FfBody Own = {};
	Own.player = uint32(Me.player);
	Own.turn = Me.turn;
	Own.moving = Frame.moving;
	Own.team = Frame.team->team;
	Own.feet = Me.feet;
	Own.look_up = Me.look_up;
	Own.doing = Me.doing;
	Own.doing_since = Me.doing_since;
	Own.at = Me.at;
	Own.in_hand = Me.in_hand;
	FMemory::Memcpy(Own.worn, Me.worn, sizeof(Own.worn));
	Own.look = Me.look;
	Own.arm_at = Me.arm_at;
	Own.arm_carries = Me.arm_carries;
	Own.plates = Me.plates;
	Own.arm = Me.arm;
	Own.arm_does = Me.arm_does;
	Own.body = Me.body;
	Own.body_before = Me.body_before;
	Own.body_changed = Me.body_changed;
	To.Add(Own);
}

void AFFPeople::AddWalkers(const UFFLinkSubsystem& Link, const FfFrame& Frame, TArray<FfBody>& To)
{
	static const std::vector<FFPerson::Leg>* const Way = []() -> const std::vector<FFPerson::Leg>*
	{
		FString Name;
		FParse::Value(FCommandLine::Get(), TEXT("FFRoutes="), Name);
		return Name == TEXT("eight") ? &FFPerson::Eight : Name == TEXT("taps") ? &FFPerson::Taps : Name == TEXT("sizes") ? &FFPerson::Sizes : nullptr;
	}();
	if (!Way || Frame.me.player < 0)
	{
		return;
	}
	const double Now = FFPerson::Now(Frame);
	if (In->WalkSince < 0.0)
	{
		In->WalkSince = Now;
		In->WalkFrom = FFPlace::Vector(Frame.me.feet) / 100.0;
	}
	for (int32 I = 0; I < int32(UE_ARRAY_COUNT(In->Walkers)); ++I)
	{
		FFPerson::Walker& Is = In->Walkers[I];
		// The second one a moment later, or both would look like one.
		Is.Go(*Way, Now - In->WalkSince - 0.35 * I);
		const double Small = Way == &FFPerson::Sizes ? 0.4 : 1.0;
		const double North = In->WalkFrom.X + (6.0 + 2.6 * I) * Small + Is.X, East = In->WalkFrom.Y - 6.0 * Small + Is.Z;
		FfBody Body = {};
		Body.player = FF_APPRENTICES - 20 - uint32(I);
		Body.team = uint32(I);
		Body.feet.x = East / FFPerson::Metre();
		Body.feet.z = North / FFPerson::Metre();
		Body.feet.y = Link.Library().height(Link.Client(), FFPerson::Steps(East), FFPerson::Steps(North)) / 1000.0;
		Body.turn = FFPlace::Turn(90.0 - FMath::RadiansToDegrees(double(Is.Yaw)));
		Body.moving = Is.bMoves ? FF_WALKS : 0;
		Body.in_hand = -1;
		const double Bites = In->WalkSince + 0.35 * I + Is.Ate;
		if (Is.Ate >= 0.0 && Now - Bites < FFPerson::Takes(FFPerson::Does::Shrinking))
		{
			Body.doing = FFPerson::LastTold; // shrinking
			Body.doing_since = uint64(Bites * 20.0);
			Body.in_hand = Link.Library().find(Link.Client(), FF_ITEM, "millcap_bite");
		}
		for (int32& Piece : Body.worn)
		{
			Piece = -1;
		}
		Body.look = FFLook::Packed(I == 0 ? FFLook::Choices{0, 0, 0, 0, 0, 0, 0, false} : FFLook::Choices{1, 2, 1, 1, 4, 2, 0, true});
		FFPerson::SetSize(Body, Is.Size);
		To.Add(Body);
	}
}

/// The people of the villages and the town near the eyes. Nobody else knows them.
void AFFPeople::AddVillagers(const UFFLinkSubsystem& Link, const FfFrame& Frame, const FVector& From, TArray<FfBody>& To) const
{
	const double Time = FFPerson::Now(Frame);
	const FfWeather* Sky = Link.Weather();
	const double Since = Sky ? FFVillage::SinceDawn(Sky->hour) : -1.0;
	for (int32 Place = 0; Place < In->Places.Num(); ++Place)
	{
		const FfSettlement& Is = In->Places[Place];
		const double East = Is.x / 1000.0 * FFPerson::Metre(), North = Is.z / 1000.0 * FFPerson::Metre();
		const FFVillage::Kinds Kind = FFVillage::Kinds(FMath::Min(Is.town, 2u));
		// Unreal: X north, Y east, in centimetres.
		if (FMath::Square(From.X / 100.0 - North) + FMath::Square(From.Y / 100.0 - East) > Peopled * Peopled)
		{
			continue;
		}
		for (int32 Index = 0; Index < FFVillage::Count(Kind); ++Index)
		{
			// Round what players have built there.
			const auto Way = [&Link, East, North](const FFVillage::Point& A, const FFVillage::Point& B)
			{
				int32 Points[64];
				const auto Mm = [](double Metres) { return FFPerson::Steps(Metres); };
				const size_t Count = Link.Library().way(Link.Client(), Mm(East + A.East), Mm(North + A.North), Mm(East + B.East), Mm(North + B.North), Points, 32);
				std::vector<FFVillage::Point> Path;
				// More corners than fit: no way, rather than half of one.
				for (size_t I = 0; Count <= 32 && I < Count; ++I)
				{
					Path.push_back({Points[2 * I] / 1000.0 * FFPerson::Metre() - East, Points[2 * I + 1] / 1000.0 * FFPerson::Metre() - North});
				}
				return Path;
			};
			const FFVillage::Pose Now = FFVillage::At(Kind, uint32(Place + 1), Index, Time, Since, Way);
			if (Now.bGone)
			{
				continue;
			}
			FfBody Body = {};
			Body.player = Villagers + uint32(Place * 32 + Index);
			FInside::FBeside& Beside = In->Beside.FindOrAdd(Body.player);
			Beside.Way.Step(Now.East, Now.North, 3.2, Time - Beside.Then);
			Beside.Then = Time;
			Beside.Talks = Now.bTalks ? FFVillage::Talks(uint32(Place + 1), FFVillage::Count(Kind), Index, Time) : 0;
			const double X = East + Now.East + Beside.Way.East, Z = North + Now.North + Beside.Way.North;
			Body.feet.x = X / FFPerson::Metre();
			Body.feet.z = Z / FFPerson::Metre();
			Body.feet.y = Link.Library().height(Link.Client(), FFPerson::Steps(X), FFPerson::Steps(Z)) / 1000.0;
			Body.turn = uint32(FMath::Fmod(Now.Heading / (2.0 * UE_DOUBLE_PI) + 2.0, 1.0) * 65536.0);
			// Nobody crouches in a long skirt: those do something with their hands instead.
			const bool bSkirt = FFVillage::ClothesOf(uint32(Place + 1), uint32(Index)).Hips == int(FFVillage::Folk::Kirtle);
			Body.doing = uint32(bSkirt && Now.What == FFVillage::Busy::Gathering ? FFVillage::Busy::Crafting : Now.What);
			Body.doing_since = uint64(FMath::Max(Now.Since, 0.0) * 20.0);
			Body.in_hand = -1;
			for (int32& Piece : Body.worn)
			{
				Piece = -1;
			}
			// Skin and clothes dye, each their own; `ClothesOf` says who wears a cap.
			const uint32 Mix = Body.player * 2654435761u >> 8;
			Body.look = Mix % 5 | (1 + Mix / 15 % 5) << 16;
			To.Add(Body);
		}
	}
}

void AFFPeople::Draw(const UFFLinkSubsystem& Link, const FfFrame& Frame, float Time)
{
	TMap<uint32, const FfVehicle*> Rides;
	for (size_t I = 0; I < Frame.vehicle_count; ++I)
	{
		if (Frame.vehicles[I].rider >= 0)
		{
			Rides.Add(uint32(Frame.vehicles[I].rider), &Frame.vehicles[I]);
		}
	}
	const APlayerController* Player = GetWorld()->GetFirstPlayerController();
	const FVector From = Player && Player->PlayerCameraManager ? Player->PlayerCameraManager->GetCameraLocation() : FVector::ZeroVector;

	for (TPair<uint32, FPerson>& One : In->People)
	{
		One.Value.bStillThere = false;
	}
	TArray<FfBody> Everybody(Frame.bodies, int32(Frame.body_count));
	AddVillagers(Link, Frame, From, Everybody);
	AddLineup(Link, Frame, Everybody);
	AddWalkers(Link, Frame, Everybody);
	AddSelf(Frame, Everybody);
	double GleamAway = SeenTo;
	bool bGleams = false;
	for (const FfBody& Is : Everybody)
	{
		FPerson& One = In->People.FindOrAdd(Is.player);
		One.bStillThere = true;
		const FfVehicle* const* Ride = Rides.Find(Is.player);
		const FfPoint& Feet = Ride ? (*Ride)->feet : Is.feet;
		const FVector At = FFPlace::Vector(Feet);
		(Ride ? One.Rode : One.Stood) = At;
		const double Size = FFPerson::SizeOf(Is);
		// Who is small looks as somebody does who is so much farther away.
		const double Away = FVector::Dist(At, From) / Size;
		// One light for the nearest carrier: a raid has only one key part out at a time.
		if (Away < GleamAway && FFPerson::Of(Is, Frame).bCarries)
		{
			GleamAway = Away;
			bGleams = true;
			Gleam->SetWorldLocation(At + FVector(0.0, 0.0, 125.0 * Size));
		}
		if (Hidden.Contains(Is.player) || Away > SeenTo)
		{
			Leave(One);
			continue;
		}
		const FfSword* Sword = FFPerson::SwordOf(Frame, Is.player);
		const bool bNew = One.Body == INDEX_NONE;
		if (bNew)
		{
			One.Pose = MakeUnique<PersonPose>(In->Moves, Is.player);
			One.Shown = {};
			One.Here = One.Waited = 0.f;
			One.Body = TakeBody();
			Bodies[One.Body]->SetVisibility(true);
			One.Wears.Reset();
			if (Is.player >= Villagers && Is.player < 0x80000000u)
			{
				One.Wears = FFVillage::ClothesOf((Is.player - Villagers) / 32 + 1, (Is.player - Villagers) % 32);
			}
			One.Tall = One.Wears ? One.Wears->Tall : IsApprentice(Is.player) ? ApprenticeTall : 1.0;
			One.Wide = One.Wears ? One.Tall * One.Wears->Wide : One.Tall;
			One.Space = {};
		}
		USkeletalMeshComponent* Body = Bodies[One.Body];
		if (!One.Wears && Is.player < FF_APPRENTICES)
		{
			// Slim or broad, as chosen. In a fight as wide as all others: the rules say where the weapon is.
			const double Built = Sword ? 1.0 : FFLook::Wide[FMath::Min(FFLook::Of(Is.look).Build, FFLook::Builds - 1)];
			if (One.Wide != Built)
			{
				One.Wide = bNew ? Built : FMath::FInterpConstantTo(One.Wide, Built, double(Time), 0.15);
			}
		}
		if (const FVector Scale(One.Wide * Size, One.Wide * Size, One.Tall * Size); Body->GetRelativeScale3D() != Scale)
		{
			Body->SetWorldScale3D(Scale);
		}
		const double Here[3] = {At.X / 100.0, At.Z / 100.0, At.Y / 100.0};
		One.Space.Be(Here, One.Wide * Size, One.Tall * Size);
		UStaticMeshComponent* Tool = Tools[One.Body];
		const double Yaw = FFPlace::Yaw(Ride ? (*Ride)->heading : Is.turn);

		// The guards of a ruin are numbered from 2^31 on. They are machines and look it.
		const bool bGuard = Guard && Is.player >= 0x80000000u;
		const bool bApprentice = Apprentice && IsApprentice(Is.player);
		const bool bMachine = bGuard || bApprentice;
		int32 Level = 0;
		for (const double Step : SimplerFrom)
		{
			// A little later on the way out than on the way in, or it would flicker at the border.
			Level += Away > Step * (One.Level > Level ? 0.92 : 1.0);
		}
		Level = FMath::Min(Level, Meshes.Num() - 1);
		USkeletalMesh* Looks = bGuard ? Guard.Get() : bApprentice ? Apprentice.Get() : Meshes[Level].Get();
		if (Level != One.Level && Body->GetSkeletalMeshAsset() != Looks)
		{
			Body->SetSkeletalMeshAsset(Looks);
		}
		One.Level = Level;

		One.Here += Time;
		One.Waited += Time;
		// Whom nobody sees needs no pose. Unreal says it a moment late, so those who just came get one.
		if (One.Here >= 0.5f && !Body->WasRecentlyRendered(0.2f))
		{
			Body->SetWorldLocationAndRotation(At, FFPersonSpace::Facing(Yaw));
			continue;
		}
		One.Shown.Pass(Time);
		// A fight is quick: near by, every picture has its own pose.
		const float Every = Sword && Away < 3000.0 ? 0.f : PoseEvery(Away / 100.0);
		// To the nearest picture, not always to the one after.
		if (bNew || One.Waited >= Every - Time * 0.5f)
		{
			Work Now = FFPerson::Of(Is, Frame);
			if (char Name[64] = {}; Now.What == Does::Gathering && Now.InHand >= 0)
			{
				Link.Library().name(Link.Client(), FF_ITEM, Now.InHand, Name, sizeof(Name));
				Now.What = FFPerson::ByTool(Now.What, Name);
			}
			// Whoever wasn't seen for a while, or got on or off, is there at once.
			const float Until = bNew || One.Waited > 0.25f || One.bRode != (Ride != nullptr) ? 0.f : Every;
			const FFPerson::Fighting Fight = Sword ? One.Stop.Step(FFPerson::Held(*Sword), One.Waited) : FFPerson::Fighting{};
			One.Fights = Sword ? int32(Fight.Weapon) : -1;
			One.bRode = Ride != nullptr;
			Seen What;
			// Unreal's X, Z and Y are x, y and z of the poses.
			// Who is smaller takes smaller steps: the pose is worked out in a world as much larger.
			const FFPerson::BodySpace& Space = One.Space;
			const double Wide = 100.0 * Space.Size[0], High = 100.0 * Space.Size[1];
			What.X = Space.To(0, Here[0]);
			What.Y = Space.To(1, Here[1]);
			What.Z = Space.To(2, Here[2]);
			if (One.Wears)
			{
				What.Talks = In->Beside.FindOrAdd(Is.player).Talks;
				FVector Watcher = From;
				for (size_t I = 0; I < Frame.body_count; ++I)
				{
					const FVector Theirs = FFPlace::Vector(Frame.bodies[I].feet) + FVector(0.0, 0.0, 165.0 * FFPerson::SizeOf(Frame.bodies[I]));
					Watcher = FVector::Dist(Theirs, At) < FVector::Dist(Watcher, At) ? Theirs : Watcher;
				}
				// A little farther on the way out, or they would look away and back at the border.
				One.bMeets = FVector::Dist2D(Watcher, At) < (One.bMeets ? 650.0 : 500.0) && FMath::Abs(Watcher.Z - At.Z) < 400.0;
				What.bMeets = One.bMeets;
				What.EyesX = Space.To(0, Watcher.X / 100.0);
				What.EyesY = Space.To(1, Watcher.Z / 100.0);
				What.EyesZ = Space.To(2, Watcher.Y / 100.0);
			}
			What.Yaw = Wrap(float(FMath::DegreesToRadians(90.0 - Yaw)));
			What.Seconds = One.Waited;
			What.bOnGround = !(Is.moving & FF_IN_AIR);
			What.bCrouches = Is.moving & FF_CROUCHES;
			What.bSwims = !Ride && Is.moving & FF_SWIMS;
			What.LookUp = Now.LookUp;
			// A weapon takes the hands, but drawing it is seen.
			What.What = Sword && Now.What != Does::Unsheathing ? Does::Nothing : Now.What;
			What.Fight = Fight;
			const FVector Came = (Ride ? One.Stood : One.Rode) - At;
			What.FromX = Came.Y / Wide;
			What.FromY = Came.Z / High;
			What.FromZ = Came.X / Wide;
			// This pose is reached so much later, and then the blow has to be there.
			What.For = Now.For + Until;
			What.Gesture = Now.Gesture;
			What.GestureFor = What.For;
			// The driver of a steam wagon stands on its deck.
			if (Ride && In->Wagons.Contains((*Ride)->id))
			{
				What.Y += WagonDeck * FFPerson::Metre() / Space.Size[1];
				What.bBraces = true; // knees soft, as on anything that moves underfoot
			}
			What.bRows = Ride && In->Skiffs.Contains((*Ride)->id);
			if (const FFFHorses::FSkiff* Skiff = What.bRows ? Link.Horses.Skiffs.Find((*Ride)->entity) : nullptr)
			{
				What.Oars = FMath::Frac(Skiff->Oars + Skiff->Strokes * Until);
			}
			What.bWithTool = Now.InHand >= 0;
			What.bCarries = Now.bCarries || (Ride && !What.bRows && !In->Mounts.Contains((*Ride)->id)); // hands on the cart
			const float* Seat = Ride ? Link.Horses.Seats.Find((*Ride)->entity) : nullptr;
			What.Seat = Ride && In->Mounts.Contains((*Ride)->id) ? float((Seat ? *Seat : Saddle) / Size) : 0.f;
			if (const FInside::FThing* Thing = In->Things.Find(Now.At))
			{
				What.bHasThing = true;
				for (int32 K = 0; K < 3; ++K)
				{
					What.Low[K] = Space.To(K, Thing->Low[K]);
					What.High[K] = Space.To(K, Thing->High[K]);
				}
				What.RungsFrom = What.Low[1];
			}
			const auto Land = [&Link, Space](double North, double East)
			{
				const int32 High = Link.Library().height(Link.Client(), FFPerson::Steps(Space.Back(2, East)), FFPerson::Steps(Space.Back(0, North)));
				return float(Space.To(1, High / 1000.0 * FFPerson::Metre()));
			};
			// On a floor or stairs the land says nothing about where the feet stand.
			const bool bOnLand = What.bSwims || (Away < SimplerFrom[1] && FMath::Abs(Land(What.X, What.Z) - What.Y) < 0.06);
			One.Pose->Step(What, bOnLand ? PersonPose::Ground(Land) : PersonPose::Ground());
			One.Shown.Next(What.X, What.Y, What.Z, What.Yaw, One.Pose->Now, Until);
			// Not everybody in the same picture.
			One.Waited = bNew ? Every * float(Is.player % 7) / 7.f : 0.f;

			if (Sword)
			{
				One.Weapon = Fight;
				One.Weapon.Drawn = 0.f;
				One.bArmed = true;
			}
			// The weapon stays in the hand on its way back over the shoulder.
			One.bStows = !Sword && One.bArmed && Now.What == Does::Sheathing && What.For < 0.6;
			One.bDraws = Sword && Now.What == Does::Unsheathing && What.For < DrawnAfter;
			// What is made or picked up is only a thing, and drawn as one.
			FFHeldTool Parts;
			const bool bParts = !Sword && Now.What != Does::Crafting && Now.What != Does::Stooping && PutTogether(Link, Now.InHand, FFPerson::ToolOf(Frame, Is.player), Parts);
			UStaticMesh* Mesh = Sword ? nullptr : bParts ? Parts.Head : InHand(Link, Now.InHand);
			Mesh = HoldsYet(Now.What, What.For) ? Mesh : nullptr;
			One.bInBoth = Mesh && Now.bCarries;
			One.bRod = One.bInBoth && bParts && Parts.bRod;
			const bool bShowsParts = Mesh && bParts;
			One.Thing = Mesh && (Now.What == Does::Crafting || Now.What == Does::Stooping) ? Now.What : Does::Nothing;
			Mesh = Mesh ? Mesh : HandTools[int32(One.Pose->Holds())].Get();
			if (!Sword)
			{
				if (Mesh && Tool->GetStaticMesh() != Mesh)
				{
					Tool->SetStaticMesh(Mesh);
				}
				Tool->SetVisibility(Mesh != nullptr);
				Extras[One.Body]->SetVisibility(false);
				if (bShowsParts)
				{
					ShowTool(Tool, Parts);
				}
				else
				{
					Paint(Tool, Tool->GetStaticMesh(), 0);
				}
			}
		}
		const Stand& Shows = One.Shown.Now;
		// Whoever is struck down tips over backwards, and gets up again the same way; who reels only leans.
		One.Down = FMath::FInterpConstantTo(One.Down, Sword && (Sword->doing == FF_LIES || FFPerson::Grips::Lies(Sword->doing)) ? 1.f : 0.f, Time, Sword && Sword->doing == FFPerson::Grips::Rises ? 1.f / FFPerson::Grips::Rise : 1.8f);
		One.Back = FMath::FInterpTo(One.Back, Sword && (Sword->doing == FF_REELS || Sword->doing == FFPerson::Grips::IsCarried) ? 1.f : 0.f, Time, 8.f);
		// A roll is once round the own length.
		const bool bRolls = Sword && Sword->doing == FFPerson::Grips::RollsAway;
		const double Rolled = bRolls ? 2.0 * UE_DOUBLE_PI * FMath::SmoothStep(0.f, FFPerson::Grips::Roll, Sword->since) : 0.0;
		// The horse is drawn where it is now, so its rider is, too.
		FVector Where = Ride ? At : FVector(One.Space.Back(0, Shows.X), One.Space.Back(2, Shows.Z), One.Space.Back(1, Shows.Y)) * 100.0;
		const double Faces = Ride ? Yaw : 90.0 - FMath::RadiansToDegrees(double(Shows.Yaw));
		const double Tip = 88.0 * FMath::InterpEaseIn(0.f, 1.f, One.Down, 2.f) + 12.0 * One.Back * (1.f - One.Down);
		Where.Z += 14.0 * Size * One.Down;
		One.Jerk.Step(Time);
		// About the feet. Leaning ahead is a pitch down, leaning to the right a roll with the clock.
		const FQuat Jerk = FRotator(-FMath::RadiansToDegrees(One.Jerk.Ahead), 0.0, FMath::RadiansToDegrees(One.Jerk.Right)).Quaternion();
		const FQuat Facing = FRotator(0.0, Faces, 0.0).Quaternion();
		const FQuat Leans = Facing * Jerk * Facing.Inverse();
		FQuat Stands = Tip > 0.01 ? FRotator(Tip, Faces, 0.0).Quaternion() * FRotator(0.0, -90.0, 0.0).Quaternion() * FQuat(FVector::UpVector, Rolled) : FQuat(FFPersonSpace::Facing(Faces));
		// Who lies on the open land lies along its slope, and gets up out of it.
		if (One.Down > 0.01f)
		{
			const auto GroundAt = [&Link](const FVector& Place) // height of the land in centimetres
			{
				return Link.Library().height(Link.Client(), FFPerson::Steps(Place.Y / 100.0), FFPerson::Steps(Place.X / 100.0)) / 1000.0 * FFPerson::Metre() * 100.0;
			};
			const double Feet_ = GroundAt(Where), Length_ = 170.0 * Size;
			const FVector HeadWay = Stands.RotateVector(FVector::UpVector).GetSafeNormal2D();
			if (FMath::Abs(Where.Z - 14.0 * Size * One.Down - Feet_) < 15.0 && !HeadWay.IsNearlyZero())
			{
				const double Rises = FMath::Clamp((GroundAt(Where + HeadWay * Length_) - Feet_) / Length_, -0.6, 0.6);
				const FQuat Along = FQuat::FindBetweenNormals(HeadWay, FVector(HeadWay.X, HeadWay.Y, Rises).GetSafeNormal());
				Stands = FQuat::Slerp(FQuat::Identity, Along, One.Down) * Stands;
			}
		}
		Body->SetWorldLocationAndRotation(Where, Leans * Stands);
		if (UFFPersonBody* Drawn = Cast<UFFPersonBody>(Body->GetAnimInstance()))
		{
			(bGuard ? In->GuardSuit : bApprentice ? In->ApprenticeSuit : In->Suits[Level]).Fill(Shows.Bones, Drawn->Bones);
		}
		{
			const ArmWork Wields = Away < 6000.0 && !One.Wears && !bMachine ? ArmOf(Is) : ArmWork{};
			const int32 Chest = Wields.Tool != ArmTool::None ? In->Moves.Find("spine_03") : -1;
			DrawToolArm(Link, One.ToolArm, Wields, Chest >= 0 ? Shows.Bones[Chest] * In->Moves.Rest[Chest].Back() : FFPerson::Place{}, Body->GetComponentTransform(), Body, Time);
		}
		if (Sword)
		{
			Arm(Tool, Extras[One.Body], FFPerson::Held(*Sword), Shows.Bones);
			// Hands that hold another one hold no weapon.
			if (Sword->doing >= FFPerson::Grips::HasHold)
			{
				Tool->SetVisibility(false);
				Extras[One.Body]->SetVisibility(false);
			}
			// Nothing is in the hand before it has reached over the shoulder for it.
			if (One.bDraws)
			{
				Tool->SetVisibility(false);
				Extras[One.Body]->SetVisibility(false);
			}
		}
		else if (One.bStows)
		{
			Arm(Tool, Extras[One.Body], One.Weapon, Shows.Bones);
		}
		else
		{
			Tool->SetRelativeTransform(One.bRod ? RodInHand(Shows.Bones) : FFPersonSpace::To(One.Fights >= 0 ? In->Moves.Wielded(Shows.Bones) : One.bInBoth ? In->Moves.HeldInBoth(Shows.Bones) : In->Moves.Held(Shows.Bones)));
			if (One.Thing != Does::Nothing)
			{
				Tool->SetRelativeTransform(ThingInHand(Tool->GetStaticMesh(), One.Thing, Shows.Bones));
			}
		}
		const FFPerson::Fighting Wears = Sword ? FFPerson::Held(*Sword) : FFPerson::Fighting();
		// A guard or an apprentice wears nothing: no team's cloth, and its armour is its body.
		if (One.Wears)
		{
			DressVillager(One, Is);
		}
		else if (!bMachine)
		{
			// The armour of the Smith and the Millwright only gets scratched.
			if (Sword && Away < SimplerFrom[1] && !FFLook::Of(Is.look).Figure)
			{
				LosePlates(Link, One.Plates, Wears, Where, Leans * Stands, Size, Shows.Bones);
			}
			Dress(One, Is, Sword ? &Wears : nullptr, Away < SimplerFrom[1]);
			if (Is.player >= Villagers && Is.player < 0x80000000u)
			{
				Sashes[One.Body]->SetVisibility(false); // of no team
			}
		}
	}
	Gleam->SetVisibility(bGleams);
	MoveFallen(Time);
	DrawRipples(Frame, From, Time);
	for (auto One = In->People.CreateIterator(); One; ++One)
	{
		if (!One.Value().bStillThere)
		{
			Leave(One.Value());
			One.RemoveCurrent();
		}
	}
}
