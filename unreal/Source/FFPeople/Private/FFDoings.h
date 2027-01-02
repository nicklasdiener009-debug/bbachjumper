#pragma once
// What everybody does with their hands, out of what the library tells: the only file of this module that knows how the
// library says it. Plain C++, tested without the engine (unreal/Make/test_people.py).
#include <cstring>
#include <type_traits>

#include "FFPersonPose.h"
#include "FFToolArm.h"
#include "ff_client.h"

namespace FFPerson
{
	struct Work
	{
		Does What = Does::Nothing;
		double For = 0;       // seconds since it began
		bool bCarries = false;
		float LookUp = 0;     // radians
		int32_t InHand = -1;  // the item, -1 for none
		Shows Gesture = Shows::Nothing;
		uint32_t At = 0;      // the entity that the hands are at, 0 for none
	};

	/// The clock everybody shares, in seconds.
	inline double Now(const FfFrame& Frame) { return (double(Frame.tick) + Frame.tick_part) * 0.05; }

	/// The library says degrees, up is positive; drawing counts in radians.
	inline float LooksUp(float Degrees) { return Degrees * (Whole / 360); }

	/// Gathering with a spade or a sickle, by the name of what is in the hand: the library tells only felling and mining apart.
	inline Does ByTool(Does What, const char* Item)
	{
		const size_t Long = Item ? std::strlen(Item) : 0;
		const auto Ends = [&](const char* With) { const size_t N = std::strlen(With); return Long >= N && std::strcmp(Item + Long - N, With) == 0; };
		return What != Does::Gathering ? What : Ends("_spade") ? Does::Digging : Ends("_sickle") ? Does::Reaping : What;
	}

	/// Out of a body that says it itself.
	template <class Body> Work Told(const Body& Is, double Time)
	{
		Work Now;
		Now.What = DoesOf(uint32_t(Is.doing));
		if (uint32_t(Is.doing) >= uint32_t(Shows::Waves) && uint32_t(Is.doing) < uint32_t(Shows::End)) { Now.Gesture = Shows(uint32_t(Is.doing)); }
		Now.For = std::max(0.0, Time - double(Is.doing_since) * 0.05);
		Now.bCarries = Now.What == Does::Carrying || Now.What == Does::Listening;
		if constexpr (requires { Is.look_up; }) { Now.LookUp = LooksUp(Is.look_up); } // the own eyes are the camera
		Now.InHand = int32_t(Is.in_hand);
		Now.At = uint32_t(Is.at);
		return Now;
	}

	// Where a fighter's hands are: the arm numbers of the fight rules (test_people.py holds them to the rules' data).
	constexpr float ShoulderHigh = 1.4f, HandAway = 0.47f, HandTurn = 0.62f, HandRise = 0.45f, HandLower = -32;

	/// Degrees to the right of ahead and up, in the space of a body (x to the left, y up, z ahead).
	inline Vec Towards(float Right, float Up_)
	{
		const float A = LooksUp(Right), B = LooksUp(Up_);
		return {-std::sin(A) * std::cos(B), std::sin(B), std::cos(A) * std::cos(B)};
	}

