#pragma once
#include "CoreMinimal.h"

/// Our own light where the sun doesn't reach: every pixel gets as much of the sky's light as its place sees of the
/// sky, and the sunlight that comes back from the land. The library works out both for boxes of cells around the eye
/// (ff_shade in ff_game.h); here they become textures, and a pass of the picture reads them. It takes the place of
/// the engine's bounced light at a small part of its cost, on every graphics card.
///
/// `ff.Shade 1` turns it on, in Data/quality.json. All calls from the game's thread.
struct FFSHADE_API FFFShade
{
	static constexpr int32 Levels = 3;

	/// True when it is on: only then the library is asked.
	static bool IsOn();
	/// One finished box, both parts of `Size.X * Size.Y * Size.Z` times four bytes, which are copied. Centimetres.
	/// The cells lie as the library gives them: first to the east, then to the north, then up.
	static void Put(int32 Level, const FVector& Corner, float Cell, const FIntVector& Size, const uint8* Sky, const uint8* Back);
	/// Another world: what lay in the boxes is gone.
	static void Clear();
};
