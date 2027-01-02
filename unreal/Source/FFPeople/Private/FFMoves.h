#pragma once
// How people move: the clips of `motion.bin` and what is known about the skeleton, once for everybody.
// Plain C++, tested without the engine (unreal/Make/test_people.py).
//
// The file, little endian: "FFMO", u32 version 1, u32 bones, u32 clips.
// Every bone: u8 length and name, i32 parent (-1 none, parents come first), 7 f32 at rest beside its parent (turn x y z w, place).
// Every clip: u8 length and name, u32 pictures, f32 pictures a second, u32 loop, f32 speed forward, f32 speed left, f32 mark, u32 part,
// then for every picture and bone 4 f32 turn beside its parent, for every picture 3 f32 place of the pelvis beside its parent,
// for every picture u8 feet on the ground (1 left, 2 right).
#include <array>
#include <cstdint>
#include <string>
#include <vector>

#include "FFPersonMath.h"

namespace FFPerson
{
	/// What somebody does with their hands. Up to `Drinking` the same numbers as the library's (FF_BUILDING and so on);
	/// after it they go on without the gap where the gestures are (`DoesOf`).
	enum class Does : uint32_t { Nothing, Building, TakingAway, Working, Carrying, Gathering, Crafting, Repairing, Climbing, Chopping, Mining,
		Opening, Switching, Handling, Eating, Drinking,
		Treating, Mounting, Dismounting, Stooping, Dressing, Unsheathing, Sheathing, Whistling, Smithing, Swinging,
		Listening, // to a dowsing rod, held in both hands like a load
		Shrinking, // eats a Millcap Bite, and is small after it
		// The drawing's own: gathering told apart by the tool in the hand, see `ByTool`.
		Digging,
		Reaping,
		Many };

	/// The library's numbers of `Treating` and of the last one.
	constexpr uint32_t TreatingTold = 25, LastTold = 36;
	/// Nothing for a gesture and for a number that this program does not know.
	constexpr Does DoesOf(uint32_t Told)
	{
		if (Told <= uint32_t(Does::Drinking)) { return Does(Told); }
		return Told >= TreatingTold && Told <= LastTold ? Does(Told - TreatingTold + uint32_t(Does::Treating)) : Does::Nothing;
	}

	/// How long the movement of a single act takes, in seconds. As `Doing::takes` of the protocol.
	constexpr float Takes(Does What)
	{
		switch (What)
		{
		case Does::Opening: case Does::Switching: case Does::Dismounting: case Does::Sheathing: return 1.1f;
		case Does::Mounting: return 1.2f;
		case Does::Eating: case Does::Drinking: return 2.8f;
		case Does::Stooping: return 1.5f;
		case Does::Dressing: case Does::Smithing: return 1.8f;
		case Does::Unsheathing: return 0.8f;
		case Does::Whistling: case Does::Shrinking: return 1.3f;
		case Does::Swinging: return 0.65f;
		default: return 1.f;
		}
	}

	/// The seconds of `Unsheathing` before the hand has the weapon behind the shoulder.
	constexpr float DrawnAfter = 0.3f;

	/// How far below the eyes the own hands of a single act reach, in degrees: the arms are lifted by what is more than 20.
	/// The movements start and end with the arms down, so their mean says nothing about where the hands are seen.
	constexpr float ActBelow(Does What)
	{
		switch (What)
		{
		case Does::Dressing: case Does::Treating: return 82.f;
		case Does::Stooping: return 93.f;
		case Does::Smithing: return 76.f;
		case Does::Opening: case Does::Handling: case Does::Unsheathing: case Does::Sheathing: return 74.f;
		case Does::Mounting: case Does::Whistling: return 70.f;
		case Does::Dismounting: return 70.f;
		case Does::Eating: case Does::Shrinking: return 68.f;
		case Does::Switching: return 64.f;
		case Does::Drinking: return 68.f;
		default: return 20.f;
		}
	}

	/// How far the own eyes go with the head of the body in a single act. Little: the body leans and reaches, and eyes that
	/// went along would not see it. Down to the ground they go part of the way.
	constexpr float EyesGo(Does What) { return What == Does::Stooping ? 0.5f : 0.f; }

	/// Work with movements of its own for the own eyes, `PersonPose::WorkSeen`: there no arm is lifted into the picture.
	constexpr bool SeenAtWork(Does What)
	{
		return What == Does::Gathering || What == Does::Crafting || What == Does::Chopping || What == Does::Mining || What == Does::Stooping
			|| What == Does::Digging || What == Does::Reaping;
	}

	/// Whether the thing of an act is in the hand already, and still: who stoops takes it up and puts it into the bag, and a
	/// bite is gone once it is in the mouth.
	constexpr bool HoldsYet(Does What, double For) { return What == Does::Stooping ? For > 0.56 && For < 1.34 : What != Does::Shrinking || For < 0.5; }

