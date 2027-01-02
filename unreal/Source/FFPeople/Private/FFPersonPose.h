#pragma once
// The body of a person who isn't fighting: standing, walking, running, jumping, working. All walks share one step phase;
// a foot on the ground stays where it is; a new movement starts from the pose and the speed of the old one; the body leans
// into starts, stops and curves, and the head turns before the hips. It only shows what the server says and never moves
// anybody. Plain C++, tested without the engine (unreal/Make/test_people.py).
#include <functional>

#include "FFMoves.h"

namespace FFPerson
{
	/// A weapon in the hands of somebody who fights, in the space of the body, where the fight rules have it.
	struct Fighting
	{
		bool bHeld = false;
		Vec Hand;               // the guard of the weapon
		Vec Way{0, 1, 0};       // along the blade
		float Turn = 0;         // how far the blade is turned to the right of ahead, radians
		uint32_t Weapon = 0;    // as the rules count: 0 longsword, 1 axe, 2 mace, 3 dagger, 4 fists, 5 bow, 6 shield, 7 to 9 staves
		uint32_t Armour[3] = {}; // head, body, limbs: 0 work clothes, 1 padded, 2 riveted, 3 plate
		uint32_t Made[6] = {};   // the parts of a made one, FfSword.made
		uint32_t Plates[3] = {}; // how worn each piece is: 0 whole, 1 dented, 2 some plates gone, 3 most gone
		uint32_t Shell[3] = {};  // what each piece of armour is of, FfSword.shell
		float Drawn = 0;         // how far a bow is drawn, 0 to 1
		bool bGuards = false;
		bool bLies = false, bReels = false;
		/// `FfSword.doing` from `KnockedDown` on, else 0: down but still in the fight, or joined to another one.
		uint32_t Hold = 0;
		uint32_t Begins = 0;     // in a hold, what they begin to do: 1 a punch, 2 a knee, 3 a takedown, 4 getting free, 5 turning it round
		float Since = 0;         // seconds since `Hold`, a kick, a shove or loosing an arrow began
		bool bLooses = false;    // the arrow is off: the string hand goes for the next one
		bool bDucks = false;     // head and chest down
		float Leans = 0;         // of somebody who ducks: 1 to the left, -1 to the right
		uint32_t Kick = 0;       // `Grips::Kicks` to `Grips::Shoves`, else 0
	};

	/// The numbers of the rules for what knocked down and joined people do, as `FfSword.doing`.
	namespace Grips
	{
		constexpr uint32_t KnockedDown = 8, CoversUp = 9, RollsAway = 10, Rises = 11, HasHold = 12, IsHeld = 13, Carries = 14, IsCarried = 15,
			Pins = 16, IsPinned = 17;
		/// On their own feet: ducked, ducked with the guard up, and the moves without a weapon.
		constexpr uint32_t Ducks = 18, Kicks = 19, KicksLow = 20, Shoves = 21, DucksGuarding = 22;
		/// Seconds until a kick or shove lands, as the rules usually have them.
		constexpr float Wind = 1.0f;
		/// Somebody who lies on the ground.
		inline bool Lies(uint32_t Doing) { return Doing == KnockedDown || Doing == CoversUp || Doing == RollsAway || Doing == IsPinned; }
		/// Seconds of a roll over and of getting up, as the rules usually have them.
		constexpr float Roll = 1.0f, Rise = 1.3f;
	}

	/// The hands on the grip, so far below the guard along the blade, in metres: the right one, and the left of the longer weapons.
	constexpr float RightGrip = 0.052f, LeftGrip = 0.2f;
	/// From the grip of a bow to its string, and how much further that is drawn, in metres.
	constexpr float StringAt = 0.16f, Pull = 0.36f;

	/// Gestures, as somebody chose them: the numbers of the library from `FF_WAVES` on.
	enum class Shows : uint32_t { Nothing, Waves = 16, Beckons, Cheers, Claps, Nods, ShakesHead, Bows, Dances, Points, End };

	/// The own hands, seen from the own eyes while nothing else keeps them busy. What waits in the right one is
	/// `FfFrame.waits_in_hand`: 0 nothing, 1 the hammer, then the items.
	struct Ready
	{
		float Much = 0;                  // how far the hands are up, 0 to 1
		float Steps = 0;                 // 0 the left foot lands, 0.5 the right one
		float Walks = 0, Runs = 0;       // how much of each
		float Swims = 0, Ahead = 0;      // in the water, and there going ahead instead of staying
		float Stroke = 0;                // where the stroke is, 0 to 1
		float Sinks = 0;                 // behind a jump or a landing, metres
		uint32_t Holds = 0;              // what is in the right hand now
		float Lowers = 0;                // how far that hand is down to change it, 0 to 1

		/// One picture on. `bFree`: no work, load or weapon needs the hands. Metres a second.
		void Go(float Time, bool bFree, float Speed, float Rising, bool bOnGround, bool bSwimming, uint32_t Wants);

