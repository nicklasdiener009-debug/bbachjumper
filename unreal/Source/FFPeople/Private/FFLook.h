// How somebody chose to look, out of `FfBody.look`. Plain C++. Where each choice lies is `PLACES` in
// crates/api/src/command.rs, and crates/menus/src/figure.rs shows the same on the character page.
#pragma once

#include <cstdint>

namespace FFLook
{
	struct Choices
	{
		int Skin, Dye;
		int Face;       // the worker, a woman, an old man, a round man, an older woman
		int Build;      // usual, slim, broad
		int Hair, Tint; // swept, cropped, bob, knot, braid; its colour
		int Beard;      // none, moustache, short, long
		bool bBare;     // goes without the cap
		int Figure = 0; // as the other choices say, the Smith or the Millwright: these have a face and hair of their own
	};

	constexpr Choices Of(uint32_t Look)
	{
		return {int(Look & 7), int(Look >> 16 & 7), int(Look >> 3 & 7), int(Look >> 9 & 3), int(Look >> 19 & 7), int(Look >> 13 & 7), int(Look >> 11 & 3), (Look >> 8 & 1) != 0, int(Look >> 6 & 3)};
	}

	constexpr uint32_t Packed(const Choices& Is)
	{
		return uint32_t(Is.Skin | Is.Face << 3 | Is.Figure << 6 | int(Is.bBare) << 8 | Is.Build << 9 | Is.Beard << 11 | Is.Tint << 13 | Is.Dye << 16 | Is.Hair << 19);
	}

	constexpr int Figures = 3, Faces = 5, Builds = 3, Hairs = 5, Beards = 3;
	/// Against the usual build. No more than this, or what the rules can hit is not what is seen.
	constexpr double Wide[Builds] = {1.0, 0.95, 1.06};
	constexpr bool Bearded(int Face) { return Face == 0 || Face == 2 || Face == 3; }

	// The same number is in the test `a_look_holds_every_choice` of crates/api/src/lib.rs.
	constexpr Choices Example = Of(2243868);
	static_assert(Example.Skin == 4 && Example.bBare && Example.Dye == 2 && Example.Face == 3 && Example.Build == 2 && Example.Hair == 4 && Example.Tint == 1 && Example.Beard == 3);
	static_assert(Packed(Example) == 2243868 && Example.Figure == 0 && Of(2243996).Figure == 2 && Packed(Of(2243996)) == 2243996);
}