	/// What the right hand holds for its work.
	enum class HandTool : uint8_t { None, Hammer, Axe, Pick, Bread, Mug, Roll, Many };

	enum Clips
	{
		Idle, WalkSlow, Walk, WalkFast, Jog, Run, Air, Carry, Hold, Build, Take, Crank, Gather, Craft, Chop, Mine,
		// Single acts. A file without them is older: then the nearest of those above stands in.
		Door, Lever, Handle, Eat, Drink, Bandage, Mount, Stoop, Dress, Draw, Stow, Whistle, Smith, Bite, Dig, Reap, ClipCount
	};
	extern const char* const ClipNames[ClipCount];

	struct Clip
	{
		int Pictures = 0;               // of the way round, if it goes round
		float Rate = 30, Forward = 0, Left = 0;
		float Mark = -1;                // second of the blow or grip
		bool bLoop = false;
		std::vector<Quat> Turns;        // for every picture all bones
		std::vector<Vec> Hips;
		std::vector<uint8_t> Feet;

		float Seconds() const { return Pictures / Rate; }
	};

	enum Key { Pelvis, Spine1, Spine2, Spine3, Neck, Head, HandR, HandL, Keys };
	enum LegBone { Thigh, Calf, Foot, Ball, LegBones };
	enum ArmBone { UpperArm, LowerArm, Wrist, ArmBones };

	struct Moves
	{
		struct Bone { std::string Name; int Parent = -1; Place Rest; };
		std::vector<Bone> Bones;
		std::array<Clip, ClipCount> Clips;

		// worked out from these
		std::vector<Place> Rest;                    // in the space of the body
		std::vector<int8_t> KeyOf;                  // the Key that a bone is, or -1
		std::vector<uint8_t> Above;                 // 1: from spine_01 upwards
		std::array<int, Keys> KeyBone{};
		std::array<std::array<int, LegBones>, 2> Leg{};  // left, right
		std::array<std::array<int, ArmBones>, 2> Arm{};  // left, right
		std::array<std::vector<int>, 2> OnArm;           // all that moves with an arm, its own bones too, parents first
		std::array<std::array<int, 2>, 2> Apron{};  // left, right: the upper and the lower bone, or -1
		std::vector<int> OnLegs;                    // what hangs on the legs besides their own bones
		Place Grip;                                 // of the right hand beside its bone: x to the index finger, y along the fingers

		std::array<Vec, ClipCount> HandsAt{};       // the middle between both wrists, on average over the clip

		/// False, and `Why` for a person to read, when it is not one of our files.
		bool Read(const uint8_t* Bytes, size_t Count, std::string& Why);
		int Find(const std::string& Name) const;
		static int ClipOf(Does What);
		/// All bones beside their parents at a time of a clip, and the place of the pelvis. Goes round, or stays at the end.
		void At(const Clip& From, double Seconds, std::vector<Quat>& Turns, Vec& Hip) const;
		/// How often the blow has landed after so many seconds. The same for everybody who watches.
		int Blows(Does What, double Seconds) const;
		/// Where the thing in the right hand is: handle along x, striking face along y.
		Place Held(const std::vector<Place>& Now) const { return Now[KeyBone[HandR]] * Grip; }
		/// Where a weapon in the right hand is: origin at its guard, the blade along y, its edge along z.
		Place Wielded(const std::vector<Place>& Now_) const
		{
			const Place Grip_ = Held(Now_);
			const Vec Along = Grip_.R * Vec{1, 0, 0}, Edge = Grip_.R * Vec{0, 1, 0};
			return {Quat::Of(Along.Cross(Edge), Along, Edge), Grip_.P + Along * 0.052f};
		}
		/// The grip of a hand beside its bone, the left one as the mirror image of the right: x along what it holds, y along
		/// the fingers.
		Place GripOf(int Side) const;
		/// Where a shield in the left hand is: the strap at its origin, up along y, its face along z.
		Place Strapped(const std::vector<Place>& Now) const;
		/// Where the arrow on a bow is: the nock in the left hand, and it points past the right one along y.
		Place Nocked(const std::vector<Place>& Now) const;
		/// The middle of what both arms carry.
		Place HeldInBoth(const std::vector<Place>& Now) const;
		/// How far below the eyes the right hand is in this clip, on average, in radians.
		float Below(Does What) const;

	private:
		/// Where a bone is in the body on average, over all pictures of a clip.
		Vec Mean(const Clip& Of, int Bone) const;
	};

	/// The eyes, beside the head at rest, along the directions of the body.
	constexpr Vec EyesAt{0, 0.075f, 0.09f};
}
