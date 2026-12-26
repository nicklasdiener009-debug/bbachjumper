#pragma once
#include "CoreMinimal.h"

THIRD_PARTY_INCLUDES_START
#include "ff_game.h"
THIRD_PARTY_INCLUDES_END

DECLARE_LOG_CATEGORY_EXTERN(LogFFMenus, Log, All);

// Every function of ff_menus.h and ff_game.h that is used here.
#define FFM_FUNCTIONS(F) \
	F(version) F(open) F(open_sample) F(open_game) F(open_start) F(close) F(show) F(hide) F(refuse) F(play) F(settings) F(news) \
	F(pressed) F(pad) F(change_key) F(paste) \
	F(mouse) F(mouse_gone) F(button) F(wheel) F(key) F(text) F(frame)

/// The menus in the game's library, which FFLink loads too: opening it twice gives the same one.
struct FFFMenusLibrary
{
#define FFM_DECLARE(Name) decltype(&::ffm_##Name) Name = nullptr;
	FFM_FUNCTIONS(FFM_DECLARE)
#undef FFM_DECLARE

	FFFMenusLibrary() = default;
	FFFMenusLibrary(const FFFMenusLibrary&) = delete;
	FFFMenusLibrary& operator=(const FFFMenusLibrary&) = delete;
	~FFFMenusLibrary();

	/// Gives an empty text, or for a person to read what is wrong.
	FString Load();

private:
	void* Handle = nullptr;
};
