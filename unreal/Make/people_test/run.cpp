// Lets the bodies of Source/FFPeople walk and work without the engine, and says how well they do. See test_people.py.
//     run motion.bin read|walk|acts|works|doings|steady|speeds|apron|idle|meets|talks|reach|climb|between|cost|fight PICTURES_A_SECOND
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iterator>

#include "FFBetween.h"
#include "FFDoings.h"
#include "FFPersonPose.h"
#include "FFRoutes.h"
#include "FFSize.h"
#include "FFShed.h"
#include "FFToolArm.h"

using namespace FFPerson;

static float Between(Quat A, Quat B) { return (A * B.Back()).Turned().Length(); }

/// Follows one person and keeps the worst that happens.
struct Watch
{
	const Moves& M;
	PersonPose Body;
	Seen S;
	std::vector<Place> Was;
	std::vector<float> Slides, Turns;
	int Stands = 0, Drags = 0, Counted = 0;
	float Low = 9, Limbs = 0, Apron = 9, Knees = 9;
	double Stood[2][2] = {};
	bool bStood[2] = {};
	double Time = 0;
	PersonPose::Ground Floor; // where there is one they walk on it
	float InAir = 0;           // seconds with no foot on the ground

	Watch(const Moves& InM, uint32_t Player, float Rate) : M(InM), Body(InM, Player) { S.Seconds = 1 / Rate; }

	void Go(float Forward, float Left = 0, float Turning = 0, float Rising = 0)
	{
		const Vec V = Yawed(S.Yaw) * Vec{Left, Rising, Forward};
		S.X += V.X * S.Seconds;
		S.Y += V.Y * S.Seconds;
		S.Z += V.Z * S.Seconds;
		S.Yaw += Turning * S.Seconds;
		if (Floor) { S.Y = double(Floor(S.X, S.Z)); }
		Body.Step(S, Floor);
		Time += S.Seconds;
		InAir += Body.Planted(0) || Body.Planted(1) ? 0 : S.Seconds;
		const Place Here{Yawed(S.Yaw), {float(S.X), float(S.Y), float(S.Z)}};
		const Quat Hips = Body.Now[M.KeyBone[Pelvis]].R * M.Rest[M.KeyBone[Pelvis]].R.Back();
		for (int K = 0; K < 2; ++K)
		{
			const auto& L = M.Leg[K];
			const Vec Thigh_ = Body.Now[L[Thigh]].P, Knee = Body.Now[L[Calf]].P, Ankle = Body.Now[L[Foot]].P;
			const Vec Ball_ = Here * Body.Now[L[Ball]].P;
			// in doubles: so far from the middle a float would shake by more than what is measured
			const Vec Turned_ = Yawed(S.Yaw) * Body.Now[L[Ball]].P;
			const double X = S.X + Turned_.X, Z = S.Z + Turned_.Z;
			if (Body.Planted(K) && bStood[K]) { Slides.push_back(float(std::hypot(X - Stood[K][0], Z - Stood[K][1])) / S.Seconds); }
			// a foot that says it left the ground, and is dragged over it
			++Counted;
			Stands += Body.Planted(K);
			const float Under = Floor ? Floor(X, Z) : float(S.Y);
			Drags += !Body.Planted(K) && !bStood[K] && Ball_.Y - Under < M.Rest[L[Ball]].P.Y + 0.004f && std::hypot(X - Stood[K][0], Z - Stood[K][1]) > 0.1f * S.Seconds;
			Stood[K][0] = X;
			Stood[K][1] = Z;
			bStood[K] = Body.Planted(K);
			if (S.bOnGround) { Low = std::min(Low, Ball_.Y - Under); }
			Limbs = std::max({Limbs, std::abs((Knee - Thigh_).Length() - M.Bones[L[Calf]].Rest.P.Length()), std::abs((Ankle - Knee).Length() - M.Bones[L[Foot]].Rest.P.Length())});
			Knees = std::min(Knees, (Knee - Thigh_).Cross(Ankle - Knee).Dot(Hips * Vec{1, 0, 0})); // never the wrong way
			// how far the end of the upper part of the apron is in front of the middle of the thigh, seen from the hips
			const auto Before = [&](Vec Hem, Vec Leg) { return Hem.Dot(Vec{0, Leg.Z, -Leg.Y}.Unit()); };
			const Quat Back = Hips.Back();
			Apron = std::min(Apron, Before(Back * (Body.Now[M.Apron[K][1]].P - Thigh_), Back * (Knee - Thigh_)));
		}
		for (size_t B = 0; !Was.empty() && B < Was.size(); ++B) { Turns.push_back(Between(Body.Now[B].R, Was[B].R) / S.Seconds); }
		Was = Body.Now;
	}
	void For(float Seconds, float Forward, float Left = 0, float Turning = 0)
	{
		for (float T = 0; T < Seconds - 1e-4f; T += S.Seconds) { S.For += S.What == Does::Nothing ? 0 : S.Seconds; Go(Forward, Left, Turning); }
	}
	static float At(std::vector<float>& All, float Part_)
	{
		std::sort(All.begin(), All.end());
		return All.empty() ? 0 : All[size_t(Part_ * float(All.size() - 1))];
	}
	void Say()
	{
		std::printf("{\"slide_mean\": %f, \"slide_95\": %f, \"slide_worst\": %f, \"low\": %f, \"limbs\": %f, \"turn_99\": %f, \"turn_worst\": %f, \"apron\": %f, \"knees\": %f}\n",
		            Mean(Slides), At(Slides, 0.95f), At(Slides, 1), Low, Limbs, At(Turns, 0.99f), At(Turns, 1), Apron, Knees);
	}
	static float Mean(const std::vector<float>& All) { float Sum = 0; for (float V : All) { Sum += V; } return All.empty() ? 0 : Sum / float(All.size()); }
};

/// The ways a player really goes, at the speeds of the rules, which change at once: every number is the worst of one route.
static int Routed(const Moves& M, float Rate)
{
	const auto Say = [](const char* Name, Watch& W, bool bLast = false)
	{
		std::printf("\"%s\": {\"slide\": %f, \"low\": %f, \"limbs\": %f, \"knees\": %f, \"air\": %f, \"drags\": %f}%s", Name, Watch::At(W.Slides, 1), W.Low, W.Limbs, W.Knees,
		            W.InAir / float(W.Time), float(W.Drags) / float(W.Counted), bLast ? "}\n" : ", ");
	};
	std::printf("{");
	{ Watch W(M, 7, Rate); W.For(1, 2.2f); W.For(3.14f, 2.2f, 0, 2); W.For(3.14f, 2.2f, 0, -2); Say("eight", W); }
	{ Watch W(M, 7, Rate); W.For(1, 7); W.For(3, 7, 0, 2.3f); W.For(3, 7, 0, -2.3f); Say("eight_sprint", W); }
	{ Watch W(M, 7, Rate); for (float V = 0; V < 7; V += W.S.Seconds) { W.Go(V); } for (float V = 7; V > 0; V -= W.S.Seconds) { W.Go(V); } Say("ramp", W); }
	{ Watch W(M, 7, Rate); for (int I = 0; I < 6; ++I) { W.For(1 + float(I) * 0.07f, I % 2 ? 7.f : 4.f); W.For(0.8f, 0); } Say("stops", W); }
	{ Watch W(M, 7, Rate); W.For(1, 4); W.For(1, -4); W.For(1, 4); Say("reverse", W); }
	{ Watch W(M, 7, Rate); for (const auto& [F, L] : {std::pair{4.f, 0.f}, {0.f, 4.f}, {-4.f, 0.f}, {0.f, -4.f}}) { W.For(0.034f, F, L); W.For(0.6f, 0); W.For(0.1f, F, L); W.For(0.6f, 0); } Say("taps", W); }
	{ Watch W(M, 7, Rate); W.For(1, 2.83f, 2.83f); W.For(1, 0, 4); W.For(1, 0, -4); Say("strafe", W); }
	{ Watch W(M, 7, Rate); W.For(1, 0); W.For(0.25f, 0, 0, 12.57f); W.For(0.8f, 0); W.For(1, 4); W.For(0.1f, 4, 0, 15.7f); W.For(0.8f, 4); Say("turns", W); }
	for (const float Steep : {0.3f, -0.3f})
	{
		Watch W(M, 7, Rate);
		W.Floor = [Steep](double, double Z) { return float(Steep * Z); };
		W.For(1, 0); W.For(2, 4); W.For(1, 0); W.For(1.5f, 0, 4); W.For(1.5f, 7); W.For(1, 0);
		Say(Steep > 0 ? "uphill" : "downhill", W, Steep < 0);
	}
	return 0;
}

