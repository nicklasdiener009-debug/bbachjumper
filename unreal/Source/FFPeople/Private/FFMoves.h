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
	/// What somebody does with their hands. The same numbers as the library's (FF_BUILDING and so on).
	enum class Does : uint32_t { Nothing, Building, TakingAway, Working, Carrying, Gathering, Crafting, Repairing, Climbing, Chopping, Mining, Many };

	/// What the right hand holds for its work.
	enum class HandTool : uint8_t { None, Hammer, Axe, Pick, Many };

	enum Clips
	{
		Idle, WalkSlow, Walk, WalkFast, Jog, Run, Air, Carry, Hold, Build, Take, Crank, Gather, Craft, Chop, Mine, ClipCount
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