	/// What the library says about somebody's weapon. Older libraries say neither the weapon nor the armour.
	template <class Sword> Fighting Held(const Sword& Is)
	{
		Fighting F;
		F.bHeld = true;
		F.Hand = Vec{0, ShoulderHigh + Is.lift, 0} + Towards(Is.yaw * HandTurn, Is.pitch * HandRise + HandLower) * (HandAway + Is.reach);
		F.Way = Towards(Is.yaw, Is.pitch);
		F.Turn = LooksUp(Is.yaw);
		F.bLies = Is.doing == FF_LIES;
		F.bReels = Is.doing == FF_REELS;
		F.bGuards = Is.doing == FF_GUARDS || uint32_t(Is.doing) == Grips::DucksGuarding;
		F.bDucks = uint32_t(Is.doing) == Grips::Ducks || uint32_t(Is.doing) == Grips::DucksGuarding;
		if (uint32_t(Is.doing) >= Grips::Kicks && uint32_t(Is.doing) <= Grips::Shoves) { F.Kick = uint32_t(Is.doing); }
		if constexpr (requires { Is.spent; Is.since; })
		{
			if (F.bDucks) { F.Leans = uint32_t(Is.spent) == 1 ? 1.f : uint32_t(Is.spent) == 2 ? -1.f : 0.f; }
			if constexpr (requires { Is.weapon; }) { F.bLooses = uint32_t(Is.weapon) == 5 && Is.doing == FF_RECOVERS; }
			if (F.Kick || F.bLooses) { F.Since = Is.since; }
		}
		// Older libraries end with lying out of the fight.
		if (uint32_t(Is.doing) >= Grips::KnockedDown && uint32_t(Is.doing) <= Grips::IsPinned)
		{
			F.Hold = uint32_t(Is.doing);
			if constexpr (requires { Is.spent; Is.since; })
			{
				F.Begins = uint32_t(Is.spent);
				F.Since = Is.since;
			}
		}
		if constexpr (requires { Is.weapon; })
		{
			F.Weapon = uint32_t(Is.weapon);
			for (int I = 0; I < 3; ++I) { F.Armour[I] = uint32_t(Is.armour[I]); }
			F.Drawn = F.Weapon == 5 && Is.doing == FF_WINDS_UP ? Clamp(Is.since / std::max(Is.length, 0.05f), 0, 1) : 0;
		}
		if constexpr (requires { Is.plates; })
		{
			for (int I = 0; I < 3; ++I) { F.Plates[I] = uint32_t(Is.plates) >> (2 * I) & 3; }
		}
		if constexpr (requires { Is.made; })
		{
			for (int I = 0; I < 6; ++I) { F.Made[I] = uint32_t(Is.made[I]); }
			for (int I = 0; I < 3; ++I) { F.Shell[I] = uint32_t(Is.shell[I]); }
		}
		return F;
	}

	/// The tool arm on somebody's back. Older libraries know none.
	template <class Body> ArmWork ArmOf(const Body& Is)
	{
		ArmWork Now;
		if constexpr (requires { Is.arm_does; Is.arm_at; Is.arm_carries; })
		{
			Now.Tool = uint32_t(Is.arm) < uint32_t(ArmTool::Many) ? ArmTool(Is.arm) : ArmTool::None;
			Now.Does = uint32_t(Is.arm_does) < uint32_t(ArmDoes::Many) ? ArmDoes(Is.arm_does) : ArmDoes::Rests;
			Now.At[0] = Is.arm_at.x / 1000.0;
			Now.At[1] = Is.arm_at.y / 1000.0;
			Now.At[2] = Is.arm_at.z / 1000.0;
			Now.Carries = int32_t(Is.arm_carries);
		}
		return Now;
	}

	/// The sword of a player, or null.
	inline const FfSword* SwordOf(const FfFrame& Frame, uint32_t Player)
	{
		for (size_t I = 0; I < Frame.fights->sword_count; ++I)
		{
			if (Frame.fights->swords[I].player == Player) { return &Frame.fights->swords[I]; }
		}
		return nullptr;
	}

	/// What the tool in somebody's hand is put together from, or null.
	inline const FfTool* ToolOf(const FfFrame& Frame, uint32_t Player)
	{
		// The own one is not in the list of the others: it is drawn when one looks at oneself.
		if (int64_t(Player) == Frame.me.player) { return Frame.own_tool.head ? &Frame.own_tool : nullptr; }
		for (size_t I = 0; I < Frame.tool_count; ++I)
		{
			if (Frame.tools[I].player == Player) { return &Frame.tools[I]; }
		}
		return nullptr;
	}

	/// What somebody else does.
	inline Work Of(const FfBody& Body, const FfFrame& Frame) { return Told(Body, Now(Frame)); }
	/// What the own hands do.
	inline Work Own(const FfFrame& Frame) { return Frame.me.player < 0 ? Work{} : Told(Frame.me, Now(Frame)); }
}