static int Walked(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	One.S.X = 1769.6; // as far from the middle as the yard
	One.S.Z = 2040;
	One.For(1, 0);
	One.For(3, 1.4f);
	One.For(1, 0);
	One.For(2, 3.2f);
	One.For(2, 5);
	One.For(2, 1.4f, 0, 1.0f);
	One.For(1.5f, 0, 0, 1.5f);
	One.For(1.5f, 0, 1.2f);
	One.For(1.5f, -1.2f);
	One.S.What = Does::Building;
	One.S.For = 0;
	One.For(2, 0);
	One.For(2, 1.4f);
	One.S.What = Does::Crafting;
	One.S.For = 0;
	One.For(2, 0);
	One.S.What = Does::Nothing;
	One.S.bCarries = true;
	One.For(1, 0);
	One.For(2, 1.4f);
	One.S.bCarries = false;
	// a leap
	One.S.bOnGround = false;
	float Rising = 4;
	for (const double Floor = One.S.Y; One.S.Y >= Floor; Rising -= 9.8f * One.S.Seconds) { One.Go(1.4f, 0, 0, Rising); }
	One.S.Y = 0;
	One.S.bOnGround = true;
	One.For(2, 1.4f);
	One.For(1, 0);
	One.Say();
	return 0;
}

/// Every single act, standing and while walking, and up onto a horse and down again: nothing jumps, legs walk on.
static int Acted(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	float Fast = 0, Seat = 1.3f, Hips = 9, Raised = 0;
	int Walking = 0, Stepping = 0;
	std::vector<Vec> Was;
	// Hands in the world, where a jump would be seen.
	const auto Hands_ = [&]
	{
		const Place Here{Yawed(One.S.Yaw), {float(One.S.X - 1769.6), float(One.S.Y), float(One.S.Z - 2040)}};
		std::vector<Vec> At;
		for (int Side = 0; Side < 2; ++Side) { At.push_back(Here * One.Body.Now[M.Arm[Side][Wrist]].P); }
		return At;
	};
	const auto Jumps = [&]
	{
		const std::vector<Vec> At = Hands_();
		for (size_t Side = 0; !Was.empty() && Side < 2; ++Side) { Fast = std::max(Fast, (At[Side] - Was[Side]).Length() / One.S.Seconds); }
		Was = At;
	};
	const auto Go = [&](float Seconds, float Forward)
	{
		for (float T = 0; T < Seconds - 1e-4f; T += One.S.Seconds)
		{
			One.S.For += One.S.What == Does::Nothing ? 0 : One.S.Seconds;
			One.Go(Forward);
			// Walking, the body moves on by itself.
			if (Forward == 0) { Jumps(); }
			else { Was.clear(); }
			if (Forward > 0 && One.S.What != Does::Nothing) { ++Walking; Stepping += !One.Body.Planted(0) || !One.Body.Planted(1); }
		}
	};
	One.S.X = 1769.6;
	One.S.Z = 2040;
	Go(1, 0);
	for (uint32_t I = uint32_t(Does::Opening); I <= uint32_t(Does::Swinging); ++I)
	{
		const Does What = I == uint32_t(Does::Swinging) ? Does::Shrinking : Does(I); // a blow is faster: `Owned`
		if (What == Does::Mounting || What == Does::Dismounting) { continue; }
		for (const float Speed : {0.f, 1.4f})
		{
			One.S.What = What;
			One.S.For = 0;
			Go(Takes(What), Speed);
			One.S.What = Does::Nothing;
			Go(0.7f, Speed);
			Go(0.8f, 0);
		}
	}
	const float Slides = Watch::At(One.Slides, 1), Limbs = One.Limbs, Knees = One.Knees;
	// Onto a horse that stands 0.8 m to the right, and off it again.
	One.S.X -= 0.8;
	One.S.FromX = 0.8;
	One.S.Seat = Seat;
	One.S.What = Does::Mounting;
	One.S.For = 0;
	const int Pelvic = M.KeyBone[Pelvis];
	One.Go(0);
	const float Starts = std::abs(One.Body.Now[Pelvic].P.X - 0.8f);
	Was.clear(); // on the way there the pose is put anew
	for (float T = 0; T < Takes(Does::Mounting) + 0.3f; T += One.S.Seconds)
	{
		One.S.For += One.S.Seconds;
		One.Go(0);
		Jumps();
		Hips = std::min(Hips, One.Body.Now[Pelvic].P.Y);
		Raised = std::max(Raised, One.Body.Now[Pelvic].P.Y);
	}
	const float Sits = std::abs(One.Body.Now[Pelvic].P.Y - Seat) + std::abs(One.Body.Now[Pelvic].P.X);
	One.S.What = Does::Nothing;
	Go(0.5f, 0);
	// Both fists are closed round the reins, in front of the saddle.
	float Reins = 0, Open = 0;
	for (int Side = 0; Side < 2; ++Side)
	{
		const Place& Hand = One.Body.Now[M.Arm[Side][Wrist]];
		Reins = std::max(Reins, (Hand * M.GripOf(Side).P - Vec{Side == 0 ? 0.10f : -0.10f, Seat - 0.01f, 0.37f}).Length());
		for (const int B : M.OnArm[Side]) { if (M.Bones[B].Name.rfind("middle_03", 0) == 0) { Open = std::max(Open, (One.Body.Now[B].P - Hand.P).Length()); } }
	}
	One.S.Seat = 0;
	One.S.X += 0.8;
	One.S.FromX = -0.8;
	One.S.What = Does::Dismounting;
	One.S.For = 0;
	One.Go(0);
	Jumps();
	const float Still = One.Body.Now[Pelvic].P.Y;
	Go(Takes(Does::Dismounting) + 0.5f, 0);
	std::printf("{\"slide\": %f, \"limbs\": %f, \"knees\": %f, \"fast\": %f, \"stepping\": %f, \"starts\": %f, \"low\": %f, \"raised\": %f, \"sits\": %f, \"still\": %f, \"reins\": %f, \"open\": %f, \"down\": %f}\n",
		Slides, Limbs, Knees, Fast, float(Stepping) / float(Walking), Starts, Hips, Raised, Sits, Still, Reins, Open, One.Body.Now[Pelvic].P.Y);
	return 0;
}

/// Two people watch the same blows with different picture rates, and one of them came late.
static int Worked(const Moves& M, float Rate)
{
	double Landed[2][3] = {};
	// Where the clip alone has the hammer when it lands.
	std::vector<Quat> Turns(M.Bones.size());
	std::vector<Place> Clip_(M.Bones.size());
	Vec Hip;
	const Clip& Blow = M.Clips[Build];
	M.At(Blow, Blow.Mark, Turns, Hip);
	for (size_t B = 0; B < Clip_.size(); ++B)
	{
		const Place Own{Turns[B], int(B) == M.KeyBone[Pelvis] ? Hip : M.Bones[B].Rest.P};
		Clip_[B] = M.Bones[B].Parent < 0 ? Own : Clip_[M.Bones[B].Parent] * Own;
	}
	float AtMark = -1;
	Vec Hand[2];
	for (int K = 0; K < 2; ++K)
	{
		Watch One(M, 7, K == 0 ? 60 : Rate);
		One.S.What = Does::Building;
		double Clock = K == 0 ? 0 : 0.21;
		int Blows = 0;
		while (Clock < 4 - 1e-6)
		{
			Clock = std::min(4.0, Clock + One.S.Seconds);
			One.S.For = Clock;
			One.Go(0);
			if (K == 0 && std::abs(std::fmod(Clock, double(Blow.Seconds())) - Blow.Mark) < 1e-4) { AtMark = std::max(AtMark, (One.Body.Tool().P - M.Held(Clip_).P).Length()); }
			if (One.Body.bStruck && Blows < 3) { Landed[K][Blows++] = Clock; }
		}
		Hand[K] = One.Body.Tool().P;
	}
	std::printf("{\"apart\": [%f, %f, %f], \"first\": %f, \"hands\": %f, \"at_mark\": %f}\n", Landed[1][0] - Landed[0][0], Landed[1][1] - Landed[0][1],
	            Landed[1][2] - Landed[0][2], Landed[0][0], (Hand[0] - Hand[1]).Length(), AtMark);
	return 0;
}

/// What a body says.
struct Speaks { uint32_t doing = 0; uint64_t doing_since = 0; float look_up = 0; int32_t in_hand = -1; uint32_t at = 0; };

static int ToldWell()
{
	Speaks Is;
	Is.doing = 7;
	Is.doing_since = 100;
	Is.look_up = 30.0f;
	Is.in_hand = 12;
	Is.at = 99;
	const Work Now = Told(Is, 5.25);
	if (Now.What != Does::Repairing || std::abs(Now.For - 0.25) > 1e-9 || std::abs(Now.LookUp - Pi / 6) > 1e-5f || Now.InHand != 12 || Now.At != 99) { return 21; }
	Is.doing = 4;
	if (!Told(Is, 5.25).bCarries || Told(Is, 4).For != 0) { return 22; }
	Is.doing = FF_CHOPPING;
	const Does Chops = Told(Is, 5.25).What;
	Is.doing = FF_MINING;
	if (Chops != Does::Chopping || Told(Is, 5.25).What != Does::Mining) { return 25; }
	const std::pair<uint32_t, Does> Said[] = {{FF_CLIMBING, Does::Climbing}, {FF_OPENING, Does::Opening}, {FF_SWITCHING, Does::Switching},
		{FF_HANDLING, Does::Handling}, {FF_EATING, Does::Eating}, {FF_DRINKING, Does::Drinking}, {FF_TENDING, Does::Treating},
		{FF_MOUNTING, Does::Mounting}, {FF_DISMOUNTING, Does::Dismounting}, {FF_STOOPING, Does::Stooping}, {FF_DRESSING, Does::Dressing},
		{FF_UNSHEATHING, Does::Unsheathing}, {FF_SHEATHING, Does::Sheathing}, {FF_WHISTLING, Does::Whistling}, {FF_SMITHING, Does::Smithing},
		{FF_SWINGING, Does::Swinging}};
	for (const auto& [Number, Means] : Said)
	{
		Is.doing = Number;
		const Work Read_ = Told(Is, 5.25);
		if (Read_.What != Means || Read_.Gesture != Shows::Nothing) { return 26; }
	}
	Is.doing = FF_POINTS;
	if (Told(Is, 5.25).What != Does::Nothing || Told(Is, 5.25).Gesture != Shows::Points) { return 27; }
	Is.doing = 1000;
	if (Told(Is, 5.25).What != Does::Nothing) { return 23; }
	return std::abs(LooksUp(-45.0f) + Pi / 4) < 1e-5f ? 0 : 24;
}

