#pragma once
#include "CoreMinimal.h"
#include "FFPlace.h"

THIRD_PARTY_INCLUDES_START
#include "ff_game.h"
THIRD_PARTY_INCLUDES_END

// Every function of ff_client.h and ff_game.h that is used here.
#define FF_FUNCTIONS(F) \
	F(version) F(open) F(close) F(send) F(can) F(update) F(frame) F(machine) F(belt) F(height) F(settlements) F(way) F(find) F(name) \
	F(near) F(land) F(tile) F(buildings) F(land_buildings) F(catalogue) F(hold) F(swap) F(hands) F(eyes) F(camera) \
	F(prepare) F(draw_models) F(draw) F(draw_raise) F(draw_missing) F(weather) F(cover) F(empty_chests) F(fallen) F(tracks) F(rocks) F(burnt) F(floods) F(lodes) \
	F(start_open) F(start_update) F(start_first) F(start_problem) F(error_take) F(start_leave) F(start_close) F(start_join) \
	F(tunnel_open) F(tunnel_arrived) F(tunnel_take) F(invite_line) \
	F(sound_open) F(sound_hear) F(sound_play) F(sound_speak) F(sound_close) F(speaker_fill) F(speaker_close)

/// The Rust library, loaded while running.
struct FFLINK_API FFFLibrary
{
#define FF_DECLARE(Name) decltype(&::ff_##Name) Name = nullptr;
	FF_FUNCTIONS(FF_DECLARE)
#undef FF_DECLARE

	FFFLibrary() = default;
	FFFLibrary(const FFFLibrary&) = delete;
	FFFLibrary& operator=(const FFFLibrary&) = delete;
	~FFFLibrary();

	/// Gives an empty text, or for a person to read what is wrong.
	FString Load();
	bool IsLoaded() const { return Handle != nullptr; }

private:
	void* Handle = nullptr;
};

namespace FFPlace
{
	inline FVector Vector(const Cm& P) { return FVector(P.X, P.Y, P.Z); }
	inline FVector Vector(const FfPos& P) { return Vector(FromMillimetres(P.x, P.y, P.z)); }
	inline FVector Vector(const FfPoint& P) { return Vector(FromMetres(P.x, P.y, P.z)); }
}
