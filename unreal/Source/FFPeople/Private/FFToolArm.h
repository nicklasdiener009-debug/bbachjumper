#pragma once
// The tool arm on somebody's back: folded behind the shoulder at rest, over the shoulder and at the thing when it works, with
// a hook that flies on its cable, a claw or a drill at its end. Only a picture: the server says what it does. Plain C++,
// tested without the engine (unreal/Make/test_people.py). The models are arm_{piece} of the pack.
#include "FFPersonMath.h"
#include <cstdint>

namespace FFPerson
{
	/// As the library counts them: `arm` and `arm_does`.
	enum class ArmTool : uint8_t { None, Hook, Claw, Drill, Many };
	enum class ArmDoes : uint8_t { Rests, Reaches, Holds, ComesBack, Many };

	struct ArmWork
	{
		ArmTool Tool = ArmTool::None;
		ArmDoes Does = ArmDoes::Rests;
		double At[3] = {};      // where its head is or goes, in the world of the library, metres; not while it rests
		int32_t Carries = -1;   // the item in the claw, -1 for none
	};

	class ToolArm
	{
	public:
		enum Piece { Frame, Upper, Fore, Tip, Moving, Moving2, Moving3, Pieces };
		/// In the space of the worker at rest: the bolt that the arm hangs in, and how long its links are, as in the models. It is
		/// never held out quite straight: bent it goes round the head.
		static constexpr Vec Shoulder{-0.150f, 1.485f, -0.235f};
		static constexpr float UpperLong = 0.42f, ForeLong = 0.44f, Longest = 0.76f, CableOut = 0.012f;

		/// Every piece in the space of the body. `Moving` are the bit of the drill, the cable of the hook or the claw's fingers.
		Place At[Pieces];
		/// What the claw carries hangs here.
		Place Goods;
		/// How far the hook is out, in metres: the length of the cable, which is one metre in the model.
		float Cable = 0;
		/// 0 folded, 1 at its thing.
		float Out = 0;
		/// Whether this piece is there at all.
		bool Shows(Piece Which, ArmTool Tool) const
		{
			return Which <= Tip || (Tool == ArmTool::Claw) || (Which == Moving && (Tool == ArmTool::Drill || Cable > 0.02f));
		}