/// Three seconds at one speed each: which share of the time a foot stands, and is dragged, and how far a standing one slides.
static int Steady(const Moves& M, float Rate)
{
	std::printf("[");
	for (const float Speed : {0.7f, 1.4f, 1.9f, 3.2f, 4.6f, 5.5f})
	{
		Watch One(M, 7, Rate);
		One.For(3, Speed);
		One.Slides.clear();
		One.Stands = One.Drags = One.Counted = 0;
		One.For(3, Speed);
		std::printf("%s{\"speed\": %f, \"stands\": %f, \"drags\": %f, \"slide_worst\": %f}", Speed > 0.7f ? ", " : "", Speed, float(One.Stands) / float(One.Counted), float(One.Drags) / float(One.Counted),
		            Watch::At(One.Slides, 1));
	}
	std::printf("]\n");
	return 0;
}

/// From standing to the fastest run and back, slowly: how far any joint goes from picture to picture against the pictures
/// beside it, and the same where the step phase goes from 1 to 0.
static int Sped(const Moves& M, float Rate)
{
	PersonPose Body(M, 7);
	Seen S;
	S.Seconds = 1 / Rate;
	std::vector<Place> Was, Before;
	float Worst = 0, AtWrap = 0, Phase = 0;
	double WorstAt = 0;
	int Wraps = 0;
	bool bWrapped = false;
	constexpr float Long = 60;
	for (float T = 0; T < Long; T += S.Seconds)
	{
		const float Speed = 6 * (0.5f - 0.5f * std::cos(Whole * T / Long));
		S.Z += Speed * S.Seconds;
		Body.Step(S);
		if (!Before.empty() && Speed > 0.4f)
		{
			// the change of speed of every joint, in metres a second
			float Jerk = 0;
			for (size_t B = 0; B < Was.size(); ++B) { Jerk = std::max(Jerk, (Body.Now[B].P - Was[B].P * 2 + Before[B].P).Length() * Rate); }
			if (Jerk > Worst) { Worst = Jerk; WorstAt = Speed; }
			const bool bNow = Body.Phase < Phase;
			Wraps += bNow;
			if (bNow || bWrapped) { AtWrap = std::max(AtWrap, Jerk); }
			bWrapped = bNow;
		}
		Phase = Body.Phase;
		Before = Was;
		Was = Body.Now;
	}
	std::printf("{\"worst\": %f, \"worst_at\": %f, \"at_wrap\": %f, \"wraps\": %d}\n", Worst, WorstAt, AtWrap, Wraps);
	return 0;
}

/// How thigh and apron stand to the pelvis while running, for the formula to be worked out once more in test_people.py.
static int Aproned(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	std::printf("[");
	const auto Say = [&](const char* First)
	{
		const auto Beside = [&](int B) { return (One.Body.Now[M.KeyBone[Pelvis]].R * M.Rest[M.KeyBone[Pelvis]].R.Back()).Back() * One.Body.Now[B].R * M.Rest[B].R.Back(); };
		for (int K = 0; K < 2; ++K)
		{
			const Vec Leg = Beside(M.Leg[K][Thigh]) * (M.Rest[M.Leg[K][Calf]].P - M.Rest[M.Leg[K][Thigh]].P), Is = M.Rest[M.Leg[K][Calf]].P - M.Rest[M.Leg[K][Thigh]].P;
			const Quat A = Beside(M.Apron[K][0]), B = Beside(M.Apron[K][1]);
			std::printf("%s[[%f,%f,%f],[%f,%f,%f],[%f,%f,%f,%f],[%f,%f,%f,%f]]", K ? "," : First, Is.X, Is.Y, Is.Z, Leg.X, Leg.Y, Leg.Z, A.X, A.Y, A.Z, A.W, B.X, B.Y, B.Z, B.W);
		}
	};
	One.For(1, 0);
	Say("");
	for (int I = 0; I < 40; ++I) { One.For(0.07f, I < 20 ? 1.4f : 4.6f, I % 10 < 3 ? 0.8f : 0); Say(","); }
	std::printf("]\n");
	return 0;
}

/// Two people stand for a minute. How far their heads and hips turn and go, how unlike each other they are, and their feet.
static int Stood(const Moves& M, float Rate)
{
	Watch A(M, 7, Rate), B(M, 8, Rate);
	float Turns = 0, Goes = 0, Unlike = 0, Fast = 0;
	Quat First, Was;
	for (float T = 0; T < 60; T += A.S.Seconds)
	{
		A.Go(0);
		B.Go(0);
		const Place &Head_ = A.Body.Now[M.KeyBone[Head]], &Hips = A.Body.Now[M.KeyBone[Pelvis]];
		if (T == 0) { First = Was = Head_.R; }
		Turns = std::max(Turns, Between(Head_.R, First));
		Fast = std::max(Fast, Between(Head_.R, Was) / A.S.Seconds);
		Goes = std::max(Goes, std::abs(Hips.P.X));
		Unlike += Between(Head_.R, B.Body.Now[M.KeyBone[Head]].R) * A.S.Seconds / 60;
		Was = Head_.R;
	}
	std::printf("{\"turns\": %f, \"fast\": %f, \"goes\": %f, \"unlike\": %f, \"slide\": %f}\n", Turns, Fast, Goes, Unlike, Watch::At(A.Slides, 1));
	return 0;
}

/// Somebody stands two metres off, a quarter turn less a little to the left, then behind; and once more while they walk past.
static int Met(const Moves& M, float Rate)
{
	const auto Try = [&](float From, float Pace, float& At, float& Most, float& Fast)
	{
		Watch One(M, 7, Rate);
		One.S.bMeets = true;
		float Was = 0;
		for (float T = 0; T < 60; T += One.S.Seconds)
		{
			One.S.EyesX = One.S.X + 2 * std::sin(From);
			One.S.EyesZ = One.S.Z + 2 * std::cos(From);
			One.S.EyesY = 1.4;
			One.Go(Pace);
			const Quat Is = One.Body.Now[M.KeyBone[Head]].R * M.Rest[M.KeyBone[Head]].R.Back();
			const float Looks = YawOf(Is);
			At += (std::abs(Looks - From) < 0.2f) * One.S.Seconds / 60;
			Most = std::max(Most, std::abs(Looks));
			Fast = T > 0 ? std::max(Fast, std::abs(Looks - Was) / One.S.Seconds) : 0;
			Was = Looks;
		}
	};
	float At = 0, Most = 0, Fast = 0, Walks = 0, WalksMost = 0, Never = 0, Behind = 0;
	Try(1.0f, 0, At, Most, Fast);
	Try(0.8f, 1.2f, Walks, WalksMost, Fast);
	Try(3.0f, 0, Never, Behind, Fast);
	std::printf("{\"at\": %f, \"most\": %f, \"fast\": %f, \"walks\": %f, \"behind\": %f}\n", At, Most, Fast, Walks, Behind);
	return 0;
}

/// Speaks for ten seconds, listens for ten, then somebody comes. How far the hands go, how fast, and where they end up.
static int Talked(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	float Fast = 0, Speaks = 0, Rests = 9, High = 0, Nods = 0;
	Vec Was[2];
	for (float T = 0; T < 40; T += One.S.Seconds)
	{
		One.S.Talks = T < 10 ? 2 : T < 20 ? 1 : 0;
		One.S.bMeets = T > 25;
		One.S.EyesX = 0.5;
		One.S.EyesZ = 3;
		One.S.EyesY = 1.65;
		One.Go(0);
		for (int Side = 0; Side < 2; ++Side)
		{
			const Vec Is = One.Body.Now[M.Arm[Side][Wrist]].P;
			if (T > 0) { Fast = std::max(Fast, (Is - Was[Side]).Length() / One.S.Seconds); }
			Was[Side] = Is;
			if (T > 2 && T < 10) { Speaks = std::max(Speaks, Is.Z); }
			if (T > 12 && T < 20) { Rests = std::min(Rests, 1.2f - Is.Y); }
			High = std::max(High, Is.Y);
		}
		const Vec Nose = One.Body.Now[M.KeyBone[Head]].R * M.Rest[M.KeyBone[Head]].R.Back() * Vec{0, 0, 1};
		if (T > 10 && T < 20) { Nods = std::max(Nods, -Nose.Y); }
	}
	std::printf("{\"fast\": %f, \"speaks\": %f, \"rests\": %f, \"high\": %f, \"nods\": %f, \"limbs\": %f}\n", Fast, Speaks, Rests, High, Nods, One.Limbs);
	return 0;
}

