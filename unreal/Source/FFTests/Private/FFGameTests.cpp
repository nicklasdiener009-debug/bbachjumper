#include "Components/InstancedStaticMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/Engine.h"
#include "Engine/GameInstance.h"
#include "Engine/StaticMesh.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "FFHands.h"
#include "FFKeys.h"
#include "FFLinkSubsystem.h"
#include "FFMenus.h"
#include "FFPlayerController.h"
#include "Framework/Application/SlateApplication.h"
#include "Materials/Material.h"
#include "Misc/AutomationTest.h"

#if WITH_AUTOMATION_TESTS

// They look at the running game: tools/unreal-check starts it with the yard and these tests.
namespace
{
	constexpr auto Flags = EAutomationTestFlags_ApplicationContextMask | EAutomationTestFlags::ProductFilter;
	/// The yard may still be loading.
	constexpr double Patience = 120.0;

	AFFPlayerController* Player()
	{
		for (const FWorldContext& Context : GEngine->GetWorldContexts())
		{
			UWorld* World = Context.World();
			if (World && World->IsGameWorld() && World->HasBegunPlay())
			{
				return Cast<AFFPlayerController>(World->GetFirstPlayerController());
			}
		}
		return nullptr;
	}

	UFFLinkSubsystem* Link(const AFFPlayerController* Who)
	{
		return Who && Who->GetGameInstance() ? Who->GetGameInstance()->GetSubsystem<UFFLinkSubsystem>() : nullptr;
	}

	/// Asks once a frame until it is so. Fails, and says for what it waited, after so many seconds.
	class FUntil : public IAutomationLatentCommand
	{
	public:
		FUntil(FAutomationTestBase* InTest, const TCHAR* InWhat, double InSeconds, TFunction<bool()> InSo)
			: Test(InTest), What(InWhat), Seconds(InSeconds), So(MoveTemp(InSo)) {}

		virtual bool Update() override
		{
			if (Test->HasAnyErrors() || So())
			{
				return true;
			}
			if (GetCurrentRunTime() > Seconds)
			{
				Test->AddError(FString::Printf(TEXT("no %s after %.0f s"), *What, Seconds));
				return true;
			}
			return false;
		}

	private:
		FAutomationTestBase* Test;
		FString What;
		double Seconds;
		TFunction<bool()> So;
	};

	/// Holds a wish for exactly one frame of the game, as a key that goes down, then lets go of everything.
	/// A held wish counts anew in every frame, so holding it longer would press the key many times.
	class FOneFrame : public IAutomationLatentCommand
	{
	public:
		explicit FOneFrame(const FFFWish& InWish) : Wish(InWish) {}

		virtual bool Update() override
		{
			AFFPlayerController* Who = Player();
			if (!Who)
			{
				return true;
			}
			if (Began == 0)
			{
				Began = GFrameCounter;
				Who->Hold(Wish);
				return false;
			}
			if (GFrameCounter == Began)
			{
				return false;
			}
			Who->Hold(FFFWish());
			return true;
		}

	private:
		FFFWish Wish;
		uint64 Began = 0;
	};

	FFFWish Fingers(uint32 Held, uint32 Pressed = 0)
	{
		FFFWish Wish;
		Wish.Fingers.Held = Held;
		Wish.Fingers.Pressed = Pressed;
		return Wish;
	}

	bool Playing()
	{
		const UFFLinkSubsystem* Game = Link(Player());
		const FfFrame* Frame = Game ? Game->Frame() : nullptr;
		return Frame && Frame->state == FF_PLAYING;
	}
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FFFYardLoads, "FactoryFighter.Game.YardLoads", Flags)
bool FFFYardLoads::RunTest(const FString&)
{
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("player in the yard"), Patience, [] { return Player() != nullptr; }));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("look at the yard"), Patience, [this]
	{
		const UClass* Yard = FindObject<UClass>(nullptr, TEXT("/Script/FFYard.FFYard"));
		int32 Meshes = 0;
		for (TActorIterator<AActor> It(Player()->GetWorld()); It; ++It)
		{
			if (!Yard || !It->IsA(Yard))
			{
				continue;
			}
			TInlineComponentArray<UStaticMeshComponent*> Parts(*It);
			for (const UStaticMeshComponent* Part : Parts)
			{
				const UInstancedStaticMeshComponent* Many = Cast<UInstancedStaticMeshComponent>(Part);
				Meshes += Many ? Many->GetInstanceCount() : 1;
				if (!Part->GetStaticMesh())
				{
					AddError(FString::Printf(TEXT("%s has no mesh"), *Part->GetName()));
					continue;
				}
				for (int32 Slot = 0; Slot < Part->GetNumMaterials(); ++Slot)
				{
					const UMaterialInterface* Material = Part->GetMaterial(Slot);
					if (!Material || Material->GetMaterial() == UMaterial::GetDefaultMaterial(MD_Surface))
					{
						AddError(FString::Printf(TEXT("%s has no material in slot %d"), *Part->GetStaticMesh()->GetName(), Slot));
					}
				}
			}
		}
		// A handful would mean that most of it was not made.
		TestTrue(FString::Printf(TEXT("a whole yard, not %d pieces"), Meshes), Meshes >= 50);
		return true;
	}));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FFFLibraryPlays, "FactoryFighter.Game.LibraryPlays", Flags)
