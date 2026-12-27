#pragma once
// How an animal moves: walk, trot, gallop or hops, feet that stand where they stand, grazing, looking about, lying down.
// Out of where it is from picture to picture alone. Plain C++, tested without the engine (unreal/Make/test_people.py).
// Its bones come with the model (`beast_*.glb`, characters/person/src/beasts in the shared folder), all of them unturned
// at rest. Space of the body: metres, x to its left, y up, z forward, from between the feet.
#include <array>
#include <cstdint>
#include <functional>
#include <string>
#include <vector>

#include "FFPersonMath.h"

namespace FFBeast
{
	using FFPerson::Place;
	using FFPerson::Quat;
	using FFPerson::Vec;

	enum class Kind { Stag, Hind, Boar, Hare, Sheep, Dog, Goose, RidingHorse, CartHorse, Wolf, Clockhound, Goat, WildGoose, Many };
	/// The model of each, `SK_beast_...`.
	extern const char* const Names[int(Kind::Many)];

	struct Bone { std::string Name; int Parent; Vec At; };

	/// Whether a bone is one of ours; an import may add others.
	bool Knows(const std::string& Name);

	enum Trunk { Root, Body, Chest, Neck1, Neck2, Head, Tail1, Tail2, EarL, EarR, Key, WingL, WingR, TipL, TipR, Trunks };

	/// The bones of one model, once for all animals that have it.
	struct Frame
	{
		std::vector<Bone> Bones;
		std::array<int, Trunks> Is{};                    // number of a bone, or -1
		std::array<std::array<int, 4>, 4> Leg{};         // front left, front right, hind left, hind right: from the top, or -1
		float Hip = 1;                                   // metres from the ground to the top of the legs
		/// False if it is not a skeleton of ours.
		bool Read(std::vector<Bone> From);
	};

	/// What is known about an animal in this picture.
	struct Seen
	{
		double X = 0, Y = 0, Z = 0;
		float Yaw = 0;              // 0 looks along z, a quarter turn along x
		float Seconds = 1 / 30.f;   // since the picture before
		float Graze = 0;            // 1: it feeds while it stands
		bool bAlert = false;        // it has seen somebody
		float LookAt = 0;           // the way there, beside its own
		bool bFalls = false;        // it lies on its side, or is falling
		float Rest = 0;             // 1: it lies down on its legs, 0.5: halfway, which for a dog is to sit
		float Growls = 0;           // 1: head low before a foe, ears back; a wolf crouches to leap
		bool bWound = true;         // the key of a clockwork turns
		bool bFlies = false;        // with wings, over whatever is below
	};

	using Ground = std::function<float(double X, double Z)>;

	class Beast
	{
	public:
		Beast(const Frame& Of, Kind What, uint32_t Seed);
		void Step(const Seen& What, const Ground& Floor);
		/// Every bone, in the space of the body.
		std::vector<Place> Now;
		/// How far the wings are spread. At 0 they are folded away, and the game hides them.
		float Spread = 0;
		/// For the tests: metres that a standing foot is from where it should be, and whether each stands.
		float Slipped = 0;
		std::array<bool, 4> Stands{};
		std::array<Vec, 4> Soles{}; // in the world, from the first place on

	private:
		struct FootState
		{
			Vec Stood;          // where it was when the animal began to lie down
			Vec At, From;       // the toe on the ground, or in the air without its lift
			float Yaw = 0, FromYaw = 0;
			float Step = -1;    // a step on the spot, 0 to 1
			float Up = 0, Heel = 0;
			float Since = 0, HeelFrom = 0; // when in its turn it left the ground, and how it stood
			bool bStands = true;
		};
		struct Pace { float Duty, Long, Trot, Gallop; };
		Pace Choose(float Speed) const;
		float Later(int Leg) const;
		void MoveFoot(int Leg, const Pace& Is, float Time);
		void Trunks_(const Pace& Is, float Time);
		float Reach(int Leg) const;
		void Bend(int Leg);
		Vec Home(int Leg) const;
		/// What `Rest` makes of something that is `Up` on its feet, `Half` halfway and `Low` when it lies.
		float Rested(float Standing, float Half, float Low) const;
		float Wander(uint32_t Salt, float Every) const;

		const Frame& F;
		Kind K;
		uint32_t Bits;
		Seen W;
		double AnchorX = 0, AnchorZ = 0;
		Vec Here, Velocity;
		Quat Facing;
		std::array<FootState, 4> Feet;
		std::array<float, 4> High{}; // of the ground under each foot
		const Ground* Floor = nullptr;
		bool bStarted = false, bMoves = false, bLifts = false;
		float Clock = 0, Phase = 0, LastYaw = 0, Turning = 0;
		float Trot = 0, Gallop = 0, Go = 0, Down = 0, Low = 0, Rest = 0, Shake = 0;
		FFPerson::Follow<float> Grazes, Wakes, Looks, Slope, Level, Threat;
		float Wound = 0;            // how far the key has turned, radians
	};
}