/// One gesture from its second second on, for three seconds. Where the hands and the head go; `FF_DRAW` in the environment writes
/// every joint of every picture there.
static int Gestured(const Moves& M, float Rate, uint32_t What)
{
	Watch One(M, 7, Rate);
	std::FILE* Draw = std::getenv("FF_DRAW") ? std::fopen(std::getenv("FF_DRAW"), "w") : nullptr;
	float Fast = 0, High[2] = {}, Ahead[2] = {}, Near = 9, Low = 9, Turns = 0, Back = 9;
	Vec Was[2], Rest;
	for (float T = 0; T < 8; T += One.S.Seconds)
	{
		const bool bOn = T >= 2 && T < 5;
		One.S.Gesture = bOn ? Shows(What) : Shows::Nothing;
		One.S.GestureFor = bOn ? T - 2 : 0;
		One.Go(0);
		const auto& Now = One.Body.Now;
		for (int Side = 0; Side < 2; ++Side)
		{
			const Vec Is = Now[M.Arm[Side][Wrist]].P;
			if (T > 0) { Fast = std::max(Fast, (Is - Was[Side]).Length() / One.S.Seconds); }
			Was[Side] = Is;
			if (bOn)
			{
				High[Side] = std::max(High[Side], Is.Y);
				Ahead[Side] = std::max(Ahead[Side], Is.Z);
			}
		}
		if (T < 1.9f) { Rest = Was[1]; }
		if (bOn) { Near = std::min(Near, (Was[0] - Was[1]).Length()); }
		const Quat Looks = Now[M.KeyBone[Head]].R * M.Rest[M.KeyBone[Head]].R.Back();
		if (bOn)
		{
			Low = std::min(Low, (Looks * Vec{0, 0, 1}).Y);
			Turns = std::max(Turns, std::abs(YawOf(Looks)));
		}
		if (T > 7.5f) { Back = (Was[1] - Rest).Length(); }
		if (Draw)
		{
			for (size_t B = 1; B < Now.size(); ++B) { std::fprintf(Draw, "%f %d %f %f %f ", T, M.Bones[B].Parent, Now[B].P.X, Now[B].P.Y, Now[B].P.Z); }
			std::fprintf(Draw, "\n");
		}
	}
	if (Draw) { std::fclose(Draw); }
	std::printf("{\"fast\": %f, \"high\": [%f, %f], \"ahead\": [%f, %f], \"near\": %f, \"low\": %f, \"turns\": %f, \"back\": %f, \"slide\": %f, \"limbs\": %f}\n",
		Fast, High[0], High[1], Ahead[0], Ahead[1], Near, Low, Turns, Back, Watch::At(One.Slides, 1), One.Limbs);
	return 0;
}

/// Hands at a machine 0.6 m ahead, 1.4 m wide and as high as the hips, then without one, then with one that is too far.
static int Reached(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	One.S.What = Does::Working;
	One.S.X = 1769.6;
	One.S.Z = 2040;
	One.S.Yaw = 0.3f;
	const auto Middle = [&]
	{
		Vec Sum;
		int Many = 0;
		for (float T = 0; T < 1.5f - 1e-4f; T += One.S.Seconds, ++Many) { One.For(One.S.Seconds, 0); Sum += One.Body.Now[M.KeyBone[HandL]].P.To(One.Body.Now[M.KeyBone[HandR]].P, 0.5f); }
		return Sum * (1.f / float(Many));
	};
	One.For(1.5f, 0);
	const Vec Free = Middle();
	One.S.bHasThing = true;
	// a wall across the way, 0.6 m ahead of the feet, in the world and therefore askew before the body
	const double Low[3] = {One.S.X - 0.7, 0, One.S.Z + 0.6}, High[3] = {One.S.X + 0.7, 0.9, One.S.Z + 1.6};
	std::copy(Low, Low + 3, One.S.Low);
	std::copy(High, High + 3, One.S.High);
	One.For(1.5f, 0);
	const Vec At = Yawed(One.S.Yaw) * Middle(), Led = One.Body.Led();
	One.S.Low[2] += 5;
	One.S.High[2] += 5;
	One.For(1.5f, 0);
	const Vec Again = Middle();
	float Arms = 0;
	for (int K = 0; K < 2; ++K)
	{
		const auto& L = M.Arm[K];
		Arms = std::max(Arms, std::abs((One.Body.Now[L[Wrist]].P - One.Body.Now[L[LowerArm]].P).Length() - M.Bones[L[Wrist]].Rest.P.Length()));
	}
	std::printf("{\"height\": %f, \"ahead\": %f, \"side\": %f, \"led\": %f, \"back\": %f, \"free\": %f, \"arms\": %f, \"turn_worst\": %f}\n", At.Y, At.Z, At.X, Led.Length(), (Again - Free).Length(), Free.Y, Arms,
	            Watch::At(One.Turns, 1));
	return 0;
}

/// Up a ladder at 1.2 m/s, a stop halfway, and down again: every hand and foot either goes on or stays where it is.
static int Climbed(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	One.For(0.5f, 0);
	One.S.What = Does::Climbing;
	One.S.bOnGround = false;
	One.S.RungsFrom = 0;
	float Slip = 0, Off = 0, Short_ = 0, Least = 9;
	std::array<Vec, 4> Was{};
	int Pictures = 0;
	const auto Go = [&](float Seconds, float Rising)
	{
		for (float T = 0; T < Seconds; T += One.S.Seconds, ++Pictures)
		{
			One.Go(0, 0, 0, Rising);
			int Held = 0;
			for (int K = 0; K < 4; ++K)
			{
				Vec P = One.Body.Now[K < 2 ? M.Arm[K][Wrist] : M.Leg[K - 2][Ball]].P;
				P.Y += float(One.S.Y);
				const float Above = P.Y + (K < 2 ? 0.06f : -M.Rest[M.Leg[K - 2][Ball]].P.Y); // where it holds the rung
				const float Beside = std::abs(Above - 0.30f * std::round(Above / 0.30f));
				const bool bHolds = Beside < 0.004f;
				Held += bHolds;
				if (Pictures > 0 && bHolds && std::abs(P.Y - Was[K].Y) < 0.004f) { Slip = std::max(Slip, (P - Was[K]).Length()); }
				if (Rising == 0) { Off = std::max(Off, (P - Was[K]).Length()); }
				Was[K] = P;
			}
			if (Pictures > 0) { Short_ += Held < 2; Least = std::min(Least, float(Held)); }
		}
	};
	Go(2.3f, 1.2f);
	Go(0.1f, 0);
	Off = 0;
	Go(0.6f, 0);
	Go(2.1f, -1.2f);
	One.S.What = Does::Nothing;
	One.S.bOnGround = true;
	One.S.Y = 0;
	One.For(1, 0);
	std::printf("{\"slip\": %f, \"stopped\": %f, \"least_held\": %f, \"few_held\": %f, \"limbs\": %f, \"knees\": %f}\n", Slip, Off, Least, Short_ / float(Pictures), One.Limbs, One.Knees);
	return 0;
}

/// Into a skiff, rowing off and turning: how far the hands are from the oars and the hips from the bench.
static int Rowed(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	One.For(0.5f, 0);
	One.S.bRows = true;
	One.S.bOnGround = false;
	float Hands = 0, Hips = 0, Soles = 9, Knees = 9, Pulls = 0, Reach = 0, Wets = 0;
	Vec Blades[2], Were[2];
	for (float T = 0; T < 3; T += One.S.Seconds)
	{
		One.S.Oars = T / 1.7f - std::floor(T / 1.7f);
		One.Go(3, 0, 0.5f);
		const std::vector<Place>& Now = One.Body.Now;
		for (int K = 0; K < 2; ++K)
		{
			const float Out = K ? -1.f : 1.f;
			// As the skiff turns its oars: by a slanted axis through their pins.
			const Vec Pin{Out * 0.76f, 0.97f, 0.45f}, Axis{std::cos(0.40f), Out * -std::sin(0.40f), 0};
			const Vec Low{Out * std::cos(0.61f), -std::sin(0.61f), 0};
			const Vec Along = Quat::Round(Axis, 2 * Pi * One.S.Oars) * Low;
			const Vec Off = Now[M.Arm[K][Wrist]].P - Pin;
			Blades[K] = Pin + Along * 1.6f;
			Hands = std::max(Hands, (Off - Along * Off.Dot(Along)).Length());
			Soles = std::min(Soles, Now[M.Leg[K][Ball]].P.Y - M.Rest[M.Leg[K][Ball]].P.Y);
			Knees = std::min(Knees, Now[M.Leg[K][Calf]].P.Y);
		}
		for (int K = 0; K < 2; ++K)
		{
			// The water is a quarter of a metre over the keel: a blade in it goes back.
			if (T > 0 && Blades[K].Y < 0.2f) { Wets += One.S.Seconds; Pulls = std::max(Pulls, Blades[K].Z - Were[K].Z); }
			Were[K] = Blades[K];
			Reach = std::max(Reach, std::abs((Now[M.Arm[K][Wrist]].P - Now[M.Arm[K][UpperArm]].P).Length()));
		}
		const Vec Seat = Now[M.KeyBone[Pelvis]].P;
		Hips = std::max(Hips, (Seat - Vec{0, 0.72f, -0.15f}).Length());
	}
	std::printf("{\"hands\": %f, \"hips\": %f, \"soles\": %f, \"knees\": %f, \"pulls\": %f, \"wet\": %f, \"reach\": %f}\n", Hands, Hips, Soles, Knees, Pulls, Wets / 6, Reach);
	return 0;
}

