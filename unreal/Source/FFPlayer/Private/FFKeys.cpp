#include "FFKeys.h"

#include "Algo/Find.h"
#include "Misc/ConfigCacheIni.h"

namespace
{
	const TCHAR* const Kept = TEXT("FactoryFighter.Keys");

	/// Made when first asked for: the engine's own keys may not exist before that.
	TArray<FFFAction> Usual()
	{
		return {
			{TEXT("move_forward"), EKeys::W},
			{TEXT("move_left"), EKeys::A},
			{TEXT("move_back"), EKeys::S},
			{TEXT("move_right"), EKeys::D},
			{TEXT("jump"), EKeys::SpaceBar},
			{TEXT("sprint"), EKeys::LeftShift},
			{TEXT("crouch"), EKeys::LeftAlt},
			{TEXT("build_menu"), EKeys::B, TEXT("build_menu")},
			{TEXT("bag"), EKeys::Tab, TEXT("bag")},
			{TEXT("map"), EKeys::M, TEXT("map")},
			{TEXT("chat"), EKeys::Enter, TEXT("chat")},
			{TEXT("talk"), EKeys::T},
			{TEXT("ping"), EKeys::Q, TEXT("ping")},
			{TEXT("gestures"), EKeys::Comma, TEXT("gestures")},
			{TEXT("planner"), EKeys::P, TEXT("planner")},
			{TEXT("blueprints"), EKeys::L, TEXT("blueprints")},
			{TEXT("stage"), EKeys::J, TEXT("stage")},
			{TEXT("health"), EKeys::H, TEXT("health")},
			{TEXT("team"), EKeys::U, TEXT("team")},
			{TEXT("raid"), EKeys::K, TEXT("raid")},
			{TEXT("contract"), EKeys::O, TEXT("contract")},
			{TEXT("help"), EKeys::F1, TEXT("notebook")},
			{TEXT("menu"), EKeys::Escape, TEXT("settings")},
			{TEXT("build_place"), EKeys::LeftMouseButton},
			{TEXT("build_cancel"), EKeys::RightMouseButton},
			{TEXT("build_rotate"), EKeys::R},
			{TEXT("build_grid"), EKeys::G},
			{TEXT("build_lock"), EKeys::C},
			{TEXT("build_raise"), EKeys::PageUp},
			{TEXT("build_lower"), EKeys::PageDown},
			{TEXT("build_pick"), EKeys::MiddleMouseButton},
			{TEXT("build_remove"), EKeys::X},
			{TEXT("build_many"), EKeys::LeftControl},
			{TEXT("build_copy"), EKeys::V},
			{TEXT("build_undo"), EKeys::Z},
			{TEXT("build_redo"), EKeys::Y},
			{TEXT("interact"), EKeys::E},
			{TEXT("go_home"), EKeys::Period},
			{TEXT("weapon"), EKeys::F},
			{TEXT("call_horse"), EKeys::N},
			{TEXT("eat"), EKeys::F2, TEXT("eat")},
			{TEXT("use_skill"), EKeys::I},
			{TEXT("throw_flask"), EKeys::Semicolon},
			{TEXT("wind_spring"), EKeys::Apostrophe},
			{TEXT("tool_arm"), EKeys::Backslash},
			{TEXT("photo"), EKeys::F9},
		};
	}

	/// The usual keys, with those that the player changed.
	TArray<FFFAction>& Now()
	{
		static TArray<FFFAction> Actions = []
		{
			TArray<FFFAction> Read = Usual();
			for (FFFAction& Action : Read)
			{
				FString Name;
				// The file can hold anything.
				const FKey Key = GConfig->GetString(Kept, Action.Name, Name, GGameUserSettingsIni) ? FKey(*Name) : EKeys::Invalid;
				if (Key.IsValid() && Key != EKeys::Escape && Action.Key != EKeys::Escape)
				{
					Action.Key = Key;
				}
			}
			return Read;
		}();
		return Actions;
	}

	FFFAction* Find(const TCHAR* Name)
	{
		return Algo::FindByPredicate(Now(), [Name](const FFFAction& Action) { return FCString::Strcmp(Action.Name, Name) == 0; });
	}
}

TConstArrayView<FFFAction> FFKeys::All()
{
	return Now();
}

TMap<FString, FString> FFKeys::Labels()
{
	TMap<FString, FString> Labels;
	for (const FFFAction& Action : All())
	{
		Labels.Add(Action.Name, Action.Key.GetDisplayName(false).ToString());
	}
	return Labels;
}

FKey FFKeys::Of(const TCHAR* Name)
{
	const FFFAction* Found = Find(Name);
	return Found ? Found->Key : EKeys::Invalid;
}

TArray<FKey> FFKeys::Fixed()
{
	return {EKeys::One, EKeys::Two, EKeys::Three, EKeys::Four, EKeys::Five, EKeys::Six, EKeys::Seven, EKeys::Eight,
		EKeys::Nine, EKeys::Zero, EKeys::Up, EKeys::Down, EKeys::Left, EKeys::Right};
}

void FFKeys::Change(const TMap<FString, FKey>& Keys)
{
	for (const TPair<FString, FKey>& One : Keys)
	{
		FFFAction* Action = Find(*One.Key);
		if (Action && One.Value.IsValid())
		{
			Action->Key = One.Value;
			GConfig->SetString(Kept, Action->Name, *One.Value.ToString(), GGameUserSettingsIni);
		}
	}
	GConfig->Flush(false, GGameUserSettingsIni);
}

void FFKeys::Reset()
{
	Now() = Usual();
	GConfig->EmptySection(Kept, GGameUserSettingsIni);
	GConfig->Flush(false, GGameUserSettingsIni);
}
