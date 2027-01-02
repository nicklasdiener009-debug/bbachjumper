#pragma once
// Which fires of a factory get one of the engine's few lights, and which of those throw shadows. Plain C++, so that it
// is tested without the engine (unreal/Tests/fires.cpp).
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <unordered_map>
#include <vector>

namespace FFFires
{
	/// Centimetres of its builder, how far a fire lights up; and one that throws no shadow. So near by there is only the
	/// machine it burns in, and it can't light the far side of a wall.
	constexpr float Reach = 700.f, Close = 200.f;

	/// 1 near by, 0 from `Edge` on, in between over the last third of the way.
	inline float Fade(float Far, float Edge) { return Edge > 0.f ? std::clamp((Edge - Far) / (Edge * 0.3f), 0.f, 1.f) : 0.f; }

	struct Lit
	{
		/// The place in the list of fires, or -1: this light is off.
		int Fire = -1;
		/// 0 to 1; how far it lights; whether it throws shadows.
		float Strength = 0.f, Within = Close;
		bool bShadows = false;
	};

	/// Keeps each light at its fire for as long as that fire is among the nearest. The engine keeps the shadows of a light
	/// that stays where it is, and draws all of them anew for one that moves.
	class Lights
	{
	public:
		struct Fire
		{
			/// The same for the same fire in every picture.
			uint64_t Id;
			/// How far from the eye, in the fire's own size.
			float Far;
		};

		/// `Fires` from near to far. At most `Most` are lit, and the nearest `Shadows` of them throw shadows. Nothing comes or
		/// goes at once: the last ones of both are dim, or light no further than one without shadows.
		const std::vector<Lit>& Give(const std::vector<Fire>& Fires, size_t Most, size_t Shadows, float Within)
		{
			const size_t Count = std::min(Fires.size(), Most);
			const float Edge = Fires.size() > Most ? Fires[Most].Far : Within;
			Shadows = std::min(Shadows, Most);
			const float ShadowEdge = Shadows == 0 ? 0.f : Fires.size() > Shadows ? Fires[Shadows].Far : Within;
			std::unordered_map<uint64_t, int> Wanted;
			for (size_t i = 0; i < Count; ++i) Wanted.emplace(Fires[i].Id, int(i));
			if (All.size() < Count)
			{
				All.resize(Count);
				Held.resize(Count, 0);
			}
			for (size_t Slot = 0; Slot < All.size(); ++Slot)
			{
				const auto Found = All[Slot].Fire >= 0 ? Wanted.find(Held[Slot]) : Wanted.end();
				All[Slot].Fire = Found == Wanted.end() ? -1 : Found->second;
				if (Found != Wanted.end()) Wanted.erase(Found);
			}
			size_t Free = 0;
			for (size_t i = 0; i < Count; ++i)
			{
				const auto Left = Wanted.find(Fires[i].Id);
				// Two fires in one place are one light.
				if (Left == Wanted.end() || Left->second != int(i)) continue;
				while (All[Free].Fire >= 0) ++Free;
				All[Free].Fire = int(i);
				Held[Free] = Fires[i].Id;
			}
			for (Lit& One : All)
			{
				if (One.Fire < 0)
				{
					One = Lit{};
					continue;
				}
				const float Far = Fires[size_t(One.Fire)].Far, Sharp = Fade(Far, ShadowEdge);
				One.Strength = Fade(Far, Edge);
				One.Within = Close + (Reach - Close) * Sharp;
				One.bShadows = Sharp > 0.f;
			}
			return All;
		}

	private:
		std::vector<Lit> All;
		std::vector<uint64_t> Held;
	};
}