/// The own hands seen from the own eyes: they hang loose, walk, run, jump, build, swim, hold a hammer and strike at nothing. Where they are in the
/// picture once they have come there, in degrees, and how fast they ever go.
static int Owned(const Moves& M, float Rate)
{
	PersonPose Body(M, 3);
	Seen S;
	S.bOwn = true;
	S.Seconds = 1 / Rate;
	Ready Hands_;
	float Low = 0, High = -90, Side = 0, Quick = 0, Arms = 0;
	int Hammers = 0;
	uint32_t Wants = 0;
	Vec Was[2];
	bool bWas = false;
	const auto Go = [&](float Seconds, float Speed, bool bWaits, bool bSwimming, bool bJumps)
	{
		S.What = bWaits ? Does::Nothing : Does::Building;
		S.For = 0;
		for (float T = 0; T < Seconds; T += S.Seconds)
		{
			S.For += S.Seconds;
			Hands_.Go(S.Seconds, bWaits, Speed, bJumps && T < 0.8f ? 4 - 10 * T : 0, !(bJumps && T < 0.8f) && !bSwimming, bSwimming, Wants);
			S.Own = Hands_;
			Body.Step(S);
			Hammers |= bWaits && Body.Holds() == HandTool::Hammer ? 1 << (Wants == 0 && Hands_.Holds == 0 ? 2 : bSwimming && T > 1 ? 1 : 0) : 0;
			for (int K = 0; K < 2; ++K)
			{
				const auto& A = M.Arm[K];
				const Vec Hand = Body.Now[A[Wrist]].P - Body.Now[M.KeyBone[Head]].P - EyesAt;
				if (bWas) { Quick = std::max(Quick, (Hand - Was[K]).Length() / S.Seconds); }
				Was[K] = Hand;
				if (!bWaits || T < 1) { continue; }
				Arms = std::max(Arms, std::abs((Body.Now[A[Wrist]].P - Body.Now[A[LowerArm]].P).Length() - M.Bones[A[Wrist]].Rest.P.Length()));
				const float Degrees = 180 / Pi, Tall = std::atan2(Hand.Y, Hand.Z) * Degrees;
				Low = std::min(Low, Tall);
				High = std::max(High, Tall);
				Side = std::max(Side, std::abs(std::atan2(Hand.X, Hand.Z)) * Degrees);
			}
			bWas = true;
		}
	};
	Go(3, 0, true, false, false);
	Go(3, 4, true, false, false);
	Go(3, 7, true, false, false);
	Go(3, 4, true, false, true);
	Go(2, 0, false, false, false);
	Wants = 1;
	Go(3, 0, true, false, false);
	Go(3, 7, true, false, false);
	Go(4, 0, true, true, false);
	Go(4, 1.8f, true, true, false);
	Go(3, 0, true, false, false);
	// Four blows at nothing while walking, with the fists and then with a tool: which hands came before the eyes, 1 the right, 2 the left.
	int Hits[2] = {};
	float Fast = 0;
	for (const bool bTool : {false, true})
	{
		S.bWithTool = bTool;
		for (int Blow = 0; Blow < 4; ++Blow)
		{
			S.What = Does::Swinging;
			int Far = 0;
			for (S.For = 0; S.For < Takes(Does::Swinging); S.For += S.Seconds)
			{
				Hands_.Go(S.Seconds, true, 4, 0, true, false, bTool ? 7 : 0);
				S.Own = Hands_;
				Body.Step(S);
				for (int K = 0; K < 2; ++K)
				{
					const Vec Hand = Body.Now[M.Arm[K][Wrist]].P - Body.Now[M.KeyBone[Head]].P - EyesAt;
					Fast = std::max(Fast, (Hand - Was[K]).Length() / S.Seconds);
					Was[K] = Hand;
					Far |= std::abs(Hand.X) < 0.1f && Hand.Z > 0.3f ? 2 >> K : 0;
				}
			}
			Hits[bTool] = Hits[bTool] * 10 + Far;
		}
	}
	// All work with movements for the own eyes, one after the other: how much of it a hand is in the picture, and nothing jumps.
	float Worst = 1, Work_ = 0;
	for (const Does What : {Does::Gathering, Does::Nothing, Does::Chopping, Does::Mining, Does::Nothing, Does::Stooping, Does::Stooping, Does::Crafting, Does::Nothing})
	{
		S.What = What;
		int All = 0, In_ = 0;
		const float Lasts = What == Does::Nothing ? 1.f : What == Does::Stooping ? 0.9f : 3.4f;
		for (S.For = 0; S.For < Lasts; S.For += S.Seconds)
		{
			Hands_.Go(S.Seconds, true, 0, 0, true, false, 0);
			S.Own = Hands_;
			Body.Step(S);
			bool bSeen = false;
			for (int K = 0; K < 2; ++K)
			{
				const Vec Hand = Body.Now[M.Arm[K][Wrist]].P - Body.Now[M.KeyBone[Head]].P - EyesAt;
				if (S.For > 0) { Work_ = std::max(Work_, (Hand - Was[K]).Length() / S.Seconds); }
				else { Work_ = std::max(Work_, (Hand - Was[K]).Length() * 60); }
				Was[K] = Hand;
				const Vec Palm = (Body.Now[M.Arm[K][Wrist]] * M.GripOf(K)).P - Body.Now[M.KeyBone[Head]].P - EyesAt;
				bSeen |= Palm.Z > 0.1f && std::abs(Palm.X) < 0.7f * Palm.Z && std::abs(Palm.Y) < 0.42f * Palm.Z;
			}
			++All;
			In_ += bSeen;
		}
		if (What != Does::Nothing) { Worst = std::min(Worst, float(In_) / float(All)); }
	}
	std::printf("{\"seen\": %f, \"work\": %f, \"low\": %f, \"high\": %f, \"side\": %f, \"quickest\": %f, \"arms\": %f, \"hammers\": %d, \"fists\": %d, \"tool\": %d, \"fast\": %f}\n", Worst, Work_, Low, High, Side, Quick, Arms, Hammers, Hits[0], Hits[1], Fast);
	return 0;
}

/// Goes down, walks bent low, stops and stands up again.
static int Crouched(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	One.For(1, 0);
	const auto Eyes = [&] { return One.Body.Now[M.KeyBone[Head]].P.Y; };
	const float Tall = Eyes();
	One.S.bCrouches = true;
	One.For(1.5f, 0);
	const float Still = Eyes();
	One.For(3, 1.7f);
	const float Goes = Eyes();
	One.S.bCrouches = false;
	One.For(1.5f, 0);
	std::printf("{\"tall\": %f, \"still\": %f, \"goes\": %f, \"after\": %f, \"low\": %f, \"limbs\": %f, \"knees\": %f}\n", Tall, Still, Goes, Eyes(), One.Low, One.Limbs, One.Knees);
	return 0;
}

