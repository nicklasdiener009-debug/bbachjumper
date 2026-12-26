#pragma once
// A plate that comes off somebody's armour: it flies, bounces once, comes to lie flat and sinks into the ground after a
// while. Only a picture, nobody can pick it up. Plain C++, tested without the engine (unreal/Make/test_people.py).
#include "FFPersonMath.h"
#include <cstdint>
#include <iterator>

namespace FFPerson
{
	/// What falls off together: the model shed_{tier}_{part}_{when}_{bone} of the pack.
	struct Loose { uint8_t Tier, Part, When; const char* Bone; };
	/// 1 goes when some plates of a piece are gone, 2 when most are.
	constexpr Loose LoosePlates[] = {
		{1, 0, 2, "head"},
		{1, 2, 1, "upperarm_l"}, {1, 2, 1, "calf_r"}, {1, 2, 2, "upperarm_r"}, {1, 2, 2, "lowerarm_r"}, {1, 2, 2, "calf_l"},
		{2, 0, 1, "head"}, {2, 1, 1, "spine_03"}, {2, 1, 2, "spine_03"},
		{2, 2, 1, "upperarm_l"}, {2, 2, 1, "calf_r"}, {2, 2, 2, "upperarm_r"}, {2, 2, 2, "lowerarm_r"}, {2, 2, 2, "calf_l"}, {2, 2, 2, "calf_r"},
		{3, 0, 1, "head"}, {3, 0, 2, "head"},
		{3, 1, 1, "spine_03"}, {3, 1, 1, "pelvis"}, {3, 1, 2, "spine_03"}, {3, 1, 2, "pelvis"},
		{3, 2, 1, "upperarm_l"}, {3, 2, 1, "thigh_l"}, {3, 2, 1, "calf_r"}, {3, 2, 2, "upperarm_r"}, {3, 2, 2, "lowerarm_r"}, {3, 2, 2, "calf_l"}, {3, 2, 2, "calf_r"}};

	/// Whether plates that go at `When` are still on armour in this state: 0 whole, 1 dented, 2 some gone, 3 most gone.
	constexpr bool StillOn(uint32_t When, uint32_t State) { return State <= When; }

	class Shed
	{
	public:
		static constexpr float Stays = 14, Sinks = 2; // seconds
		Shed() = default;
		/// `From` is where the model stands when it comes off, `Middle` and `Half` its middle and half its size there. It leaves
		/// along `Way`, about as many metres a second as that is long, and the ground is `Floor` high.
		Shed(const Place& From, Vec Middle, Vec Half, Vec Way, float Floor_, uint32_t Seed) : Start(From.R), Centre(Middle), Begins(From * Middle), Speed(Way), Floor(Floor_)
		{
			const auto Any = [&Seed] { Seed = Seed * 1664525u + 1013904223u; return float(Seed >> 16) / 65535.f * 2 - 1; };
			Speed += Vec{Any(), 0.5f * Any(), Any()} * 0.5f;
			Spin = (Up.Cross(Way) + Vec{Any(), Any(), Any()}).AtMost(1) * (5 + 2 * Any());
			// It comes to lie on its broad side.
			const Vec Thin = Half.X < Half.Y && Half.X < Half.Z ? Vec{1, 0, 0} : Half.Y < Half.Z ? Up : Vec{0, 0, 1};
			const float Thick = std::abs(Half.Dot(Thin));
			Floor = std::min(Floor + Thick, Begins.Y);
			Lands = Until(Speed.Y, Begins.Y - Floor);
			Bounce = std::min(2.2f, -0.3f * (Speed.Y - Fall * Lands));
			Rests = Lands + 2 * Bounce / Fall;
			const Quat Then = Quat::By(Spin * Lands) * Start;
			const Vec Side = Then * Thin;
			Flat = Quat::Between(Side, Side.Y < 0 ? -Up : Up) * Then;
		}
		/// Whether it lies still.
		bool Lies(float Seconds) const { return Seconds >= Rests && Seconds < Rests + Stays; }
		bool Over(float Seconds) const { return Seconds >= Rests + Stays + Sinks; }
		/// Where the model is so many seconds later.
		Place At(float Seconds) const
		{
			const float Air = std::min(Seconds, Lands), Up_ = Clamp(Seconds - Lands, 0, Rests - Lands);
			Vec P = Begins + Speed * Air;
			P.Y = std::max(Floor, Begins.Y + Speed.Y * Air - Fall / 2 * Air * Air);
			Quat R = Quat::By(Spin * Air) * Start;
			if (Seconds > Lands)
			{
				P = P + Vec{Speed.X, 0, Speed.Z} * (0.35f * Up_);
				P.Y = Floor + std::max(0.f, Bounce * Up_ - Fall / 2 * Up_ * Up_);
				R = R.To(Flat, Smooth(0, 1, Up_ / std::max(Rests - Lands, 0.01f)));
			}
			P.Y -= 0.3f * Clamp((Seconds - Rests - Stays) / Sinks, 0, 1);
			return {R, P - R * Centre};
		}

	private:
		static constexpr float Fall = 9.81f;
		static float Until(float Rises, float High) { return (Rises + std::sqrt(Rises * Rises + 2 * Fall * std::max(High, 0.f))) / Fall; }
		Quat Start, Flat;
		Vec Centre, Begins, Speed, Spin;
		float Floor = 0, Lands = 0, Bounce = 0, Rests = 0;
	};
}