	private:
		float Sinking = 0, Fell = 0;

	public:
		bool Keeps() const { return Holds != 0 && Much > 0.35f && Swims < 0.35f; }
	};

	/// What is known about a person in this picture. The world here: metres, y up, a turn of 0 looks along z.
	struct Seen
	{
		double X = 0, Y = 0, Z = 0;
		float Yaw = 0;
		float Seconds = 0;            // since the last picture
		bool bOnGround = true;
		float LookUp = 0;             // radians
		Does What = Does::Nothing;
		double For = 0;               // seconds since that began; the same for everybody who watches
		bool bCarries = false;        // a load in both arms
		bool bWithTool = false;       // `Swinging`: with a tool instead of the fists
		float Seat = 0;               // height of the saddle, 0 on foot
		// Getting on a horse: where they stood; getting off: where the horse is. Beside the feet, in the world, 0 if unknown.
		double FromX = 0, FromY = 0, FromZ = 0;
		bool bOwn = false;            // the own arms, seen from the own eyes
		bool bCrouches = false;       // bent low, also while walking
		bool bSwims = false;          // the feet hang in deep water, head and neck are out
		bool bBraces = false;         // on a deck that moves under them
		bool bRows = false;           // on the bench of a rowing boat, whose keel is where the feet would stand
		float Oars = 0;               // where its oars are in their stroke, 0 to 1: at 0 the blades are lowest
		bool bHasThing = false;       // what the hands are at stands in this box
		double Low[3] = {}, High[3] = {};
		double RungsFrom = 0;         // height of the ladder's foot
		bool bMeets = false;          // somebody is near whom they look at now and then, with the eyes here
		double EyesX = 0, EyesY = 0, EyesZ = 0;
		int Talks = 0;                // 1 listens to others, 2 speaks to them
		Fighting Fight;
		Shows Gesture = Shows::Nothing;
		double GestureFor = 0;        // seconds since it began
		Ready Own;
	};

	class PersonPose
	{
	public:
		/// Height of the ground at a place, x and z.
		using Ground = std::function<float(double, double)>;

		/// `Player` makes small differences between people, the same ones for everybody who watches.
		PersonPose(const Moves& InMoves, uint32_t Player);

		void Reset() { bStarted = false; }
		/// One picture later. Without a ground it is flat where the person stands.
		void Step(const Seen& What, const Ground& Floor = {});

		/// Every bone in the space of the body.
		std::vector<Place> Now;
		/// Where the thing in the right hand is: handle along x, striking face along y.
		Place Tool() const { return M.Held(Now); }
		/// What that hand holds for its work.
		HandTool Holds() const
		{
			switch (Mode.What)
			{
			case Does::Building: case Does::Repairing: return HandTool::Hammer;
			case Does::Chopping: return HandTool::Axe;
			case Does::Mining: return HandTool::Pick;
			case Does::Smithing: return HandTool::Hammer;
			case Does::Eating: return HandTool::Bread;
			case Does::Shrinking: return HandTool::None; // the bite is the thing in the hand
			case Does::Drinking: return HandTool::Mug;
			case Does::Treating: return HandTool::Roll;
			case Does::Opening: case Does::Switching: case Does::Handling: case Does::Mounting: case Does::Dismounting: case Does::Stooping:
			case Does::Dressing: case Does::Unsheathing: case Does::Sheathing: case Does::Whistling: return HandTool::None;
			case Does::Digging: case Does::Reaping: return HandTool::None; // the spade or sickle is the thing in the hand
			default: return W.Own.Keeps() ? HandTool::Hammer : HandTool::None;
			}
		}
		/// The blow of the clip landed in this step, or the grip closed.
		bool bStruck = false;
		/// 0 the left foot lands, 0.5 the right one.
		float Phase = 0;
		bool Planted(int Side) const { return Feet[Side].bLocked; }
		/// How far the hands are led from the clip to the thing they work at, in metres.
		Vec Led() const { return Lead.At; }

	private:
		/// What decides which clips are shown. A change of it starts a new movement.
		struct Doing
		{
			bool bFlying = false, bMoving = false, bCarries = false, bRides = false, bRows = false, bClimbs = false, bSwims = false;
			Does What = Does::Nothing;
			bool operator==(const Doing&) const = default;
		};
		struct Share { int Clip = 0; float Much = 0; };
		struct FootState
		{
			bool bLocked = false, bLetGo = false; // let go: the leg did not reach any more, so not again in this step
			Vec At, From, Shift, Goes, Normal = Up; // goes: metres a second while it is in the air
			float Yaw = 0, FromYaw = 0, ShiftYaw = 0, Lift = 0, FromLift = 0, Y = 0, Under = 0, Step = -1, Takes = 1, Wrong = 0, HeelUp = 0, Soft = 0;
			Quat Sole;  // how the foot was turned in the air, in the world
			Vec Rolled; // what is left of that after coming out of the water
		};
		struct Goal { Vec Ankle, Ball; Quat Foot, Toe; };