/// Somebody becomes a twelfth of their size and grows again, standing and on the way, far from the middle of the map. All in
/// the metres of the world but `quick`, the fastest bone seen from the body itself.
static int Sized(const Moves& M, float Rate)
{
	constexpr double Least = 1.0 / 12;
	PersonPose Body(M, 7);
	Seen S;
	S.Seconds = 1 / Rate;
	BodySpace Space;
	double At[3] = {2040, 114, 1769.6}, Size = 1, Before = 0;
	std::vector<Place> Was;
	float Quick = 0, Slides = 0, Off = 0;
	double Rises = 0, Falls = 0;
	int Steps_ = 0;
	bool bOn[2] = {};
	double Stood[2] = {};
	const auto Go = [&](float Seconds, double Pace, double To)
	{
		const double From = Size;
		for (float T = 0; T < Seconds - 1e-4f; T += S.Seconds)
		{
			const double Done = std::min(1.0, (T + S.Seconds) / 0.45);
			const double Sized_ = From * std::pow(To / From, Done * Done * (3 - 2 * Done));
			const bool bChanges = Sized_ != Size;
			Size = Sized_;
			At[0] += Pace * Size * S.Seconds;
			Space.Be(At, Size, Size);
			S.X = Space.To(0, At[0]);
			S.Y = Space.To(1, At[1]);
			S.Z = Space.To(2, At[2]);
			S.Yaw = Pi / 2;
			Body.Step(S);
			for (size_t B = 1; B < Was.size(); ++B) { Quick = std::max(Quick, (Body.Now[B].P - Was[B].P).Length() * Rate); }
			Was = Body.Now;
			for (int K = 0; K < 3; ++K) { Off = std::max(Off, float(std::abs(Space.Back(K, K == 0 ? S.X : K == 1 ? S.Y : S.Z) - At[K]))); }
			const double Top = double(Body.Now[M.KeyBone[Head]].P.Y) * Size;
			if (Before > 0 && bChanges && Pace == 0) { (To < From ? Rises : Falls) = std::max(To < From ? Rises : Falls, To < From ? Top - Before : Before - Top); }
			Before = Top;
			for (int K = 0; K < 2; ++K)
			{
				const Vec Ball_ = Yawed(S.Yaw) * Body.Now[M.Leg[K][Ball]].P;
				const double X = Space.Back(0, S.X + double(Ball_.X));
				if (Body.Planted(K) && bOn[K] && !bChanges) { Slides = std::max(Slides, float(std::abs(X - Stood[K]) / Size) * Rate); }
				Steps_ += Body.Planted(K) && !bOn[K] && Pace > 0 && !bChanges && Size < 0.5;
				Stood[K] = X;
				bOn[K] = Body.Planted(K);
			}
		}
	};
	Go(1, 0, 1);
	const double Tall = Before;
	Go(1, 0, Least);
	const double Small = Before;
	Go(3, 1.4, Least);
	Go(1, 0, Least);
	Go(1, 0, 1);
	const double Again = Before;
	Go(1, 2, 1);
	Go(1, 2, Least);
	Go(1, 2, 1);
	std::printf("{\"tall\": %f, \"small\": %f, \"again\": %f, \"quick\": %f, \"slides\": %f, \"off\": %f, \"rises\": %f, \"falls\": %f, \"steps\": %d}\n", Tall, Small, Again, Quick, Slides, Off, Rises, Falls, Steps_);
	return 0;
}

/// The ways for films: whether they end, how far from the beginning they go, and how large the body is at the end.
static int Filmed()
{
	std::printf("{");
	for (const auto& [Name, Way] : {std::pair{"eight", &Eight}, {"taps", &Taps}, {"sizes", &Sizes}})
	{
		Walker At_, Other;
		double Long = 0, Ahead = 0, Back = 0, Side = 0, Least = 1;
		for (const Leg& Is : *Way) { Long += double(Is.Seconds); }
		for (double T = 0; T < Long; T += 1.0 / 30)
		{
			At_.Go(*Way, T);
			Ahead = std::max(Ahead, At_.Z);
			Back = std::min(Back, At_.Z);
			Side = std::max(Side, std::abs(At_.X));
			Least = std::min(Least, At_.Size);
		}
		for (double T = 0; T < Long; T += 1.0 / 144) { Other.Go(*Way, T); }
		std::printf("\"%s\": {\"seconds\": %f, \"ahead\": %f, \"back\": %f, \"side\": %f, \"least\": %f, \"size\": %f, \"ate\": %f, \"apart\": %f}%s", Name, Long, Ahead, Back, Side, Least, At_.Size, At_.Ate, std::hypot(At_.X - Other.X, At_.Z - Other.Z), Way == &Sizes ? "}\n" : ", ");
	}
	return 0;
}

/// Treads water, swims, and walks out at a bank: where the head, the hands and the feet are.
static int Swam(const Moves& M, float Rate)
{
	Watch One(M, 7, Rate);
	One.S.bSwims = true;
	One.S.bOnGround = false;
	const auto Bed = [](double, double Z) { return -3.f + Clamp(float(Z) - 9, 0, 6) * 0.5f; };
	float Low = 9, High = 0, Flat = 0, Upright = 9, Quick = 0;
	std::vector<Place> Was;
	double Before = 0;
	const auto Go = [&](float Seconds, float Speed, bool bSettled, bool bLies)
	{
		for (float T = 0; T < Seconds; T += One.S.Seconds)
		{
			One.S.Z += double(Speed * One.S.Seconds);
			One.S.Y = std::max(-1.4, double(Bed(0, One.S.Z)));
			One.S.bSwims = One.S.Y < -1.35;
			One.S.bOnGround = !One.S.bSwims;
			One.Body.Step(One.S, Bed);
			const std::vector<Place>& Now = One.Body.Now;
			const float Eyes = Now[M.KeyBone[Head]].P.Y;
			const float Down = Eyes - std::min(Now[M.Leg[0][Foot]].P.Y, Now[M.Leg[1][Foot]].P.Y);
			if (One.S.bSwims) { Low = std::min(Low, Eyes); High = std::max(High, Eyes); }
			if (bSettled && T > Seconds - 1.5f) { (bLies ? Flat : Upright) = bLies ? std::max(Flat, Down) : std::min(Upright, Down); }
			for (size_t B = 1; B < Was.size(); ++B) { Quick = std::max(Quick, (Now[B].P - Was[B].P + Vec{0, float(One.S.Y - Before), 0}).Length() / One.S.Seconds); }
			Was = Now;
			Before = One.S.Y;
		}
	};
	Go(3, 0, true, false);
	Go(4, 1.8f, true, true);
	Go(4, 1.8f, false, false);
	std::printf("{\"head_low\": %f, \"head_high\": %f, \"flat\": %f, \"upright\": %f, \"quickest\": %f, \"out\": %d}\n", Low, High, Flat, Upright, Quick, int(!One.S.bSwims));
	return 0;
}

/// Poses 30 and 10 times a second, pictures at `Rate`: what is drawn in between slides no more than the poses do.
static int BetweenPoses(const Moves& M, float Rate)
{
	std::printf("{");
	for (const float Away : {10.f, 50.f})
	{
		PersonPose Body(M, 7);
		InBetween Shown;
		Seen S;
		const float Time = 1 / Rate, Every = PoseEvery(Away);
		double X = 1769.6, Z = 2040, Was[2][2] = {};
		float Yaw = 0, Waited = 0, Jump = 0, Late = 0;
		bool bStood[2] = {}, bPlanted[2] = {};
		std::vector<float> Slides;
		Vec Head_;
		int Poses = 0, Pictures = 0;
		for (float T = 0; T < 8; T += Time, ++Pictures)
		{
			const float Speed = T < 1 ? 0 : T < 4 ? 1.4f : T < 7 ? 3.2f : 0;
			Yaw += T > 2 && T < 3 ? 0.8f * Time : 0;
			X += std::sin(Yaw) * Speed * Time;
			Z += std::cos(Yaw) * Speed * Time;
			Shown.Pass(Time);
			Waited += Time;
			if (Pictures == 0 || Waited >= Every - Time * 0.5f)
			{
				S.X = X;
				S.Z = Z;
				S.Yaw = Yaw;
				S.Seconds = Waited;
				for (int K = 0; K < 2; ++K) { bPlanted[K] = Body.Planted(K); }
				Body.Step(S);
				for (int K = 0; K < 2; ++K) { bPlanted[K] = bPlanted[K] && Body.Planted(K); }
				Shown.Next(S.X, S.Y, S.Z, S.Yaw, Body.Now, Pictures ? Every : 0);
				Waited = 0;
				++Poses;
			}
			const Stand& Now = Shown.Now;
			for (int K = 0; K < 2; ++K)
			{
				const Vec P = Yawed(Now.Yaw) * Now.Bones[M.Leg[K][Ball]].P;
				if (bPlanted[K] && bStood[K]) { Slides.push_back(float(std::hypot(Now.X + P.X - Was[K][0], Now.Z + P.Z - Was[K][1])) / Time); }
				Was[K][0] = Now.X + P.X;
				Was[K][1] = Now.Z + P.Z;
				bStood[K] = bPlanted[K];
			}
			const Vec H = Now.Bones[M.KeyBone[Head]].P + Vec{float(Now.X - 1769.6), 0, float(Now.Z - 2040)};
			if (Pictures) { Jump = std::max(Jump, (H - Head_).Length() / Time); }
			Head_ = H;
			Late = std::max(Late, float(std::hypot(X - Now.X, Z - Now.Z)));
		}
		std::printf("%s\"poses\": %f, \"mean\": %f, \"slide_95\": %f, \"head\": %f, \"late\": %f}", Away < 30 ? "\"near\": {" : ", \"far\": {", float(Poses) / 8, Watch::Mean(Slides),
		            Watch::At(Slides, 0.95f), Jump, Late);
	}
	std::printf("}\n");
	return 0;
}