		/// `Back` takes the worker at rest to where the upper back is now, `To` is in the same space as that. `bElsewhere`:
		/// the thing itself is at another place than before, or it is another one.
		void Step(const Place& Back, ArmTool Tool, ArmDoes Does, Vec To, bool bElsewhere, bool bCarries, float Time)
		{
			const bool bWorks = Does == ArmDoes::Reaches || Does == ArmDoes::Holds;
			if (bWorks)
			{
				const Vec Now = Back.Back() * To;
				// A thing that is gone for another one is another way to go, not a jump. One that stays is followed at once,
				// however its wearer moves.
				if (Out < 0.02f) { Lags = {}; }
				else if (bElsewhere) { Lags.At += Goal - Now; }
				Lags.Go({}, 22, Time);
				Goal = Now + Lags.At;
			}
			// The hook has to be in again before the arm folds.
			const bool bStays = bWorks || (Tool == ArmTool::Hook && Cable > 0.05f);
			Way.Go(bStays ? 1.f : 0.f, bStays ? 11.f : 7.f, Time);
			Out = Clamp(Way.At, 0, 1);

			// It works from above the right shoulder, clear of the head.
			const Vec Hover = Shoulder + Vec{-0.10f, 0.42f, 0.30f}, Off = Goal - Hover;
			const Vec Aim = Off.Length() > 0.01f ? Off.Unit() : Vec{0, 0, 1};
			const float Head = Tool == ArmTool::Claw ? 0.125f : Tool == ArmTool::Drill ? 0.24f : 0.f;
			// The hook leaves from there; the others go to the thing, as near as they can.
			const Vec Goes = Tool == ArmTool::Hook ? Hover + Aim * 0.08f : Goal - Aim * Head;
			// Not across in front of the neck: what is on the left it only points at.
			const Vec End = Shoulder + (Vec{std::min(Goes.X, 0.f), Goes.Y, Goes.Z} - Shoulder).AtMost(Longest);
			const Vec Via = Shoulder + Vec{-0.30f, 0.62f, 0.02f};
			const float A = (1 - Out) * (1 - Out), B = 2 * Out * (1 - Out), C = Out * Out;
			Vec Wrist = Folded() * A + Via * B + End * C;
			// Its elbow is behind the back at rest, goes round the outside, and is up and outside at work.
			const Vec Elbows = Vec{-0.10f, -1, -0.35f} * A + Vec{-1.6f, 0.1f, -0.5f} * B + Vec{-0.8f, 0.75f, -0.25f} * C;
			if (Tool == ArmTool::Drill)
			{
				Turns.Go(Does == ArmDoes::Holds ? 17.f : 0.f, 9, Time);
				Bit = Part((Bit + Turns.At * Time) / Whole) * Whole;
				Shakes += Time * Turns.At / 17;
				Wrist += Vec{std::sin(Shakes * 97), std::sin(Shakes * 83 + 1), std::sin(Shakes * 71 + 2)} * (0.002f * Turns.At / 17);
			}

			const Vec Line = Wrist - Shoulder;
			const float Long = Clamp(Line.Length(), 0.04f, Longest);
			const Vec Dir = Line.Unit(), Side = Elbows.Beside(Dir).Unit();
			const float Along = (UpperLong * UpperLong - ForeLong * ForeLong + Long * Long) / (2 * Long);
			const Vec Elbow = Shoulder + Dir * Along + Side * std::sqrt(std::max(0.f, UpperLong * UpperLong - Along * Along));
			Wrist = Shoulder + Dir * Long;
			const Vec Hinge = Side.Cross(Dir);
			const auto Stand = [&Back, &Hinge](Vec From, Vec Along_)
			{
				const Vec X = Hinge.Beside(Along_).Unit();
				return Back * Place{Quat::Of(X, Along_, X.Cross(Along_)), From};
			};
			At[Frame] = Back;
			At[Upper] = Stand(Shoulder, (Elbow - Shoulder).Unit());
			const Vec Reach = (Wrist - Elbow).Unit();
			At[Fore] = Stand(Elbow, Reach);
			// What is at its end looks up at rest, goes along with the forearm on the way and then looks at the thing.
			const float Leaves = 1 - Smooth(0.1f, 0.55f, Out), Looks = Smooth(0.55f, 0.95f, Out);
			const Vec Points = (Vec{0, 1, 0.22f}.Unit() * Leaves + Reach * (1 - Leaves - Looks) + Aim * Looks).Unit();
			// It turns with the forearm and bends from there by the shortest way.
			const auto Ends = [&Back, &Hinge, Reach](Vec From, Vec Along_)
			{
				const Vec X = Hinge.Beside(Reach).Unit();
				return Back * Place{Quat::Between(Reach, Along_) * Quat::Of(X, Reach, X.Cross(Reach)), From};
			};

			if (Tool == ArmTool::Hook)
			{
				const Vec Exit = Wrist + Points * CableOut, Rest = Goal - Exit;
				const float Whither = bWorks && Out > 0.93f ? std::max(0.f, Rest.Length() - 0.03f) : 0.f;
				// Whoever is pulled to it has the cable taken in as fast as they come.
				if (Does == ArmDoes::Holds && bCaught) { Cable = Whither; }
				else { Cable = Whither > Cable ? std::min(Whither, Cable + 14 * Time) : std::max(Whither, Cable - 14 * Time); }
				bCaught = Does == ArmDoes::Holds && Out > 0.93f && Cable >= Whither;
				const Vec Flies = Rest.Length() > 0.05f ? (Points + (Rest.Unit() - Points) * Smooth(0, 0.3f, Cable)).Unit() : Points;
				At[Tip] = Ends(Exit + Flies * Cable, Flies);
				At[Moving] = Ends(Exit, Flies);
				return;
			}
			Cable = 0;
			At[Tip] = Ends(Wrist, Points);
			if (Tool == ArmTool::Drill)
			{
				At[Moving] = At[Tip] * Place{Quat::Round(Up, Bit), {0, 0.12f, 0}};
				return;
			}
			// It opens on the way there and closes on what it takes.
			const bool bNear = Does == ArmDoes::Reaches && Out > 0.3f;
			Opens.Go(bNear ? 0.55f : bCarries ? 0.24f : 0.03f, 16, Time);
			for (int K = 0; K < 3; ++K)
			{
				const Quat Round = Quat::Round(Up, K * Whole / 3);
				At[Moving + K] = At[Tip] * Place{Round * Quat::Round({1, 0, 0}, Opens.At), Round * Vec{0, 0, 0.040f} + Up * 0.050f};
			}
			Goods = At[Tip] * Place{{}, Up * 0.125f};
		}

	private:
		/// Where the forearm ends at rest: up again behind the shoulder.
		static constexpr Vec Folded() { return {Shoulder.X - 0.01f, Shoulder.Y + 0.03f, Shoulder.Z - 0.12f}; }
		/// Where it goes, in the space of the back, and how far that still lags behind the thing.
		Vec Goal;
		Follow<Vec> Lags;
		Follow<float> Way, Opens, Turns;
		float Bit = 0, Shakes = 0;
		bool bCaught = false;
	};
}