bool FFFLibraryPlays::RunTest(const FString&)
{
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("running game"), Patience, [this]
	{
		const UFFLinkSubsystem* Game = Link(Player());
		if (Game && !Game->Problem().IsEmpty())
		{
			AddError(Game->Problem());
		}
		return Playing();
	}));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FFFWalks, "FactoryFighter.Game.Walks", Flags)
bool FFFWalks::RunTest(const FString&)
{
	// Shared by the steps below: the test itself has returned by then.
	const TSharedRef<FVector> From = MakeShared<FVector>();
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("running game"), Patience, [From]
	{
		if (!Playing())
		{
			return false;
		}
		*From = FFPlace::Vector(Link(Player())->Frame()->me.feet);
		FFFWish Wish;
		Wish.Forward = 1.0;
		Player()->Hold(Wish);
		return true;
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("5 metres walked"), 10.0, [From]
	{
		return FVector::Dist2D(*From, FFPlace::Vector(Link(Player())->Frame()->me.feet)) > 500.0;
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("eyes that follow the body"), 2.0, []
	{
		const APawn* Body = Player()->GetPawn();
		return Body && FVector::Dist2D(Body->GetActorLocation(), FFPlace::Vector(Link(Player())->Frame()->me.feet)) < 100.0;
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([]
	{
		if (AFFPlayerController* Who = Player())
		{
			Who->Hold({});
		}
		return true;
	}));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FFFBuilds, "FactoryFighter.Game.Builds", Flags)
bool FFFBuilds::RunTest(const FString&)
{
	const TSharedRef<int32> Before = MakeShared<int32>(0);
	const TSharedRef<int32> Frames = MakeShared<int32>(0);
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("running game with hands"), Patience, []
	{
		if (!Playing() || !Player()->Hands())
		{
			return false;
		}
		Player()->Hold(FFFWish());
		return true;
	}));

	// As a click in the build menu does: the number keys hold nothing until the player puts something on them.
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([]
	{
		Player()->Take(TEXT("structure"), TEXT("plank_floor"));
		return true;
	}));
	FFFWish Down;
	Down.TurnUp = -35.0;
	ADD_LATENT_AUTOMATION_COMMAND(FOneFrame(Down));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("plank floor in the hands"), 2.0, []
	{
		const TPair<FString, FString>& Held = Player()->Hands()->Shown().Held;
		return Held.Key == TEXT("structure") && Held.Value == TEXT("plank_floor");
	}));

	// The yard is full of things, so look around for a free place: a twelfth of a turn every half a second or so.
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("free place for a floor"), 15.0, [Before, Frames]
	{
		const FFFHandsShown& Shown = Player()->Hands()->Shown();
		if (*Frames > 5 && !Shown.Hint.IsEmpty() && !Shown.bHintIsBad)
		{
			Player()->Hold(FFFWish());
			*Before = Player()->Hands()->HowMany();
			return true;
		}
		FFFWish Look;
		Look.TurnRight = ++*Frames % 30 == 0 ? 30.0 : 0.0;
		Player()->Hold(Look);
		return false;
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FOneFrame(Fingers(FF_KEY_PLACE, FF_KEY_PLACE)));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("floor that stands"), 2.0, [Before]
	{
		return Player()->Hands()->HowMany() == *Before + 1;
	}));

	// The view hasn't moved, so it aims at the new floor.
	ADD_LATENT_AUTOMATION_COMMAND(FOneFrame(Fingers(FF_KEY_REMOVE, FF_KEY_REMOVE)));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("floor taken away"), 5.0, [Before]
	{
		Player()->Hold(Fingers(FF_KEY_REMOVE));
		return Player()->Hands()->HowMany() == *Before;
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([]
	{
		if (AFFPlayerController* Who = Player())
		{
			// Empty hands for the next test.
			Who->Take(FString(), FString());
			Who->Hold({});
		}
		return true;
	}));
	return true;
}

/// The rules are tested in crates/menus/tests/clicks.rs. Here only the way of a real key: through
/// Slate to the menus, back to the table of keys, and into the game.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FFFKeyChanges, "FactoryFighter.Game.KeyChanges", Flags)
bool FFFKeyChanges::RunTest(const FString&)
{
	const auto Press = [](const FKey& Key)
	{
		FSlateApplication& Slate = FSlateApplication::Get();
		const FKeyEvent Event(Key, FModifierKeysState(), Slate.GetUserIndexForKeyboard(), false, 0, 0);
		Slate.ProcessKeyDownEvent(Event);
		Slate.ProcessKeyUpEvent(Event);
	};
	const auto Menus = [] { return Player() ? AFFMenus::Of(Player()->GetWorld()) : nullptr; };
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("running game with menus"), Patience, [Menus]
	{
		return Playing() && Menus() && Menus()->Show(TEXT("settings"));
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("settings that wait for a key"), 5.0, [Menus]
	{
		return Menus()->IsOpen() && Menus()->ChangeKey(TEXT("bag"));
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([Press]
	{
		Press(EKeys::K);
		return true;
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("bag on the key K"), 5.0, []
	{
		return FFKeys::Of(TEXT("bag")) == EKeys::K;
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([Press]
	{
		Press(EKeys::Escape);
		return true;
	}));
	ADD_LATENT_AUTOMATION_COMMAND(FUntil(this, TEXT("closed settings"), 5.0, [Menus] { return !Menus()->IsOpen(); }));
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([]
	{
		FFKeys::Reset();
		return true;
	}));
	return true;
}

#endif