/// 40 people who walk on hills and work, a second of the game: how long all of them take for one pose each, in milliseconds.
static int Cost(const Moves& M, float Rate)
{
	std::vector<Watch> All;
	All.reserve(40);
	std::vector<InBetween> Shown(40);
	for (uint32_t I = 0; I < 40; ++I) { All.emplace_back(M, I, 30.f); }
	const PersonPose::Ground Hills = [](double X, double Z) { return float(0.3 * std::sin(X * 0.4) + 0.2 * std::sin(Z * 0.7)); };
	using Clock = std::chrono::steady_clock;
	std::vector<float> Poses, Draws;
	for (int T = 0; T < int(Rate) * 4; ++T)
	{
		const auto Start = Clock::now();
		for (size_t I = 0; I < All.size(); ++I)
		{
			Seen& S = All[I].S;
			S.What = I % 4 == 3 ? Does::Building : Does::Nothing;
			S.For += S.Seconds;
			S.Z += S.Seconds * float(I % 4) * 1.4f;
			S.Y = Hills(S.X, S.Z);
			All[I].Body.Step(S, Hills);
		}
		const auto Half = Clock::now();
		for (size_t I = 0; I < All.size(); ++I) { Shown[I].Next(0, 0, 0, 0, All[I].Body.Now, 0.1f); Shown[I].Pass(0.05f); }
		const auto End = Clock::now();
		Poses.push_back(std::chrono::duration<float, std::milli>(Half - Start).count());
		Draws.push_back(std::chrono::duration<float, std::milli>(End - Half).count());
	}
	std::printf("{\"bones\": %zu, \"poses\": %f, \"poses_95\": %f, \"between\": %f}\n", M.Bones.size(), Watch::At(Poses, 0.5f), Watch::At(Poses, 0.95f), Watch::At(Draws, 0.5f));
	return 0;
}

/// Every weapon swung round: how far the grip is from where the rules have the hand, and the blade from its line.
static int Fought(const Moves& M, float Rate)
{
	float Off = 0, Turned = 0, Left = 0, Chest = 0;
	for (const uint32_t Weapon : {0u, 1u, 3u, 4u})
	{
		PersonPose Body(M, 7);
		Seen S;
		S.Seconds = 1 / Rate;
		for (int Step = 0; Step < 90; ++Step)
		{
			FfSword Is{};
			Is.yaw = 40 * std::sin(Step * 0.1f);
			Is.pitch = 25 + 30 * std::cos(Step * 0.07f);
			S.Fight = Held(Is);
			S.Fight.Weapon = Weapon;
			Body.Step(S);
			const Place Held_ = M.Wielded(Body.Now);
			const Vec Guard = Weapon == 4 ? S.Fight.Hand + S.Fight.Way * RightGrip : S.Fight.Hand;
			Off = std::max(Off, (Held_.P - Guard).Length());
			Turned = std::max(Turned, std::acos(std::min(1.f, (Held_.R * Vec{0, 1, 0}).Dot(S.Fight.Way))));
			if (Weapon < 3)
			{
				const Vec Other = Body.Now[M.KeyBone[HandL]].P, Right = Body.Now[M.KeyBone[HandR]].P;
				Left = std::max(Left, (Other - Right).Length());
			}
			Chest = std::max(Chest, std::abs(Body.Now[M.KeyBone[Spine3]].R.Dot(M.Rest[M.KeyBone[Spine3]].R)));
		}
	}
	std::printf("{\"off\": %f, \"turned\": %f, \"hands\": %f, \"chest\": %f}\n", Off, Turned, Left, Chest);
	return 0;
}

/// Knocked down and joined people: how far the hands move in one picture, how far forward those of somebody are
/// who has hold, and how high those are who covers the head. Metres.
static int Grappled(const Moves& M, float Rate)
{
	PersonPose Body(M, 7);
	Seen S;
	S.Seconds = 1 / Rate;
	float Most = 0, Reach = 0, Covers = 0;
	Vec Was[2];
	int Step = 0;
	for (uint32_t Doing : {Grips::HasHold, Grips::IsHeld, Grips::Carries, Grips::IsCarried, Grips::Pins, Grips::IsPinned, Grips::KnockedDown, Grips::CoversUp, Grips::RollsAway, Grips::Rises})
	{
		for (int I = 0; I < int(Rate * 1.5f); ++I, ++Step)
		{
			FfSword Is{};
			Is.doing = Doing;
			Is.since = I / Rate;
			Is.spent = Doing == Grips::HasHold ? 1 : 0;
			S.Fight = Held(Is);
			Body.Step(S);
			for (int Side = 0; Side < 2; ++Side)
			{
				const Vec Hand = Body.Now[M.KeyBone[Side == 0 ? HandL : HandR]].P;
				if (Step > 0) { Most = std::max(Most, (Hand - Was[Side]).Length()); }
				Was[Side] = Hand;
			}
		}
		const Vec Left = Body.Now[M.KeyBone[HandL]].P, Head_ = Body.Now[M.KeyBone[Head]].P;
		if (Doing == Grips::IsHeld) { Reach = Left.Z; }
		if (Doing == Grips::CoversUp) { Covers = Left.Y - Head_.Y; }
	}
	std::printf("{\"most\": %f, \"reach\": %f, \"covers\": %f}\n", Most, Reach, Covers);
	return 0;
}

/// Ducking takes the head down and to the side, a kick takes the right foot up and forward, a shove both hands.
static int Kicked(const Moves& M, float Rate)
{
	float Head_[3] = {}, Side_[3] = {}, Foot_ = 0, Ahead = 0, Hands = 0;
	const uint32_t Doings[] = {0, Grips::Ducks, Grips::DucksGuarding, Grips::Kicks, Grips::Shoves};
	for (int D = 0; D < 5; ++D)
	{
		PersonPose Body(M, 7);
		Seen S;
		S.Seconds = 1 / Rate;
		for (int I = 0; I <= int(Rate); ++I)
		{
			FfSword Is{};
			Is.doing = Doings[D];
			Is.since = I / Rate;
			Is.spent = D == 1 ? 1 : D == 2 ? 2 : 0;
			S.Fight = Held(Is);
			Body.Step(S);
		}
		const Vec Top = Body.Now[M.KeyBone[Head]].P, Right = Body.Now[M.Leg[1][Foot]].P;
		if (D < 3) { Head_[D] = Top.Y; Side_[D] = Top.X; }
		if (D == 3) { Foot_ = Right.Y; Ahead = Right.Z; }
		if (D == 4) { Hands = std::min(Body.Now[M.KeyBone[HandL]].P.Z, Body.Now[M.KeyBone[HandR]].P.Z); }
	}
	std::printf("{\"down\": %f, \"aside\": %f, \"foot\": %f, \"ahead\": %f, \"hands\": %f}\n", Head_[0] - Head_[1], Side_[1] - Side_[2], Foot_, Ahead, Hands);
	return 0;
}

/// After the arrow is off, the string hand goes to the hip and comes back up.
static int Loosed(const Moves& M, float Rate)
{
	PersonPose Body(M, 7);
	Seen S;
	S.Seconds = 1 / Rate;
	float Low = 10, Up_ = 0, Most = 0;
	Vec Was;
	for (int I = 0; I < int(Rate * 2.5f); ++I)
	{
		const float At = I / Rate;
		FfSword Is{};
		Is.weapon = 5;
		Is.doing = At < 1 ? FF_WINDS_UP : FF_RECOVERS;
		Is.since = At < 1 ? At : At - 1;
		Is.length = At < 1 ? 1.f : 0.f;
		S.Fight = Held(Is);
		Body.Step(S);
		const Vec Hand = Body.Now[M.KeyBone[HandL]].P;
		if (I > 0) { Most = std::max(Most, (Hand - Was).Length()); }
		Was = Hand;
		if (At > 1) { Low = std::min(Low, Hand.Y); }
		Up_ = Hand.Y;
	}
	std::printf("{\"low\": %f, \"up\": %f, \"most\": %f}\n", Low, Up_, Most);
	return 0;
}

/// What comes off armour starts where it was worn, never jumps, comes to lie flat on the ground, and goes.
static int PlatesFall(const Moves& M)
{
	const auto Wrong = [](const char* What, uint32_t Seed) { std::fprintf(stderr, "a plate %s (%u)\n", What, Seed); return 1; };
	for (const Loose& One : LoosePlates)
	{
		if (One.Bone != std::string("head") && One.Bone != std::string("pelvis") && One.Bone != std::string("spine_03") && M.Find(One.Bone) < 0) { return Wrong("hangs on no bone", 0); }
	}
	if (!StillOn(1, 1) || StillOn(1, 2) || !StillOn(2, 2) || StillOn(2, 3)) { return Wrong("goes at the wrong time", 0); }
	for (uint32_t Seed = 0; Seed < 60; ++Seed)
	{
		const Vec Middle{0.2f, 1.45f, -0.05f}, Half{0.12f, Seed % 3 ? 0.10f : 0.03f, Seed % 3 ? 0.03f : 0.14f};
		const Place Worn{Quat::Round(Up, float(Seed)), {}};
		const float Floor = float(Seed % 5) * 0.1f - 0.2f;
		const Shed Falls(Worn, Middle, Half, Vec{1.5f, 1.3f, 0}, Floor, Seed);
		Vec Last = Worn * Middle;
		if ((Falls.At(0) * Middle - Last).Length() > 1e-4f) { return Wrong("starts elsewhere", Seed); }
		for (float T = 0; T < 1.f || !Falls.Lies(T); T += 1 / 60.f)
		{
			const Vec Now = Falls.At(T) * Middle;
			if ((Now - Last).Length() > 0.15f) { return Wrong("jumps", Seed); }
			if (Now.Y < Floor + 0.029f) { return Wrong("is in the ground", Seed); }
			if (T > 4) { return Wrong("never comes to lie", Seed); }
			Last = Now;
		}
		const Place Rests = Falls.At(5);
		const Vec Thin = Rests.R * (Seed % 3 ? Vec{0, 0, 1} : Up);
		if (std::abs(Thin.Y) < 0.999f || std::abs((Rests * Middle).Y - Floor - 0.03f) > 1e-3f) { return Wrong("does not lie flat", Seed); }
		if (Falls.Over(10) || !Falls.Over(20)) { return Wrong("stays too long or too short", Seed); }
	}
	struct { float yaw, pitch, lift, reach; int doing; int plates; } Told{0, 0, 0, 0, 0, 0b11'01'10};
	const Fighting F = Held(Told);
	return F.Plates[0] == 2 && F.Plates[1] == 1 && F.Plates[2] == 3 ? 0 : Wrong("is told wrongly", 0);
}

