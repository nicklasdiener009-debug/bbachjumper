#pragma once
#include "CoreMinimal.h"
#include "InputCoreTypes.h"

/// One thing that a key does. The names are those of settings.key.* in crates/menus/text/settings.json.
struct FFFAction
{
	const TCHAR* Name;
	FKey Key;
	/// The screen of the menus that it opens, or null.
	const TCHAR* Screen = nullptr;
};

/// The button of a controller for an action of the list above.
struct FFFPadButton
{
	const TCHAR* Name;
	FKey Button;
	/// Only while FFKeys::PadHold() is held.
	bool bHeld = false;
};

namespace FFKeys
{
	/// Only what works already: the settings show exactly these.
	FFPLAYER_API TConstArrayView<FFFAction> All();
	/// By the name of the action, what is written on its key.
	FFPLAYER_API TMap<FString, FString> Labels();
	FFPLAYER_API FKey Of(const TCHAR* Name);
	/// Keys that always do the same and belong to no action: the numbers and the arrows.
	FFPLAYER_API TArray<FKey> Fixed();
	/// Gives actions other keys and keeps them for the next time. Who gets which, so that no two
	/// share one, is worked out in crates/menus.
	FFPLAYER_API void Change(const TMap<FString, FKey>& Keys);
	/// Every action gets its first key and button back.
	FFPLAYER_API void Reset();
	/// The actions that have a button, with the one they have now.
	FFPLAYER_API TConstArrayView<FFFPadButton> Pad();
	/// Null: the action has no button.
	FFPLAYER_API const FFFPadButton* PadOf(const TCHAR* Name);
	/// The button that is held for the other thing of a button.
	FFPLAYER_API FKey PadHold();
	/// Whether some action needs this button while PadHold() is held.
	FFPLAYER_API bool HasHeld(const FKey& Button);
	/// By action, the name of the button, with "Hold+" before it when it is held: as crates/menus writes and reads it.
	FFPLAYER_API TMap<FString, FString> PadText();
	FFPLAYER_API void ChangePad(const TMap<FString, FString>& Buttons);
}