		void Choose(float Time);
		int Mixed(Share (&Out)[2]) const;
		void Sample(float AtPhase, float Later, std::vector<Quat>& Turns, Vec& Hip);
		void CarryOver(float Time, float Settle);
		void Blend(float Time);
		void Lean(float Time, float Turned, Vec Pushed);
		void Trunk();
		void FeetInAir();
		void FeetOnGround(const Ground& Floor, float Time);
		Goal PlaceFoot(int Side, const Ground& Floor, float Time);
		bool StandsInClip(int Side, float Later) const;
		void BendLeg(int Side, const Goal& To, float Time);
		void BendArm(int Side, Vec To);
		void ReachOut(float Time);
		void Gesture(float Time);
		Shows Showing() const;
		void Gestured(float Time);
		bool HandShows(Shows What, int Side, Vec& To, Vec& Beat) const;
		void Climb();
		void Wield();
		/// Down on the ground or joined to another one: where the hands are then.
		void Grapple();
		void Unsheathe();
		void Boot();
		void Strike(float Time);
		void WorkSeen(float Time);
		bool Swings() const;
		void Swung();
		void OffTheFace();
		void Wait();
		void CloseHand(int Side);
		void LooseHand(int Side, Vec At, float Roll, float Curls);
		void HoldHand(int Side, Vec At, Vec Along);
		void Sit(float Time);
		Vec ReinAt(float Out, float Seat) const;
		void TakeReins(Vec Sat, float Seat, float Much);
		void Row();
		void Swum(const Ground& Floor, float Time);
		void Swim();
		void SwingArms();
		void PullArm(int Side, Vec To);
		void Aprons();
		float Behind(Vec Hip, Vec Ball) const;
		float Way() const;
		void MoveAll(Vec By);

		const Moves& M;
		uint32_t Bits = 0;
		float Offset = 0, Tempo = 1, FirstStep = 0;  // what is this person's own
		Seen W;
		Doing Mode;
		bool bStarted = false;
		double AnchorX = 0, AnchorZ = 0;             // places in here count from there, or they would be too coarse
		Place Here;
		Vec Velocity, Going;                         // of the weight, which takes its time, and of the legs, which don't
		Vec Stepping;                                // where to and how long, in the world
		float Cadence = 1;                           // steps of both feet in a second, below 0 going back
		float Strides = 1;                           // how long the steps are against those of the clips
		float LastYaw = 0, Pace = 0, SinceStart = 0, Still = 0, Steep = 0, Clock = 0, AirTime = 0, Landing = 0, Leap = 0, FallSpeed = 0;
		std::vector<Quat> Pose, Shown, ShownBefore, Upper, Next;
		Vec Hip, ShownHip, ShownHipBefore;
		// what is left of the previous movement
		std::vector<Vec> Rest, RestSpeed;
		Vec HipRest, HipRestSpeed;
		float Settle = 14;
		Follow<Vec> Leaning, Lead, Told[2];
		Vec Beats[2]; // what a gesture adds to each hand
		float Waves = -60, Raised[2] = {}, Waving = 0, Met = 0, Nods = 0; // seconds since they last waved; how far each hand has left the clip
		Follow<float> Base, YawLag, Dip, Gaze, GazeUp, Bowed, Danced, Shaken;
		float Afloat = 0, Prone = 0, Stroke = 0, Tipped = 0; // how far the strokes have taken over, how flat the body lies, where the stroke is
		Vec Lies, Held[2];                           // where lying in the water has the hips, beside where standing has them; the wrists
		bool bLands = false;                         // out of the water in this very picture
		float Crouched = 0, Hang = 0;                     // how far somebody has gone down who crouches, and their free arms with them
		Vec Gripped[2];                                   // where `Grapple` has the hands, going there without a jump
		uint32_t Had = 0;                                 // the hold of the picture before
		float Leant = 0;                             // how far the chest is to the side in a duck, 1 to the left
		bool bLeftStrikes = false;                   // the fist whose turn it is
		float Struck = 60;                           // seconds since the last blow at nothing began
		Does Seen_ = Does::Nothing;                  // the work that the own eyes see now
		float SeenFor = 0, SinceSeen = 60;           // for how long that says it goes on, and seconds since it changed
		std::vector<Place> ArmsAre[2], ArmsWere[2];  // the arms beside the own eyes: now, and before that change
		float Afoot = 0;                             // seconds since they last sat in a saddle
		float Reined = 0;                            // how far the hands have come to the reins
		float Saddled = 0;                           // the height of the saddle that they last sat in
		float Loose = 0, Hurry = 0;                  // how freely chest and arms swing with the steps, and how far it is a run
		float HipsWay = 0, Level = 1, Short = 0, Life = 0, Sway = 0;
		std::array<Quat, Keys> Extra;
		std::array<std::array<Place, 2>, 2> ClipFeet;  // left, right: foot and ball
		FootState Feet[2];
	};
}