/// How near two pieces of line come to each other.
static float Apart(Vec A, Vec B, Vec C, Vec D)
{
	float Least = 9;
	for (int I = 0; I <= 24; ++I)
	{
		const Vec P = A.To(B, I / 24.f), Along = D - C;
		Least = std::min(Least, (P - C - Along * Clamp((P - C).Dot(Along) / Along.Dot(Along), 0, 1)).Length());
	}
	return Least;
}

/// The arm on the back: its links hold together, nothing jumps, no link goes through the head, and it gets where it should.
static int ArmReaches()
{
	const auto Wrong = [](const char* What, int Tool, int Target, float By) { std::fprintf(stderr, "the tool arm %s (tool %d, target %d, %f)\n", What, Tool, Target, By); return 1; };
	const Vec Targets[] = {{0, 1.2f, 0.5f}, {-0.4f, 1.0f, 0.4f}, {0.3f, 1.4f, 0.6f}, {-0.2f, 1.9f, 0.5f}, {-0.6f, 1.5f, 0.2f}, {0, 2.1f, 0.3f}};
	for (const float Rate : {24.f, 60.f, 144.f})
	{
		for (int Tool = 1; Tool < int(ArmTool::Many); ++Tool)
		{
			for (int Which = 0; Which < 6; ++Which)
			{
				const bool bHook = Tool == int(ArmTool::Hook);
				const Vec Target = bHook ? ToolArm::Shoulder + (Targets[Which] - ToolArm::Shoulder).Unit() * 9 : Targets[Which];
				ToolArm Arm;
				Place Was[ToolArm::Pieces];
				float Nearest = 9;
				for (int I = 0; I < int(5 * Rate); ++I)
				{
					const float T = I / Rate;
					const ArmDoes Does = T < 0.3f ? ArmDoes::Rests : T < 1.3f ? ArmDoes::Reaches : T < 2.4f ? ArmDoes::Holds : ArmDoes::ComesBack;
					const Place Back{Yawed(0.4f * T), {0.3f * T, 0, 1.0f * T}}; // they turn and walk meanwhile
					const Vec There = Back * Target;
					Arm.Step(Back, ArmTool(Tool), Does, There, I == 0, false, 1 / Rate);
					const Vec Elbow = Arm.At[ToolArm::Upper] * (Up * ToolArm::UpperLong), Wrist = Arm.At[ToolArm::Fore] * (Up * ToolArm::ForeLong);
					if ((Elbow - Arm.At[ToolArm::Fore].P).Length() > 2e-3f) { return Wrong("comes apart at the elbow", Tool, Which, T); }
					const Vec End = bHook ? Arm.At[ToolArm::Moving].P : Arm.At[ToolArm::Tip].P;
					if ((Wrist - End).Length() > 0.014f) { return Wrong("comes apart at the wrist", Tool, Which, T); }
					if ((Back * ToolArm::Shoulder - Arm.At[ToolArm::Upper].P).Length() > 1e-3f) { return Wrong("comes off its frame", Tool, Which, T); }
					if (I)
					{
						for (int P = 0; P < ToolArm::Tip; ++P)
						{
							const float Turned = Between(Arm.At[P].R, Was[P].R) * Rate;
							if (Turned > 36) { return Wrong("whips round (radians a second)", Tool, Which, Turned); }
						}
					}
					std::copy(std::begin(Arm.At), std::end(Arm.At), Was);
					const Vec Neck = Back * Vec{0, 1.60f, 0.0f}, Crown = Back * Vec{0, 1.72f, 0.02f};
					for (const auto& [A, B] : {std::pair{Arm.At[ToolArm::Upper].P, Elbow}, std::pair{Elbow, Wrist}, std::pair{Wrist, Arm.At[ToolArm::Tip] * (Up * (bHook ? 0.f : 0.12f))}})
					{
						Nearest = std::min(Nearest, Apart(A, B, Neck, Crown));
					}
					if (T > 1.2f && T < 1.3f && !bHook && Target.X < 0.1f) // on the left it only points at it
					{
						const float Off = (Arm.At[ToolArm::Tip] * (Up * (Tool == int(ArmTool::Claw) ? 0.125f : 0.24f)) - There).Length();
						const float Least = std::max(0.f, (Target - ToolArm::Shoulder).Length() - ToolArm::Longest - (Tool == int(ArmTool::Claw) ? 0.125f : 0.24f));
						if (Off > Least + 0.02f) { return Wrong("misses (metres)", Tool, Which, Off - Least); }
					}
					if (T > 2.2f && T < 2.4f && bHook && (Arm.At[ToolArm::Tip].P - There).Length() > 0.05f) { return Wrong("doesn't bring the hook there", Tool, Which, (Arm.At[ToolArm::Tip].P - There).Length()); }
				}
				if (Nearest < 0.145f) { return Wrong("goes through the head", Tool, Which, Nearest); }
				if (Arm.Out > 0.01f || Arm.Cable > 0) { return Wrong("isn't folded again", Tool, Which, Arm.Out); }
			}
		}
	}
	// What the library says, or an older one doesn't.
	struct { uint8_t arm = 2, arm_does = 1; FfPos arm_at{1500, 2500, -500}; int32_t arm_carries = 7; } Told;
	struct { int player = 0; } Older;
	const ArmWork Now = ArmOf(Told);
	return Now.Tool == ArmTool::Claw && Now.Does == ArmDoes::Reaches && Now.At[0] == 1.5 && Now.At[2] == -0.5 && Now.Carries == 7 && ArmOf(Older).Tool == ArmTool::None ? 0 : Wrong("is told wrongly", 0, 0, 0);
}

int main(int Count, char** Args)
{
	if (Count < 4) { return 1; }
	std::ifstream In(Args[1], std::ios::binary);
	const std::vector<uint8_t> Bytes{std::istreambuf_iterator<char>(In), {}};
	Moves M;
	std::string Why;
	if (!M.Read(Bytes.data(), Bytes.size(), Why)) { std::fprintf(stderr, "%s\n", Why.c_str()); return 2; }
	const float Rate = float(std::atof(Args[3]));
	if (!std::strcmp(Args[2], "fight")) { return Fought(M, Rate); }
	if (!std::strcmp(Args[2], "grapple")) { return Grappled(M, Rate); }
	if (!std::strcmp(Args[2], "kick")) { return Kicked(M, Rate); }
	if (!std::strcmp(Args[2], "loose")) { return Loosed(M, Rate); }
	if (!std::strcmp(Args[2], "sizes")) { return Sized(M, Rate); }
	if (!std::strcmp(Args[2], "filmed")) { return Filmed(); }
	if (!std::strcmp(Args[2], "routes")) { return Routed(M, Rate); }
	if (!std::strcmp(Args[2], "walk")) { return Walked(M, Rate); }
	if (!std::strcmp(Args[2], "acts")) { return Acted(M, Rate); }
	if (!std::strcmp(Args[2], "works")) { return Worked(M, Rate); }
	if (!std::strcmp(Args[2], "steady")) { return Steady(M, Rate); }
	if (!std::strcmp(Args[2], "speeds")) { return Sped(M, Rate); }
	if (!std::strcmp(Args[2], "apron")) { return Aproned(M, Rate); }
	if (!std::strcmp(Args[2], "idle")) { return Stood(M, Rate); }
	if (!std::strcmp(Args[2], "meets")) { return Met(M, Rate); }
	if (!std::strcmp(Args[2], "talks")) { return Talked(M, Rate); }
	if (!std::strncmp(Args[2], "gesture_", 8)) { return Gestured(M, Rate, uint32_t(std::atoi(Args[2] + 8))); }
	if (!std::strcmp(Args[2], "reach")) { return Reached(M, Rate); }
	if (!std::strcmp(Args[2], "climb")) { return Climbed(M, Rate); }
	if (!std::strcmp(Args[2], "row")) { return Rowed(M, Rate); }
	if (!std::strcmp(Args[2], "own")) { return Owned(M, Rate); }
	if (!std::strcmp(Args[2], "crouch")) { return Crouched(M, Rate); }
	if (!std::strcmp(Args[2], "swim")) { return Swam(M, Rate); }
	if (!std::strcmp(Args[2], "between")) { return BetweenPoses(M, Rate); }
	if (!std::strcmp(Args[2], "cost")) { return Cost(M, Rate); }
	if (!std::strcmp(Args[2], "shed")) { return PlatesFall(M); }
	if (!std::strcmp(Args[2], "arm")) { return ArmReaches(); }
	if (std::strcmp(Args[2], "doings")) { return 0; }
	return ToldWell();
}
