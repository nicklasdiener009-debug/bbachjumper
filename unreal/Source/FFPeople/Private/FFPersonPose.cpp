#include "FFPersonPose.h"

namespace FFPerson
{
	namespace
	{
		// Metres a second: faster counts as walking, slower as standing again.
		constexpr float MoveOn = 0.25f, MoveOff = 0.12f, StillFor = 0.03f, Sooner = 0.03f;
		// A small step on the spot: seconds, and how far off a standing foot may be before it takes one.
		constexpr float StepTime = 0.26f, CatchTime = 0.1f, Kick = 240, StepFar = 0.09f, StepTurned = 0.45f;
		constexpr float MostLean = 0.21f;
		constexpr float SoftEnd = 0.04f;
		// A foot that goes over the ground is at least so high above it, in metres, from that speed on.
		constexpr float Clears = 0.035f, ClearsFrom = 0.5f, ClearsAll = 2.5f;
		// Between its fastest and its slowest steps the stride itself gets longer and shorter.
		constexpr float ShortStride = 0.35f, LongStride = 1.3f;
		// Seconds before a foot comes down that the hips begin to make room for it.
		constexpr float SoonStands = 0.12f;
		// Nobody walks like that: they were put somewhere else. Metres, and metres a second.
		constexpr float Jumped = 1.5f, JumpedSpeed = 25;
		// After a longer gap a person stands there afresh.
		constexpr float LongGap = 0.5f;

		/// A tilt towards a direction, as strong as it is long.
		Quat Tilt(Vec To) { return Quat::By(Up.Cross({To.X, 0, To.Z})); }
		/// Well mixed bits out of a player's number.
		uint32_t Own(uint32_t N)
		{
			N = (N ^ (N >> 16)) * 0x45d9f3bu + 0x9e3779b9u;
			N = (N ^ (N >> 16)) * 0x45d9f3bu;
			return N ^ (N >> 16);
		}
		/// Wanders smoothly between -1 and 1, one new goal for each whole number, never the same way for two seeds.
		float Wander(uint32_t Seed, float Time)
		{
			const float Floor = std::floor(Time);
			const auto Goal = [Seed](int N) { return float(Own(Seed + uint32_t(N) * 0x9e3779b1u) & 4095) / 2047.5f - 1; };
			return Mix(Goal(int(Floor)), Goal(int(Floor) + 1), Smooth(0.35f, 1, Time - Floor)); // rests, then goes on
		}

		// A ladder: metres between two rungs, and from the middle of the body to them.
		constexpr float Rung = 0.30f, RungsAhead = 0.35f;
		constexpr float DanceBeat = 1.9f; // a second
		constexpr float Inwards = 1.05f;  // how far loose hands turn their palms to each other
	}

	PersonPose::PersonPose(const Moves& InMoves, uint32_t Player) : Now(InMoves.Rest), M(InMoves), Bits(Own(Player))
	{
		Offset = float(Bits & 1023) / 1024 * M.Clips[Idle].Seconds();
		Tempo = 0.94f + 0.12f * float(Bits >> 10 & 1023) / 1023;
		FirstStep = 0.08f * (float(Bits >> 20 & 1023) / 1023 - 0.5f);
		for (auto* List : {&Pose, &Shown, &ShownBefore, &Upper, &Next}) { List->resize(M.Bones.size()); }
		Rest.resize(M.Bones.size());
		RestSpeed.resize(M.Bones.size());
	}

	void PersonPose::Step(const Seen& What, const Ground& Floor)
	{
		const Seen Before = W;
		W = What;
		W.Seconds = std::max(What.Seconds, 1e-4f);
		const float Time = W.Seconds;
		const Vec Moved{float(W.X - Before.X), float(W.Y - Before.Y), float(W.Z - Before.Z)};
		if (Time > LongGap || Moved.Length() > Jumped + JumpedSpeed * Time) { bStarted = false; }
		if (!bStarted)
		{
			AnchorX = W.X;
			AnchorZ = W.Z;
			Velocity = Going = Hip = HipRest = HipRestSpeed = Vec{};
			std::fill(Rest.begin(), Rest.end(), Vec{});
			std::fill(RestSpeed.begin(), RestSpeed.end(), Vec{});
			Leaning = Lead = {};
			YawLag = Dip = Gaze = GazeUp = Bowed = Danced = Shaken = {};
			Waves = 60;
			Seen_ = Does::Nothing;
			SinceSeen = 60;
			Afloat = Prone = Stroke = Tipped = 0;
			Lies = {};
			Loose = Hurry = Crouched = Hang = 0;
			Raised[0] = Raised[1] = Waving = Nods = 0;
			Met = Offset;
			Told[0] = Told[1] = {};
			Beats[0] = Beats[1] = {};
			Base = {float(W.Y), 0};
			Mode = {};
			Clock = Offset;
			Phase = SinceStart = Still = AirTime = HipsWay = Short = FallSpeed = Life = Sway = 0;
			LastYaw = W.Yaw;
			for (FootState& F : Feet) { F = {}; }
		}
		if (std::abs(W.X - AnchorX) + std::abs(W.Z - AnchorZ) > 200)
		{
			const Vec By{float(AnchorX - W.X), 0, float(AnchorZ - W.Z)};
			AnchorX = W.X;
			AnchorZ = W.Z;
			for (FootState& F : Feet) { F.At += By; F.From += By; }
		}
		Here = {Yawed(W.Yaw), {float(W.X - AnchorX), float(W.Y), float(W.Z - AnchorZ)}};

		Vec Pushed;
		// Into the saddle or out of it somebody is put at once: that is no speed.
		if (bStarted && W.Seat <= 0 && !W.bRows && Before.Seat <= 0)
		{
			const Vec Was = Velocity;
			Velocity = Velocity.To(Moved * (1 / Time), Ease(16, Time));
			Pushed = (Velocity - Was) * (1 / Time);
			// The legs hear of it sooner than the weight of the body, and of a stop at once.
			const Vec Goes = Moved * (1 / Time);
			Going = Going.To(Goes, Ease(Goes.Flat() < Going.Flat() ? 50.f : 30.f, Time));
			Still = Goes.Flat() < MoveOff ? Still + Time : 0;
			if (!W.bOnGround) { FallSpeed = W.What == Does::Climbing ? 0 : -Moved.Y / Time; }
		}
		else { Velocity = Going = {}; Still = 0; }
		const float Turned = Wrap(W.Yaw - LastYaw);
		LastYaw = W.Yaw;
		Clock += Time * Tempo;
		SinceStart = Mode.bMoving ? SinceStart + Time : 0;
		bStruck = bStarted && What.What == Before.What && W.For >= Before.For && M.Blows(W.What, W.For) > M.Blows(W.What, Before.For);
		// The same work began anew, or was cut short: go there without a jump.
		const bool bAnew = What.What == Before.What && W.What != Does::Nothing && std::abs(W.For - Before.For - Time) > 0.15;

		const Doing Old = Mode;
		Choose(Time);
		Swum(Floor, Time);
		if (bStarted && (!(Mode == Old) || bAnew))
		{
			CarryOver(Time, Mode.bFlying ? 13.f : Old.bFlying ? 15.f : Mode.bMoving ? 14.f : 11.f);
		}
		Blend(Time);
		Lean(Time, Turned, Pushed);
		Trunk();
		if (Mode.bRides && !Mode.bRows) { Saddled = W.Seat; Afoot = 0; }
		else if ((Afoot += Time) > 1.5f) { Saddled = 0; } // whoever leaves a boat or cart later didn't sit in it
		if (!Mode.bRides || Mode.bRows) { Reined = 0; }
		if (Mode.bSwims) { Swim(); FeetInAir(); }
		else if (Swings()) { FeetInAir(); Swung(); }
		else if (Mode.bRides) { FeetInAir(); Mode.bRows ? Row() : Sit(Time); }
		else if (Mode.bClimbs) { Climb(); FeetInAir(); }
		else if (Mode.bFlying) { FeetInAir(); }
		else { FeetOnGround(Floor, Time); }
		for (const int B : M.OnLegs) { Now[B] = Now[M.Bones[B].Parent] * Place{Pose[B], M.Bones[B].Rest.P}; }
		if (!Mode.bSwims && Afloat > 0.001f) { for (int Side = 0; Side < 2; ++Side) { PullArm(Side, Held[Side]); } }
		SwingArms();
		ReachOut(Time);
		Gesture(Time);
		Unsheathe();
		Boot();
		Wait();
		Strike(Time);
		WorkSeen(Time);
		OffTheFace();
		Aprons();
		bStarted = true;
	}

	// ---- which movement, and what is left of the one before

	void PersonPose::Choose(float Time)
	{
		const float Speed = Going.Flat();
		Pace = Mode.bMoving ? Mix(Pace, Speed, Ease(5, Time)) : Speed; // hands differ between the clips, so not at once
		const bool bWasInAir = Mode.bFlying, bFlew = bWasInAir || Mode.bClimbs || Mode.bSwims;
		Mode.bRows = W.bRows;
		Mode.bRides = W.Seat > 0 || W.bRows;
		Mode.bClimbs = W.What == Does::Climbing && !Mode.bRides;
		const bool bSwam = Mode.bSwims;
		Mode.bSwims = W.bSwims && !Mode.bRides && !Mode.bClimbs;
		bLands = bSwam && !Mode.bSwims;
		Mode.bFlying = !W.bOnGround && !Mode.bSwims && !Mode.bRides && !Mode.bClimbs;
		Mode.bCarries = !Mode.bClimbs && !Mode.bSwims && (W.bCarries || W.What == Does::Carrying);
		const bool bBusyElse = Mode.bFlying || (Mode.bRides && (Mode.bRows || W.What != Does::Mounting)) || Mode.bSwims;
		Mode.What = W.What == Does::Carrying || W.What == Does::Climbing || (W.What >= Does::Swinging && W.What < Does::Shrinking) || bBusyElse || (W.bOwn && SeenAtWork(W.What)) ? Does::Nothing : W.What;
		if (Mode.bFlying)
		{
			if (!bWasInAir)
			{
				AirTime = 0;
				Leap = 0.85f * Clamp((Speed - 0.8f) / 2, 0, 1); // from a run the legs stay in their stride
				Landing = Phase < 0.5f ? 0.5f : 1;
			}
			AirTime += Time;
			return;
		}
		if (bFlew && !Mode.bClimbs && !Mode.bSwims)
		{
			Dip.Speed = Clamp(FallSpeed, 0, 8) * 0.42f;
			Base = {Here.P.Y, 0};
			// the foot in front lands first
			if (Speed > MoveOn) { Phase = Leap > 0.3f ? Part(Landing) : (Feet[0].At - Feet[1].At).Dot(Going) > 0 ? 0 : 0.5f; }
			for (FootState& F : Feet) { F.bLocked = false; F.Step = -1; }
		}
		const bool bMoves = !Mode.bRides && !Mode.bClimbs && !Mode.bSwims && Speed > (Mode.bMoving ? MoveOff : MoveOn) && Still < StillFor;
		// the foot that is behind leaves first
		if (bMoves && !Mode.bMoving && !bFlew) { Phase = Part(((Feet[0].At - Feet[1].At).Dot(Going.Unit()) <= 0.02f ? 0.68f : 0.18f) + FirstStep); }
		Mode.bMoving = bMoves;
		if (Mode.bMoving)
		{
			Share Parts[2];
			float Stride = 0, Long = 0;
			for (int I = 0, Count = Mixed(Parts); I < Count; ++I)
			{
				const Clip& Is = M.Clips[Parts[I].Clip];
				Stride += Parts[I].Much / Is.Seconds();
				Long += Parts[I].Much * std::hypot(Is.Forward, Is.Left);
			}
			const float Slowest = Mix(1, 0.55f, Clamp(SinceStart * 1.6f, 0, 1));
			const float Quick = Clamp(Speed / Long, Slowest, 1.5f) * (1 + 0.5f * std::abs(Steep));
			Cadence = Stride * Quick * (std::abs(Way()) > 1.9f ? -1.f : 1.f);
			Phase = Part(Phase + Time * Cadence);
			Strides = Clamp(Speed / (Long * Quick), ShortStride, LongStride);
		}
	}

	/// The way somebody walks, seen from the body: 0 ahead, positive to the left.
	float PersonPose::Way() const
	{
		const Vec V = Here.R.Back() * Going;
		return std::atan2(V.X, V.Z);
	}

	/// The clips of the legs, with their shares.
	int PersonPose::Mixed(Share (&Out)[2]) const
	{
		if (Mode.bFlying)
		{
			Out[0] = {Air, 1 - Leap};
			Out[1] = {Run, Leap};
			return Leap < 0.01f ? 1 : 2;
		}
		if (!Mode.bMoving)
		{
			Out[0] = {Mode.What != Does::Nothing ? Moves::ClipOf(Mode.What) : Mode.bCarries || Mode.bRides ? Hold : Idle, 1};
			return 1;
		}
		int Fast = Walk;
		while (Fast < Run && Pace >= M.Clips[Fast].Forward) { ++Fast; }
		const float To = Smooth(M.Clips[Fast - 1].Forward, M.Clips[Fast].Forward, Pace);
		if (To > 0.99f) { Out[0] = {Fast, 1}; return 1; }
		Out[0] = {Fast - 1, 1 - To};
		Out[1] = {Fast, To};
		return To < 0.01f ? 1 : 2;
	}

	/// The pose of the clips alone, a little later than now if asked.
	void PersonPose::Sample(float AtPhase, float Later, std::vector<Quat>& Turns, Vec& HipOut)
	{
		Share Parts[2];
		const int Count = Mixed(Parts);
		for (int I = 0; I < Count; ++I)
		{
			const Clip& Is = M.Clips[Parts[I].Clip];
			double Time = Clock + Later;
			if (Mode.bFlying)
			{
				Time = AirTime + Later;
				if (Parts[I].Clip == Run) { Time = (Landing - 0.24f + 0.18f * Smooth(0, 0.7f, float(Time))) * Is.Seconds(); }
			}
			else if (Mode.bMoving) { Time = AtPhase * Is.Seconds(); }
			else if (Mode.What != Does::Nothing) { Time = W.For + Later; }
			if (I == 0) { M.At(Is, Time, Turns, HipOut); continue; }
			Vec Other;
			M.At(Is, Time, Upper, Other);
			for (size_t B = 0; B < Turns.size(); ++B) { Turns[B] = Turns[B].To(Upper[B], Parts[I].Much); }
			HipOut = HipOut.To(Other, Parts[I].Much);
		}
		// Work goes on from the waist upwards while the legs walk. A load is held up in the air, too.
		const bool bWorks = Mode.bMoving && Mode.What != Does::Nothing;
		if (!bWorks && !(Mode.bCarries && (Mode.bMoving || Mode.bFlying))) { return; }
		const Clip& Is = M.Clips[bWorks ? Moves::ClipOf(Mode.What) : Mode.bFlying ? Hold : Carry];
		Vec Unused;
		M.At(Is, bWorks ? W.For + Later : Mode.bFlying ? 0 : AtPhase * Is.Seconds(), Upper, Unused);
		for (size_t B = 0; B < Turns.size(); ++B) { if (M.Above[B]) { Turns[B] = Upper[B]; } }
	}

	/// The new movement starts from the pose and the speed of the old one; the difference fades out.
	void PersonPose::CarryOver(float Time, float InSettle)
	{
		Settle = InSettle;
		Vec Then;
		Sample(Phase, 0, Pose, Hip);
		Sample(Mode.bMoving ? Part(Phase + Time / 0.9f) : Phase, Time, Next, Then);
		for (size_t B = 0; B < Pose.size(); ++B)
		{
			Rest[B] = (Shown[B] * Pose[B].Back()).Turned();
			const Vec Was = (Shown[B] * ShownBefore[B].Back()).Turned(), Is = (Next[B] * Pose[B].Back()).Turned();
			RestSpeed[B] = ((Was - Is) * (1 / Time)).AtMost(12);
		}
		HipRest = ShownHip - Hip;
		HipRestSpeed = (((ShownHip - ShownHipBefore) - (Then - Hip)) * (1 / Time)).AtMost(3);
	}

	void PersonPose::Blend(float Time)
	{
		Sample(Phase, 0, Pose, Hip);
		const float Fade = std::exp(-Settle * Time);
		for (size_t B = 0; B < Pose.size(); ++B)
		{
			if (Rest[B].Dot(Rest[B]) + RestSpeed[B].Dot(RestSpeed[B]) * 0.01f >= 1e-7f)
			{
				const Vec Push = RestSpeed[B] + Rest[B] * Settle;
				Rest[B] = (Rest[B] + Push * Time) * Fade;
				RestSpeed[B] = (RestSpeed[B] - Push * (Settle * Time)) * Fade;
				Pose[B] = (Quat::By(Rest[B]) * Pose[B]).Unit();
			}
		}
		const Vec Push = HipRestSpeed + HipRest * Settle;
		HipRest = (HipRest + Push * Time) * Fade;
		HipRestSpeed = (HipRestSpeed - Push * (Settle * Time)) * Fade;
		Hip += HipRest;
		ShownBefore = bStarted ? Shown : Pose;
		ShownHipBefore = bStarted ? ShownHip : Hip;
		Shown = Pose;
		ShownHip = Hip;
	}

	// ---- the trunk

	/// What is added to the clips: weight, turning, looking.
	void PersonPose::Lean(float Time, float Turned, Vec Pushed)
	{
		// The head turns first, the chest follows, the hips last. Walking sideways or back turns the hips to the way.
		YawLag.At = Clamp(YawLag.At - Turned, -0.9f, 0.9f);
		YawLag.Go(0, Mode.bMoving ? 13.f : 9.f, Time);
		float To = 0;
		if (Mode.bMoving)
		{
			To = Way();
			if (std::abs(To) > 1.9f) { To = Wrap(To + Pi); }
			To = Clamp(To, -1.25f, 1.25f);
		}
		HipsWay += Wrap(To - HipsWay) * Ease(9, Time);
		const float Hips = YawLag.At + HipsWay;
		Extra[Pelvis] = Yawed(Hips);
		Extra[Spine1] = Extra[Spine2] = Extra[Spine3] = Yawed(-Hips * 0.25f);
		Extra[Neck] = Yawed(-Hips * 0.12f);
		Extra[Head] = Yawed(-Hips * 0.13f);
		Extra[HandR] = Extra[HandL] = {};

		// where the clip wants the feet, before the body sways over them
		const int Under = M.Bones[M.KeyBone[Pelvis]].Parent;
		Place Hung = (Under == 0 ? Place{Pose[0], M.Bones[0].Rest.P} : M.Rest[Under]) * Place{Pose[M.KeyBone[Pelvis]], Hip};
		Hung.R = Extra[Pelvis] * Hung.R;
		for (int Side = 0; Side < 2; ++Side)
		{
			Place Is = Hung;
			for (int K = 0; K < LegBones; ++K)
			{
				const int B = M.Leg[Side][K];
				Is = Is * Place{Pose[B], M.Bones[B].Rest.P};
				if (K >= Foot) { ClipFeet[Side][K - Foot] = Is; }
			}
			if (Mode.bMoving && Going.Flat() > 0.01f)
			{
				// The step goes where the body goes, also while the hips still turn there, and as far.
				const Vec Ahead = Yawed(Hips) * Vec{0, 0, 1};
				const Vec There = Vec{Going.X, 0, Going.Z}.Unit() * (std::abs(Way()) > 1.9f ? -Strides : Strides);
				Stepping = Stepping.To(There, SinceStart > 0 ? Ease(14, Time) : 1);
				const Vec By = (Here.R.Back() * Stepping - Ahead) * (ClipFeet[Side][1].P - Hung.P).Dot(Ahead);
				for (Place& Part_ : ClipFeet[Side]) { Part_.P += By; }
			}
		}

		// Leaning into starts, stops and curves, as a body has to.
		const Vec Push = Here.R.Back() * Vec{Pushed.X, 0, Pushed.Z};
		Leaning.Go(Mode.bFlying || Mode.bSwims ? Vec{} : (Push * (0.55f / 9.8f)).AtMost(MostLean), 9, Time);
		const Vec Over = Leaning.At;
		Extra[Pelvis] = Tilt(Over * 0.55f) * Extra[Pelvis];
		Extra[Spine1] = Tilt(Over * 0.20f) * Extra[Spine1];
		Extra[Spine3] = Tilt(Over * 0.15f) * Extra[Spine3];
		Extra[Head] = Tilt(Over * -0.45f) * Extra[Head];

		// Walking, the chest turns against the hips and the arms swing with it, more so in a run. Full hands stay quiet.
		const bool bLoose = Mode.bMoving && Mode.What == Does::Nothing && !Mode.bCarries && !W.Fight.bHeld;
		Loose += ((bLoose ? Smooth(0.3f, 1.3f, Pace) : 0.f) - Loose) * Ease(6, Time);
		Hurry += (Smooth(2.2f, 4.5f, Pace) - Hurry) * Ease(5, Time);
		const float Against = Loose * Mix(0.075f, 0.085f, Hurry) * std::cos(2 * Pi * Phase);
		for (const int Bone : {Spine1, Spine2, Spine3}) { Extra[Bone] = Yawed(Against / 3) * Extra[Bone]; }
		Extra[Neck] = Yawed(-Against * 0.5f) * Extra[Neck];
		Extra[Head] = Yawed(-Against * 0.5f) * Extra[Head];

		// Bent low: the hips go down and back over bent knees, the back leans over them, the eyes stay ahead.
		// Who pins another kneels over them, and who gets up goes through a crouch.
		const bool bBent = W.bCrouches || W.Fight.bDucks || W.Fight.Hold == Grips::Pins || (W.Fight.Hold == Grips::Rises && W.Fight.Since < Grips::Rise * 0.8f);
		const bool bLow = bBent && !Mode.bFlying && !Mode.bRides && !Mode.bClimbs && !Mode.bSwims && Mode.What != Does::Gathering && Mode.What != Does::Stooping && Mode.What != Does::Digging && Mode.What != Does::Reaping;
		Crouched += ((bLow ? 1.f : W.bBraces ? 0.3f : 0.f) - Crouched) * (bStarted ? Ease(9, Time) : 1);
		Hang += ((bLow && Mode.What == Does::Nothing && !Mode.bCarries && !W.Fight.bHeld ? 1.f : 0.f) - Hang) * (bStarted ? Ease(9, Time) : 1);
		const auto Bow = [this](int Bone, float Much) { Extra[Bone] = Quat::Round({1, 0, 0}, Crouched * Much) * Extra[Bone]; };
		Bow(Pelvis, 0.30f);
		Bow(Spine1, 0.16f);
		Bow(Spine2, 0.14f);
		Bow(Neck, -0.20f);
		// A duck takes head and chest further down, and to the side they lean to.
		Leant += ((W.Fight.bDucks ? W.Fight.Leans : 0.f) - Leant) * (bStarted ? Ease(9, Time) : 1);
		if (W.Fight.bDucks) { Bow(Spine3, 0.18f); }
		for (const int Bone : {Spine1, Spine2}) { Extra[Bone] = Quat::Round({0, 0, 1}, -0.22f * Leant) * Extra[Bone]; }
		Bow(Head, -0.32f);

		// Knees and back take up a landing.
		Dip.Go(0, 9, Time);
		Extra[Spine1] = Quat::Round({1, 0, 0}, Dip.At * 1.3f) * Extra[Spine1];
		Extra[Spine3] = Quat::Round({1, 0, 0}, Dip.At * 0.7f) * Extra[Spine3];

		// The back goes with the oars, the eyes stay ahead.
		if (Mode.bRows)
		{
			const float Leans = 0.16f + 0.14f * std::sin(2 * Pi * W.Oars);
			Extra[Spine1] = Quat::Round({1, 0, 0}, Leans) * Extra[Spine1];
			Extra[Neck] = Quat::Round({1, 0, 0}, Leans * -0.4f) * Extra[Neck];
			Extra[Head] = Quat::Round({1, 0, 0}, Leans * -0.6f) * Extra[Head];
		}

		// Who swims looks ahead over the water. Out of it the body rights itself.
		if (Tipped > 0.001f)
		{
			const auto Nod = [this](int Bone, float Much) { Extra[Bone] = Quat::Round({1, 0, 0}, Tipped * Much) * Extra[Bone]; };
			if (!Mode.bSwims) { Nod(Pelvis, 1); }
			for (const int Bone : {Spine1, Spine2, Spine3}) { Nod(Bone, -0.07f); }
			Nod(Neck, -0.35f);
			Nod(Head, -0.40f);
		}

		// Nobody stands like a post: the weight goes from foot to foot, and the eyes wander.
		const bool bIdle = !Mode.bMoving && !Mode.bFlying && !Mode.bSwims && !Mode.bRides && !Mode.bClimbs && Mode.What == Does::Nothing;
		Life += ((bIdle ? 1.f : 0.f) - Life) * Ease(bIdle ? 1.5f : 8.f, Time);
		Sway = Life * 0.022f * Wander(Bits + 1, Clock / 3.7f);
		const float Glance = Wander(Bits + 2, Clock / 2.3f), Turn = Life * 0.45f * Glance * std::abs(Glance) * (W.bMeets ? 0.3f : 1.f);
		Extra[Spine2] = Tilt({-Sway * 1.2f, 0, 0}) * Extra[Spine2];
		Extra[Neck] = Yawed(Turn * 0.4f) * Extra[Neck];
		Extra[Head] = Yawed(Turn * 0.6f) * Quat::Round({1, 0, 0}, Life * 0.05f * Wander(Bits + 3, Clock / 3.1f)) * Extra[Head];

		// Who comes near is looked at for a while, then the eyes go back to what they were at. Work lets go of them less often.
		float Meets = 0, MeetsUp = 0;
		if (W.bMeets && !Mode.bFlying && !Mode.bRides && !Mode.bClimbs)
		{
			const float East = float(W.EyesX - W.X), North = float(W.EyesZ - W.Z), Off = std::hypot(East, North);
			const float There = Wrap(std::atan2(East, North) - W.Yaw), Most = Mode.bMoving ? 0.9f : 1.2f;
			// Nobody turns the head to who is behind them.
			if (Off > 0.3f && std::abs(There) < Most + 0.6f && Wander(Bits + 4, Clock / 3.3f) > (Mode.What == Does::Nothing ? -0.45f : 0.35f))
			{
				Meets = Clamp(There, -Most, Most);
				MeetsUp = Clamp(std::atan2(float(W.EyesY - W.Y) - 1.66f, Off), -0.5f, 0.5f);
			}
		}
		Gaze.Go(Meets, 5, Time);
		GazeUp.Go(MeetsUp, 5, Time);
		Extra[Spine3] = Yawed(Gaze.At * 0.2f) * Extra[Spine3];
		Extra[Neck] = Yawed(Gaze.At * 0.3f) * Quat::Round({1, 0, 0}, Nods * 0.2f * (1 + std::sin(Clock * 9))) * Extra[Neck];
		Extra[Head] = Yawed(Gaze.At * 0.5f) * Extra[Head];

		// Looking up and down: mostly the head, a little the chest.
		const Vec Side = Yawed(Hips * 0.1f) * Vec{1, 0, 0};
		const float Look = Clamp(W.LookUp + GazeUp.At, -1.2f, 1.2f);
		Extra[Spine3] = Quat::Round(Side, -Look * 0.15f) * Extra[Spine3];
		// Who carries somebody back or pins them leans into it.
		if (const float Into = W.Fight.Hold == Grips::Carries ? 0.22f : W.Fight.Hold == Grips::Pins ? 0.18f : 0.f; Into > 0)
		{
			for (const int Bone : {Spine1, Spine2, Spine3}) { Extra[Bone] = Quat::Round({1, 0, 0}, Into) * Extra[Bone]; }
		}
		Extra[Neck] = Quat::Round(Side, -Look * 0.35f) * Extra[Neck];
		Extra[Head] = Quat::Round(Side, -Look * 0.50f) * Extra[Head];
		Gestured(Time);
		// Who swings turns the chest with the blade.
		if (W.Fight.bHeld)
		{
			const Quat Swung = Yawed(-Clamp(W.Fight.Turn, -1.5f, 1.5f) * 0.12f);
			Extra[Spine1] = Swung * Extra[Spine1];
			Extra[Spine2] = Swung * Extra[Spine2];
			Extra[Spine3] = Swung * Extra[Spine3];
		}
		// Whoever works looks at their hands, as in the clip.
		Level = Mix(Level, Mode.What == Does::Nothing && !Mode.bSwims ? 0.55f * (1 - Bowed.At) : 0.f, bStarted ? Ease(8, Time) : 1);
	}

	void PersonPose::Trunk()
	{
		for (size_t B = 0; B < Now.size(); ++B)
		{
			const int P = M.Bones[B].Parent, K = M.KeyOf[B];
			const Place Own{Pose[B], K == Pelvis ? Hip : M.Bones[B].Rest.P};
			Now[B] = P < 0 ? Own : Now[P] * Own;
			if (K < 0) { continue; }
			Now[B].R = (Extra[K] * Now[B].R).Unit();
			if (K == Head)
			{
				// Eyes stay level: about half of the head's nod and roll is taken out.
				const Quat Look = Now[B].R * M.Rest[B].R.Back(), Even = Yawed(YawOf(Look)) * Quat::Round({1, 0, 0}, -Clamp(W.LookUp + GazeUp.At, -1.2f, 1.2f));
				Now[B].R = Quat{}.To(Even * Look.Back(), Level) * Now[B].R;
			}
		}
		const float Down = 0.175f * Leaning.At.Length() + Clamp(Dip.At, -0.02f, 0.34f);
		// A dancer goes down with every beat, and to one side and the other with every second one.
		const float Beat = float(W.GestureFor) * DanceBeat * Pi, Dips = Danced.At * (0.035f + 0.03f * std::cos(2 * Beat));
		MoveAll(Leaning.At * 0.42f + Vec{Sway + Danced.At * 0.055f * std::sin(Beat), -Down - Dips - 0.36f * Crouched, -0.12f * Crouched} + (Mode.bSwims ? Vec{} : Lies));
	}

	/// The whole body but its root.
	void PersonPose::MoveAll(Vec By)
	{
		for (size_t B = 1; B < Now.size(); ++B) { Now[B].P += By; }
	}

	// ---- feet

	/// Legs as in the clip; remembers where the feet are for the landing.
	void PersonPose::FeetInAir()
	{
		for (int Side = 0; Side < 2; ++Side)
		{
			const Place Sole = Here * Now[M.Leg[Side][Ball]];
			FootState F;
			F.At = Sole.P;
			F.Yaw = YawOf(Here.R * Now[M.Leg[Side][Foot]].R * M.Rest[M.Leg[Side][Foot]].R.Back());
			F.Sole = Here.R * Now[M.Leg[Side][Foot]].R;
			F.Y = F.Under = Here.P.Y;
			F.Lift = std::max(0.f, Sole.P.Y - Here.P.Y - M.Rest[M.Leg[Side][Ball]].P.Y);
			Feet[Side] = F;
		}
	}

	void PersonPose::FeetOnGround(const Ground& Floor, float Time)
	{
		Goal To[2];
		for (int Side = 0; Side < 2; ++Side) { To[Side] = PlaceFoot(Side, Floor, Time); }
		// The hips follow the lower foot, softly.
		Steep = 0;
		Vec Way_;
		// On a slope they go up and down with it, and not behind it.
		if (Floor && bStarted)
		{
			constexpr double Half = 0.35;
			Way_ = Going.Flat() > 0.01f ? Vec{Going.X, 0, Going.Z}.Unit() : Vec{};
			Steep = Clamp(Floor(W.X + Way_.X * Half, W.Z + Way_.Z * Half) - Floor(W.X - Way_.X * Half, W.Z - Way_.Z * Half), -0.7f, 0.7f) / float(2 * Half);
			Base.At += Steep * Going.Flat() * Time;
		}
		// How high each foot would stand right below the hips.
		float High[2];
		for (int Side = 0; Side < 2; ++Side) { High[Side] = Feet[Side].Under - Steep * (Feet[Side].At - Here.P).Dot(Way_); }
		Base.Go(Mix(std::min(High[0], High[1]), (High[0] + High[1]) / 2, Mode.bMoving ? 0.8f : 0.3f), 13, Time);
		if (std::abs(Base.At - Here.P.Y) > 0.6f) { Base = {Here.P.Y, 0}; }
		const float Drop = Base.At - Here.P.Y;
		// Never further than the legs reach. A foot behind may lift its heel, so it needs less.
		const Place Into = Here.Back();
		// The hips come down softly, so they look a moment ahead.
		const Vec Onward = Into.R * Vec{Going.X, Steep * Going.Flat(), Going.Z} * Sooner;
		float Lacks = 0;
		for (int Side = 0; Side < 2; ++Side)
		{
			// A foot that comes down soon counts already, or the hips would be too high when it is there.
			const bool bSoon = Mode.bMoving && !Feet[Side].bLocked && !Feet[Side].bLetGo && StandsInClip(Side, SoonStands) && !StandsInClip(Side, 0);
			if (!Feet[Side].bLocked && !bSoon) { continue; }
			const auto& L = M.Leg[Side];
			const Vec Joint = Now[L[Thigh]].P + Vec{0, Drop, 0}, Ankle = Into * To[Side].Ankle - Vec{0, bSoon ? Feet[Side].Lift : 0, 0};
			const float Reach = (M.Bones[L[Calf]].Rest.P.Length() + M.Bones[L[Foot]].Rest.P.Length()) * 0.992f;
			const auto Lack = [&](Vec By)
			{
				const float Off = (Joint - Ankle + By).Flat(), Spare = 0.15f * Smooth(0, 0.25f, Behind(Joint + By, Into * To[Side].Ball));
				return Joint.Y + By.Y - Ankle.Y - std::sqrt(std::max(0.f, Reach * Reach - Off * Off)) - Spare;
			};
			Lacks = std::max({Lacks, Lack({}), Mode.bMoving && !bSoon && StandsInClip(Side, Sooner) ? Lack(Onward) : 0});
		}
		Short = bStarted ? Mix(Short, Lacks, Ease(22, Time)) : Lacks;
		MoveAll({0, Drop - Short, 0});
		for (int Side = 0; Side < 2; ++Side) { BendLeg(Side, To[Side], Time); }
	}

	/// Where the sole goes in the world: as in the clip, but locked while it stands, and on the real ground.
	PersonPose::Goal PersonPose::PlaceFoot(int Side, const Ground& Floor, float Time)
	{
		FootState& F = Feet[Side];
		const FootState& Other = Feet[1 - Side];
		const Place &FlatFoot = M.Rest[M.Leg[Side][Foot]], &FlatBall = M.Rest[M.Leg[Side][Ball]];
		const Place Ankle = Here * ClipFeet[Side][0], Sole = Here * ClipFeet[Side][1];
		const float Yaw = YawOf(Ankle.R * FlatFoot.R.Back());
		const Vec Aim = Sole.P, Was = F.At;
		float Lift = std::max(0.f, Aim.Y - Here.P.Y - FlatBall.P.Y);
		if (!bStarted)
		{
			F.At = Aim;
			F.Yaw = Yaw;
			F.bLocked = true;
		}
		const auto Off = [&] { F.Shift = F.At - Aim; F.ShiftYaw = Wrap(F.Yaw - Yaw); };
		if (bLands) { Off(); }
		if (F.Step >= 0 && Mode.bMoving)
		{
			F.Step = -1;
			F.Goes = {};
			Off();
		}
		else if (F.Step < 0 && !Mode.bMoving)
		{
			// one foot has to carry the body
			if (!F.bLocked && Other.Step >= 0 && F.Lift < 0.06f) { F.bLocked = true; }
			F.Wrong = std::max((F.At - Aim).Flat() / StepFar, std::abs(Wrap(F.Yaw - Yaw)) / StepTurned);
			if (!F.bLocked || (F.Wrong > 1 && Other.Step < 0 && Other.bLocked && F.Wrong >= Other.Wrong))
			{
				F.From = F.At;
				F.FromYaw = F.Yaw;
				F.FromLift = F.bLocked ? 0 : F.Lift;
				F.Goes = F.bLocked ? Vec{} : F.Goes.AtMost(4);
				// With both feet in the air the lower one comes down at once, to carry the body.
				F.Takes = !F.bLocked && !Other.bLocked && (F.Lift < Other.Lift || (F.Lift == Other.Lift && Side == 0)) ? CatchTime : StepTime;
				F.Step = 0;
				F.bLocked = false;
			}
		}
		if (F.Step >= 0)
		{
			// A small step on the spot, to where the foot belongs.
			F.Step += Time / F.Takes;
			const float U = Clamp(F.Step, 0, 1), S = Smooth(0, 1, U);
			F.At = F.From.To(Aim, S) + F.Goes * (F.Takes * U * (1 - U) * (1 - U)); // it swings on a little
			F.Yaw = F.FromYaw + Wrap(Yaw - F.FromYaw) * S;
			Lift = F.FromLift * (1 - S) + std::sin(Pi * U) * (F.Takes / StepTime) * (0.035f + 0.12f * std::min(0.3f, (F.From - Aim).Length()));
			if (U >= 1)
			{
				F.Step = -1;
				F.bLocked = true;
				Off();
			}
		}
		else if (Mode.bMoving)
		{
			if (SinceStart <= 0) { Off(); }
			const bool bStands = StandsInClip(Side, 0);
			F.bLetGo = F.bLetGo && bStands;
			// Walking, it stays where it is until the clip lifts it. It doesn't come down again in the same step.
			const float Apart = (F.At - Aim).Flat(), Most = Mix(0.42f, 0.34f, Clamp(SinceStart - 0.3f, 0, 1)) * std::max(1.f, Strides);
			if (F.bLocked && Apart > Most) { F.bLetGo = bStands; }
			const bool bOn = (bStands && !F.bLetGo) || (F.bLocked && Still > 0);
			if (F.bLetGo) { Lift = std::max(Lift, 0.04f); }
			if (bOn && !F.bLocked)
			{
				F.At = Aim + F.Shift;
				F.Yaw = Yaw + F.ShiftYaw;
			}
			F.bLocked = bOn;
			if (F.bLocked) { Off(); F.Goes = {}; }
			else
			{
				F.Shift = F.Shift * std::exp(-Time * 9);
				F.ShiftYaw *= std::exp(-Time * 9);
				// A leg has weight: its foot gathers speed and has a fastest.
				const Vec Wish = (Aim + F.Shift - Was) * (1 / Time);
				const Vec Goes = (F.Goes + (Wish - F.Goes).AtMost(Kick * Time)).AtMost(5 + 1.6f * Going.Flat());
				F.At = Was + Goes * Time;
				F.Shift = F.At - Aim;
				F.Yaw = Yaw + F.ShiftYaw;
			}
		}
		if (!Mode.bMoving) { F.bLetGo = false; }
		if (F.bLocked && !Mode.bMoving) { Lift = 0; }
		if (!F.bLocked && bStarted)
		{
			if (F.Step < 0) { F.Goes = (F.At - Was) * (1 / Time); }
			Lift = std::max(Lift, Clears * Smooth(ClearsFrom, ClearsAll, (F.At - Was).Flat() / Time));
		}
		if (bStarted) { Lift = Clamp(Lift, F.Lift - 3 * Time, F.Lift + 3 * Time); } // no foot comes up at once
		F.Lift = Lift;

		// The ground under the sole. A foot in the air also looks a little ahead, so that it clears a step.
		const auto High = [&](float X, float Z) { return Floor ? Floor(AnchorX + X, AnchorZ + Z) : Here.P.Y; };
		const float Under = High(F.At.X, F.At.Z);
		const float Y = F.bLocked ? Under : std::max(Under, High(F.At.X + Going.X * 0.13f, F.At.Z + Going.Z * 0.13f) - Steep * Going.Flat() * 0.13f);
		F.Under = Under;
		F.Y = bStarted ? std::max(Under, Mix(F.Y, Y, Ease(F.bLocked ? 60.f : Y > F.Y ? 28.f : 14.f, Time))) : Y;
		Vec Normal = Up;
		if (Floor)
		{
			constexpr float D = 0.1f;
			Normal = Vec{High(F.At.X - D, F.At.Z) - High(F.At.X + D, F.At.Z), 2 * D, High(F.At.X, F.At.Z - D) - High(F.At.X, F.At.Z + D)}.Unit();
			if (Normal.Y < 0.7f) { Normal = Up; } // the edge of something, not a slope to stand on
		}
		F.Normal = bStarted ? F.Normal.To(Normal, Ease(22, Time)).Unit() : Normal;
		const float Flat = Clamp(1 - Lift / 0.12f, 0, 1);
		const Quat Turn = Quat{}.To(Quat::Between(Up, F.Normal), Flat) * Yawed(F.Yaw - Yaw);
		Goal G;
		G.Ball = Vec{F.At.X, F.Y + FlatBall.P.Y * Mix(1, 1 / F.Normal.Y, Flat) + Lift, F.At.Z};
		G.Ankle = G.Ball + Turn * (Ankle.P - Aim);
		G.Foot = Turn * Ankle.R;
		G.Toe = Turn * Sole.R;
		// A swimmer's toes point back: the foot turns from there as it finds the ground.
		if (bLands) { F.Rolled = (F.Sole * G.Foot.Back()).Turned(); }
		if (F.Rolled.Dot(F.Rolled) > 1e-5f)
		{
			const Quat Roll = Quat::By(F.Rolled);
			G.Ankle = G.Ball + Roll * (G.Ankle - G.Ball);
			G.Foot = Roll * G.Foot;
			G.Toe = Roll * G.Toe;
			F.Rolled = F.Rolled * std::exp(-Time * 12);
		}
		// The heel must not go through the ground either.
		const Vec Heel = G.Ankle + G.Foot * (FlatFoot.R.Back() * Vec{0, -FlatFoot.P.Y, -0.05f});
		const float Least = F.Y - (F.Normal.X * (Heel.X - F.At.X) + F.Normal.Z * (Heel.Z - F.At.Z)) / F.Normal.Y;
		if (Heel.Y < Least)
		{
			const float Angle = std::asin(Clamp((Least - Heel.Y) / std::max(0.05f, (Heel - G.Ball).Length()), 0, 0.6f));
			const Quat Fix = Quat::Round((G.Foot * (FlatFoot.R.Back() * Vec{1, 0, 0})).Unit(), Angle);
			G.Ankle = G.Ball + Fix * (G.Ankle - G.Ball);
			G.Foot = Fix * G.Foot;
		}
		return G;
	}

	/// So many seconds from now.
	bool PersonPose::StandsInClip(int Side, float Later) const
	{
		Share Parts[2];
		float Sum = 0;
		for (int I = 0, Count = Mixed(Parts); I < Count; ++I)
		{
			const Clip& Is = M.Clips[Parts[I].Clip];
			Sum += (Is.Feet[int(Part(Phase + Later * Cadence) * Is.Pictures) % Is.Pictures] >> Side & 1) * Parts[I].Much;
		}
		return Sum > 0.5f;
	}

	void PersonPose::BendLeg(int Side, const Goal& To, float Time)
	{
		const auto& L = M.Leg[Side];
		const Place Into = Here.Back();
		const Vec Joint = Now[L[Thigh]].P, Toe = Into * To.Ball;
		Vec Target = Into * To.Ankle;
		Quat Sole = Into.R * To.Foot;
		const float Long = M.Bones[L[Calf]].Rest.P.Length(), Lower = M.Bones[L[Foot]].Rest.P.Length(), Far = (Long + Lower) * 0.996f;
		// Too far away: the heel comes up over the toes, as in a real stride. A foot in the air just stays nearer.
		const Vec Across = (Sole * (M.Rest[L[Foot]].R.Back() * Vec{1, 0, 0})).Unit();
		const float Late = Smooth(0, 0.2f, Behind(Joint, Toe));
		float Needed = 0;
		const float Bends = Far - 0.6f * SoftEnd; // the knee stays a little bent as long as the heel can do it
		if ((Joint - Target).Length() > Bends && Feet[Side].bLocked && Late > 0)
		{
			float Low = 0;
			Needed = 0.95f * Late;
			for (int N = 0; N < 8; ++N)
			{
				const float Half = (Low + Needed) / 2;
				((Joint - Toe - Quat::Round(Across, Half) * (Target - Toe)).Length() > Bends ? Low : Needed) = Half;
			}
		}
		float& HeelUp = Feet[Side].HeelUp;
		HeelUp = std::min(std::max(Needed, HeelUp * std::exp(-Time * 12)), HeelUp + Time * 8);
		if (HeelUp > 0.001f)
		{
			const Quat Raise = Quat::Round(Across, HeelUp);
			Target = Toe + Raise * (Target - Toe);
			Sole = Raise * Sole;
		}
		if (const Vec Way_ = Target - Joint; Feet[Side].bLocked && Way_.Length() > Far)
		{
			Target = Joint + Way_.Unit() * Far;
			FootState& F = Feet[Side];
			if (Way_.Length() > Far + 0.0002f)
			{
				// It is not dragged over the ground: it leaves it.
				const Vec By = Here.R * (Way_.Unit() * Far - Way_);
				F.bLocked = false;
				F.bLetGo = true;
				F.At += Vec{By.X, 0, By.Z};
				F.Shift += Vec{By.X, 0, By.Z};
			}
		}
		// A knee snaps when the leg goes straight at once. In the air the last centimetres are only approached.
		float& Soft = Feet[Side].Soft;
		Soft = Feet[Side].bLocked ? 0 : Mix(Soft, SoftEnd, Ease(25, Time));
		if (const float Off = (Target - Joint).Length(), Over = Off - (Far - Soft); Soft > 0.001f && Over > 0)
		{
			Target = Joint + (Target - Joint) * ((Far - Soft * std::exp(-Over / Soft)) / Off);
		}
		// First the knee's angle, then the whole leg towards the ankle. The knee keeps its own direction.
		const Vec Knee = Now[L[Calf]].P, Ankle = Now[L[Foot]].P, Ahead = Now[M.KeyBone[Pelvis]].R * (M.Rest[M.KeyBone[Pelvis]].R.Back() * Vec{0, 0, 1});
		Vec Hinge = (Knee - Joint).Cross(Ankle - Knee);
		float Bent = std::atan2(Hinge.Length(), (Knee - Joint).Dot(Ankle - Knee));
		if (Hinge.Dot(Now[L[Thigh]].R * (M.Rest[L[Thigh]].R.Back() * Vec{1, 0, 0})) < 0) { Hinge = -Hinge; Bent = -Bent; } // a blend may stretch it too far
		// A leg that is almost straight has no clear direction: then the knee looks ahead.
		Hinge = (Ahead.Cross(Ankle - Joint).Unit().To(Hinge.Length() > 0.001f ? Hinge.Unit() : Vec{}, Smooth(0.005f, 0.05f, Hinge.Length()))).Unit();
		const float Span = Clamp((Target - Joint).Length(), std::abs(Long - Lower) + 0.05f, Far);
		const float Want = Pi - std::acos(Clamp((Long * Long + Lower * Lower - Span * Span) / (2 * Long * Lower), -1, 1));
		const Quat Fold = Quat::Round(Hinge, Want - Bent);
		const Quat Swing = Quat::Between((Knee + Fold * (Ankle - Knee) - Joint).Unit(), (Target - Joint).Unit());
		Now[L[Thigh]].R = (Swing * Now[L[Thigh]].R).Unit();
		Now[L[Calf]] = {(Swing * Fold * Now[L[Calf]].R).Unit(), Joint + Swing * (Knee - Joint)};
		Now[L[Foot]] = {Sole.Unit(), Now[L[Calf]] * M.Bones[L[Foot]].Rest.P};
		Now[L[Ball]] = {(Into.R * To.Toe).Unit(), Now[L[Foot]] * M.Bones[L[Ball]].Rest.P};
	}

	/// How far a foot is behind its hip along the way, in metres.
	float PersonPose::Behind(Vec Joint, Vec Sole) const
	{
		return Mode.bMoving ? (Joint - Sole).Dot(Here.R.Back() * Going.Unit()) : 0;
	}

	// ---- hands

	/// The arms swing wider than in the clips, a runner's elbows open a little, and who crouches has the hands before the knees.
	void PersonPose::SwingArms()
	{
		if (Loose + Hang < 0.004f) { return; }
		for (int Side = 0; Side < 2; ++Side)
		{
			const auto& A = M.Arm[Side];
			// The left arm is ahead when the right foot lands. Ahead is a turn back round the axis to the left.
			const float Ahead = -std::cos(2 * Pi * Phase) * (Side == 0 ? 1.f : -1.f);
			const Quat Swing = Quat::Round({1, 0, 0}, -Loose * (Ahead * Mix(0.10f, 0.20f, Hurry) + 0.10f * Hurry) - 0.42f * Hang);
			const Quat Open = Quat::Round({1, 0, 0}, -0.25f * Hang + Loose * Hurry * (0.20f - 0.10f * Ahead));
			const Vec Joint = Now[A[UpperArm]].P, Elbow = Now[A[LowerArm]].P, Moved = Joint + Swing * (Elbow - Joint);
			for (const int B : M.OnArm[Side])
			{
				if (B == A[UpperArm]) { Now[B].R = (Swing * Now[B].R).Unit(); continue; }
				const Quat Both = Open * Swing;
				Now[B] = {(Both * Now[B].R).Unit(), Moved + Both * (Now[B].P - Elbow)};
			}
		}
	}

	/// Shoulder and elbow so that the wrist is there, or as near as the arm reaches. The hand keeps its turn.
	void PersonPose::BendArm(int Side, Vec To)
	{
		const auto& A = M.Arm[Side];
		const Vec Joint = Now[A[UpperArm]].P, Elbow = Now[A[LowerArm]].P, Hand = Now[A[Wrist]].P;
		const float Long = M.Bones[A[LowerArm]].Rest.P.Length(), Lower = M.Bones[A[Wrist]].Rest.P.Length();
		const Vec Off = To - Joint;
		const float Span = Clamp(Off.Length(), std::abs(Long - Lower) + 0.05f, (Long + Lower) * 0.995f);
		Vec Hinge = (Elbow - Joint).Cross(Hand - Elbow);
		const float Bent = std::atan2(Hinge.Length(), (Elbow - Joint).Dot(Hand - Elbow));
		if (Hinge.Length() < 0.004f) { Hinge = (Elbow - Joint).Cross({0, 0.3f, 1}); } // straight: elbows bend forwards
		const float Want = Pi - std::acos(Clamp((Long * Long + Lower * Lower - Span * Span) / (2 * Long * Lower), -1, 1));
		const Quat Fold = Quat::Round(Hinge.Unit(), Want - Bent);
		const Quat Swing = Quat::Between((Elbow + Fold * (Hand - Elbow) - Joint).Unit(), Off.Unit());
		const Quat Kept = Now[A[Wrist]].R;
		Now[A[UpperArm]].R = (Swing * Now[A[UpperArm]].R).Unit();
		Now[A[LowerArm]] = {(Swing * Fold * Now[A[LowerArm]].R).Unit(), Joint + Swing * (Elbow - Joint)};
		Now[A[Wrist]] = {Kept, Now[A[LowerArm]] * M.Bones[A[Wrist]].Rest.P};
		for (const int B : M.OnArm[Side])
		{
			if (B != A[UpperArm] && B != A[LowerArm] && B != A[Wrist]) { Now[B] = Now[M.Bones[B].Parent] * Place{Pose[B], M.Bones[B].Rest.P}; }
		}
	}

	/// Both hands go together from where the clip has them to the nearest side of the thing somebody works at.
	void PersonPose::ReachOut(float Time)
	{
		Vec To;
		if (W.bHasThing && Mode.What == Does::Working && !Mode.bMoving)
		{
			const Vec Hands = M.HandsAt[Moves::ClipOf(Mode.What)];
			const double Middle[3] = {W.X, W.Y + Hands.Y, W.Z};
			double Near[3];
			for (int I = 0; I < 3; ++I) { Near[I] = std::min(std::max(Middle[I], W.Low[I]), W.High[I]); }
			const Vec Off = Here.R.Back() * Vec{float(Near[0] - W.X), float(Near[1] - W.Y), float(Near[2] - W.Z)};
			const float Away = Off.Flat();
			// Behind the back, too far, or somebody who stands in the middle of it: the clip as it is.
			if (Away > 0.2f && Away < 1.3f && Off.Z > 0.3f * Away) { To = (Off - Vec{Off.X, 0, Off.Z}.Unit() * 0.10f - Hands).AtMost(0.45f); }
		}
		Lead.Go(To, 9, Time);
		if (!bStarted) { Lead = {To, {}}; }
		if (Lead.At.Length() < 0.002f) { return; }
		for (int Side = 0; Side < 2; ++Side) { BendArm(Side, Now[M.Arm[Side][Wrist]].P + Lead.At); }
	}

	/// The gesture that this body can show now. Whoever rides, carries or walks keeps to what is left free.
	Shows PersonPose::Showing() const
	{
		const Shows G = W.Gesture;
		if (G < Shows::Waves || G >= Shows::End || Mode.bFlying || Mode.bSwims || Mode.bClimbs || Mode.bRows || W.Fight.bHeld || Mode.What != Does::Nothing) { return Shows::Nothing; }
		if (G == Shows::Nods || G == Shows::ShakesHead) { return G; }
		const bool bOneHand = G == Shows::Waves || G == Shows::Beckons || G == Shows::Points;
		if (Mode.bCarries || (Mode.bRides && !bOneHand)) { return Shows::Nothing; }
		return Mode.bMoving && (G == Shows::Bows || G == Shows::Dances) ? Shows::Nothing : G;
	}

	/// What a gesture does to the trunk and the head.
	void PersonPose::Gestured(float Time)
	{
		const Shows G = Showing();
		const float For = float(W.GestureFor);
		Bowed.Go(G == Shows::Bows && For < 1.5f ? 1.f : 0.f, 6, Time);
		Danced.Go(G == Shows::Dances ? 1.f : 0.f, 6, Time);
		Shaken.Go(G == Shows::ShakesHead && For < 1.5f ? 1.f : 0.f, 9, Time);
		if (Bowed.At > 0.001f)
		{
			const auto Over = [&](float Much) { return Quat::Round({1, 0, 0}, Bowed.At * Much); };
			Extra[Pelvis] = Over(0.32f) * Extra[Pelvis];
			Extra[Spine1] = Over(0.26f) * Extra[Spine1];
			Extra[Spine3] = Over(0.16f) * Extra[Spine3];
			Extra[Neck] = Over(0.22f) * Extra[Neck];
			Extra[Head] = Over(0.20f) * Extra[Head];
		}
		if (Danced.At > 0.001f)
		{
			const float Swing = Danced.At * std::sin(For * DanceBeat * Pi);
			Extra[Pelvis] = Yawed(Swing * 0.16f) * Tilt({Swing * 0.08f, 0, 0}) * Extra[Pelvis];
			Extra[Spine1] = Tilt({Swing * -0.12f, 0, 0}) * Extra[Spine1];
			Extra[Spine3] = Yawed(Swing * -0.26f) * Extra[Spine3];
			Extra[Head] = Tilt({Swing * 0.10f, 0, 0}) * Extra[Head];
		}
		if (std::abs(Shaken.At) > 0.001f)
		{
			const float Turn = Shaken.At * 0.38f * std::sin(For * 9);
			Extra[Neck] = Yawed(Turn * 0.4f) * Extra[Neck];
			Extra[Head] = Yawed(Turn * 0.6f) * Extra[Head];
		}
	}

	/// Where a gesture has a hand, and what goes on top of it too fast to be followed. False: the hand is free.
	bool PersonPose::HandShows(Shows What, int Side, Vec& To, Vec& Beat) const
	{
		const float Out = Side ? -1.f : 1.f, For = float(W.GestureFor);
		const bool bRight = Side == 1;
		Beat = {};
		switch (What)
		{
			case Shows::Waves:
				To = {Out * 0.36f, 1.60f, 0.22f};
				return bRight && For < 2.2f;
			case Shows::Beckons:
			{
				const float Pulls = std::sin(For * 7);
				To = {Out * 0.20f, 1.24f, 0.40f};
				Beat = {0, 0.07f * Pulls, -0.08f * Pulls};
				return bRight && For < 2.2f;
			}
			case Shows::Cheers:
				To = {Out * 0.30f, 1.84f, 0.10f};
				Beat = {0, 0.05f * std::sin(For * 11), 0};
				return For < 3;
			case Shows::Claps:
				// The hands meet four times a second, as the sound of it in crates/sound/data/sounds.json does.
				To = {Out * 0.05f, 1.24f, 0.36f};
				Beat = {Out * 0.10f * std::abs(std::sin((For - 0.35f) * 4 * Pi)), 0, 0};
				return For < 3;
			case Shows::Bows:
			{
				const Place& Chest = Now[M.KeyBone[Spine2]];
				To = Chest.P + (Chest.R * M.Rest[M.KeyBone[Spine2]].R.Back()) * Vec{Out * -0.02f, -0.02f, 0.21f};
				return bRight && For < 1.5f;
			}
			case Shows::Dances:
			{
				// One hand high, the other at the hip; after four beats the other way round.
				const bool bHigh = (int(For * DanceBeat / 4) % 2 == 0) == bRight;
				To = bHigh ? Vec{Out * 0.26f, 1.80f, 0.10f} : Vec{Out * 0.27f, 1.02f, 0.06f};
				Beat = bHigh ? Vec{0.05f * std::sin(For * DanceBeat * 2 * Pi), 0, 0} : Vec{};
				return true;
			}
			case Shows::Points:
			{
				const float Up_ = Clamp(W.LookUp, -0.9f, 1.1f);
				To = Vec{Out * 0.16f, 1.40f, 0} + Vec{0, std::sin(Up_), std::cos(Up_)} * 0.52f;
				return bRight && For < 2.2f;
			}
			default: return false;
		}
	}

	/// Who speaks shows it with the hands, and who sees somebody come waves to them, once in a while.
	void PersonPose::Gesture(float Time)
	{
		const bool bFree = !Mode.bFlying && !Mode.bSwims && !Mode.bRides && !Mode.bClimbs && !Mode.bCarries && Mode.What == Does::Nothing && !W.Fight.bHeld;
		const Shows G = Showing();
		Waves += Time;
		if (G == Shows::Nothing && !W.bMeets && !W.Talks && Raised[0] + Raised[1] < 0.004f && Nods < 0.001f)
		{
			Met = Clock;
			return;
		}
		constexpr float Long = 2.2f;
		// The head has found them already.
		if (bFree && W.bMeets && Waves > 45 && std::abs(Gaze.At) < 1.0f && Clock - Met > 0.7f) { Waves = Bits % 3 ? 0.f : 20.f; }
		if (!W.bMeets) { Met = Clock; }
		if (G != Shows::Nothing) { Waves = G == Shows::Waves ? float(W.GestureFor) : 60; }
		const bool bWaves = (bFree || G == Shows::Waves) && Waves < Long;
		const bool bSpeaks = bFree && G == Shows::Nothing && W.Talks == 2 && !Mode.bMoving;
		for (int Side = 0; Side < 2; ++Side)
		{
			const float Out = Side ? -1.f : 1.f; // x is to the left
			const Vec Clip = Now[M.Arm[Side][Wrist]].P;
			Vec To = Clip, Beat;
			const bool bShows = HandShows(G, Side, To, Beat);
			const bool bUp = (bWaves && Side == 1) || bSpeaks || bShows;
			// One that is cut short ends without a jerk.
			Beats[Side] = bShows ? Beat : Beats[Side] * std::exp(-14 * Time);
			if (bWaves && Side == 1) { To = {Out * 0.36f, 1.60f, 0.22f}; }
			else if (bSpeaks)
			{
				const uint32_t Seed = Bits + 5 + 3 * uint32_t(Side);
				const float T = Clock * 1.5f;
				To = {Out * (0.24f + 0.07f * Wander(Seed, T)), 1.13f + 0.11f * Wander(Seed + 1, T), 0.34f + 0.07f * Wander(Seed + 2, T)};
			}
			Raised[Side] += ((bUp ? 1.f : 0.f) - Raised[Side]) * Ease(bUp ? 7.f : 5.f, Time);
			if (Raised[Side] < 0.004f)
			{
				Told[Side] = {Clip, {}};
				continue;
			}
			if (bUp) { Told[Side].Go(To, 12, Time); }
			const auto& A = M.Arm[Side];
			const Quat Bent = Now[A[LowerArm]].R.Back() * Now[A[Wrist]].R;
			const float There = Side ? Waving : 0.f, Swings = There * There * std::sin(Waves * 10);
			BendArm(Side, Clip.To(Told[Side].At, Raised[Side]) + Vec{0.055f * Swings, 0, 0} + Beats[Side] * Raised[Side]);
			// The hand goes on as the arm points.
			const Vec Along = (Now[A[Wrist]].P - Now[A[LowerArm]].P).Unit();
			Now[A[Wrist]].R = (Quat::Round(Along, Out * Raised[Side] * -0.6f * (1 - There)) * Now[A[LowerArm]].R * Bent).Unit();
			if (Side == 1)
			{
				// Who waves shows the palm and turns the fingers up.
				Waving += ((bWaves ? 1.f : 0.f) - Waving) * Ease(9, Time);
				const Vec Tip = M.Grip.R * Vec{0, 1, 0}, Inner = M.Grip.R * Vec{0, 0, 1};
				const Vec Points = Vec{0.28f * Swings - 0.08f, 1, -0.05f}.Unit(), Shows = Vec{0, 0, 1}.Beside(Points).Unit();
				const Quat Open = Quat::Of(Points, Shows, Points.Cross(Shows)) * Quat::Of(Tip, Inner, Tip.Cross(Inner)).Back();
				Now[A[Wrist]].R = Now[A[Wrist]].R.To(Open.Unit(), There);
			}
			for (const int B : M.OnArm[Side])
			{
				if (B != A[UpperArm] && B != A[LowerArm] && B != A[Wrist]) { Now[B] = Now[M.Bones[B].Parent] * Place{Pose[B], M.Bones[B].Rest.P}; }
			}
		}
		// Who listens nods now and then.
		const bool bNods = G == Shows::Nods ? W.GestureFor < 1.6 : bFree && W.Talks == 1 && Wander(Bits + 12, Clock / 2.1f) > 0.25f;
		Nods += ((bNods ? 1.f : 0.f) - Nods) * Ease(5, Time);
	}

	/// One hand closed round a grip at a place, the thumb's end towards `Along`, the fingers pointing on and a bit down.
	void PersonPose::HoldHand(int Side, Vec At, Vec Along)
	{
		const auto& A = M.Arm[Side];
		// The grip of the right hand beside its bone; the left one is its mirror image.
		const Place Grip = M.GripOf(Side);
		const Vec X = Grip.R * Vec{1, 0, 0}, Y = Grip.R * Vec{0, 1, 0}, Off = Grip.P;
		const Vec Ahead = Vec{0, -0.45f, 0.9f}.Beside(Along);
		const Vec Fingers = (Ahead.Length() > 0.1f ? Ahead : Vec{0, -0.9f, -0.45f}.Beside(Along)).Unit();
		const Quat Turn = (Quat::Of(Along, Fingers, Along.Cross(Fingers)) * Quat::Of(X, Y, X.Cross(Y)).Back()).Unit();
		Now[A[Wrist]].R = Turn;
		BendArm(Side, At - Turn * Off);
		Now[A[Wrist]].R = Turn;
		for (const int B : M.OnArm[Side])
		{
			if (B != A[UpperArm] && B != A[LowerArm] && B != A[Wrist]) { Now[B] = Now[M.Bones[B].Parent] * Place{Pose[B], M.Bones[B].Rest.P}; }
		}
	}

	/// Closed fingers, as on the hammer.
	void PersonPose::CloseHand(int Side)
	{
		Vec Unused;
		M.At(M.Clips[Build], 0, Upper, Unused);
		// Only the right hand holds the hammer there. The left one is its mirror image, bone by bone.
		const auto& A = M.Arm[Side];
		for (size_t I = 0; I < M.OnArm[Side].size(); ++I)
		{
			const int B = M.OnArm[Side][I];
			if (B == A[UpperArm] || B == A[LowerArm] || B == A[Wrist]) { continue; }
			const Quat Is = Upper[M.OnArm[1][I]];
			Pose[B] = Side == 1 ? Is : Quat{Is.X, -Is.Y, -Is.Z, Is.W};
		}
	}

	/// A hand without anything in it goes on as the arm points: the palm down, or rolled by so much to the other hand, and the
	/// fingers so far on their way to a fist: 0 stretched out, 0.3 as they hang.
	void PersonPose::LooseHand(int Side, Vec At, float Roll, float Curls)
	{
		const auto& A = M.Arm[Side];
		const Quat Bent = M.Rest[A[LowerArm]].R.Back() * M.Rest[A[Wrist]].R;
		BendArm(Side, At);
		const Vec Ahead = (Now[A[Wrist]].P - Now[A[LowerArm]].P).Unit();
		Now[A[Wrist]].R = (Quat::Round(Ahead, Side == 0 ? Roll : -Roll) * Now[A[LowerArm]].R * Bent).Unit();
		std::vector<Quat> Flat;
		for (const int B : M.OnArm[Side]) { Flat.push_back(Pose[B]); }
		CloseHand(Side);
		for (size_t I = 0; I < Flat.size(); ++I)
		{
			const int B = M.OnArm[Side][I];
			Pose[B] = Curls < 0.3f ? M.Bones[B].Rest.R.To(Flat[I], Curls / 0.3f) : Flat[I].To(Pose[B], (Curls - 0.3f) / 0.7f);
			if (B != A[UpperArm] && B != A[LowerArm] && B != A[Wrist]) { Now[B] = Now[M.Bones[B].Parent] * Place{Pose[B], M.Bones[B].Rest.P}; }
		}
	}

	void Ready::Go(float Time, bool bFree, float Speed, float Rising, bool bOnGround, bool bSwimming, uint32_t Wants)
	{
		// The hand goes down with the old thing and comes back with the new one.
		Lowers = Clamp(Lowers + (Holds != Wants ? 6.f : -6.f) * Time, 0, 1);
		if (Lowers >= 1 || Much <= 0) { Holds = Wants; }
		const auto Nears = [Time](float& Is, float To, float Rate) { Is += (To - Is) * (1 - std::exp(-Rate * Time)); };
		Much = Clamp(Much + (bFree ? 5.f : -6.f) * Time, 0, 1);
		// As long as a full sway of the head (crates/hands/src/eyes.rs), so that both go together.
		if (!bSwimming) { Steps = Part(Steps + Speed * Time / 3.1f); }
		const bool bWalks = bOnGround && !bSwimming;
		const float Hurry = Clamp((Speed - 5) / 2, 0, 1);
		Nears(Runs, bWalks ? Hurry : 0, 7);
		Nears(Walks, bWalks ? Clamp(Speed / 4, 0, 1) * (1 - Hurry) : 0, 8);
		Nears(Swims, bSwimming ? 1.f : 0.f, 6);
		Nears(Ahead, Clamp((Speed - 0.4f) / 0.8f, 0, 1), 4);
		// The strokes others see (Swum).
		Stroke = Part(Stroke + Time * Mix(0.5f, Clamp(0.32f + 0.17f * Speed, 0.5f, 0.85f), Ahead));

		// Loose arms: they stay behind a jump, float in a fall and give way on landing.
		const bool bFalls = !bOnGround && !bSwimming;
		if (!bFalls && Fell < -1.5f) { Sinking += 0.11f * std::min(8.f, -Fell); }
		Fell = bFalls ? Rising : 0;
		const float Target = bFalls ? Clamp(0.010f * Rising, -0.035f, 0.035f) : 0;
		for (float Left = std::min(Time, 0.25f); Left > 0; Left -= 1 / 120.f)
		{
			const float Bit = std::min(Left, 1 / 120.f);
			Sinking += (196 * (Target - Sinks) - 20 * Sinking) * Bit;
			Sinks += Sinking * Bit;
		}
	}

	/// The own hands hang low and swing with the steps, hold a tool up and pull through the water.
	void PersonPose::Wait()
	{
		const Ready& O = W.Own;
		if (O.Much <= 0) { return; }
		const float Comes = Smooth(0, 1, O.Much);
		const Vec Eyes = Now[M.KeyBone[Head]].P + EyesAt;
		const float Round = Whole * O.Steps, Turns = Whole * O.Stroke;
		for (int Side = 0; Side < 2; ++Side)
		{
			const float Out = Side == 0 ? 1.f : -1.f;
			const auto Mine = [Out](Vec V) { return Vec{Out * V.X, V.Y, V.Z}; };
			std::vector<Place> Was;
			for (const int B : M.OnArm[Side]) { Was.push_back(Now[B]); }

			// The left hand is ahead when the right foot lands.
			const float Ahead = -std::cos(Round) * Out;
			const float Breath = 0.004f * std::sin(Clock * 1.7f + float(Side));
			// Loose arms: pendulums while walking; in a run the elbows bend and the fists come up before the chest.
			const float Fore = std::max(Ahead, 0.f);
			Vec Hangs{0.235f, -0.215f, 0.40f};
			Hangs += Vec{-0.045f * Fore, 0.020f + 0.060f * Ahead, 0.100f * Ahead} * O.Walks;
			Hangs += Vec{-0.035f - 0.055f * Fore, 0.035f + 0.075f * Ahead, -0.020f + 0.115f * Ahead} * O.Runs;
			Hangs.Y += Breath - 0.012f * (O.Walks + O.Runs) * std::cos(2 * Round) - 1.6f * O.Sinks;
			// The hand with a tool holds it up and swings less.
			const Vec Up_{0.205f - 0.03f * O.Runs + 0.008f * O.Walks * std::sin(Round),
				-0.170f + 0.02f * O.Runs - 0.010f * (O.Walks + O.Runs) * std::cos(2 * Round) + Breath + 0.030f * O.Runs * Ahead - O.Sinks,
				0.44f - 0.02f * O.Runs + 0.012f * O.Walks * Ahead + 0.060f * O.Runs * Ahead};
			const bool bHas = Side == 1 && O.Holds != 0;
			const Vec Waits = (bHas ? Up_ : Hangs) + Vec{0.02f, -0.26f, -0.08f} * (Side == 1 ? Smooth(0, 1, O.Lowers) : 0);
			const Vec Pulls{0.21f - 0.13f * std::cos(Turns - 0.5f), -0.135f - 0.045f * std::sin(Turns), 0.45f + 0.11f * std::cos(Turns)};
			const Vec Sculls{0.22f + 0.06f * std::sin(Turns), -0.165f + 0.015f * std::cos(Turns), 0.42f};
			const Vec At = Eyes + Mine(Waits).To(Mine(Sculls.To(Pulls, O.Ahead)), O.Swims);
			const float Dry = 1 - O.Swims;
			LooseHand(Side, At, Inwards * Dry, 0.6f * Dry + 0.25f * Dry * O.Runs);
			if (const float Holds = bHas ? 1 - Smooth(0.2f, 0.8f, O.Swims) : 0; Holds > 0)
			{
				std::vector<Place> Open;
				for (const int B : M.OnArm[Side]) { Open.push_back(Now[B]); }
				CloseHand(Side);
				HoldHand(Side, At, Vec{0.16f, 0.66f, 0.72f - 0.20f * O.Runs * Ahead}.Unit());
				size_t N = 0;
				for (const int B : M.OnArm[Side])
				{
					Now[B] = {Open[N].R.To(Now[B].R, Holds), Open[N].P.To(Now[B].P, Holds)};
					++N;
				}
			}
			size_t I = 0;
			for (const int B : M.OnArm[Side])
			{
				Now[B] = {Was[I].R.To(Now[B].R, Comes), Was[I].P.To(Now[B].P, Comes)};
				++I;
			}
		}
	}

	namespace
	{
		/// Where a hand is at a time: beside the eyes, for the right hand. A tool points to `Along`; of an empty hand `Along.X`
		/// says how far the palm has turned down, and `Curls` how far it is a fist.
		struct Stop { float When; Vec At, Along; float Curls = 0.9f; bool bHits = false; };

		/// Through all of them in one flowing line, still at both ends. What hits stops dead there.
		Stop Between(const Stop* Stops, float T)
		{
			int I = 0;
			while (T > Stops[I + 1].When && Stops[I + 2].When > Stops[I + 1].When) { ++I; }
			const Stop &A = Stops[I], &B = Stops[I + 1];
			const float Long = B.When - A.When, U = Clamp((T - A.When) / Long, 0, 1), UU = U * U, UUU = UU * U;
			const auto Flows = [&](auto Stop::*What)
			{
				using Kind = std::decay_t<decltype(A.*What)>;
				const auto Leaves = [&](int N) { return N == 0 || Stops[N].bHits ? Kind{} : (Stops[N + 1].*What - Stops[N - 1].*What) * (1 / (Stops[N + 1].When - Stops[N - 1].When)); };
				const Kind Comes = B.bHits ? (B.*What - A.*What) * (1.6f / Long) : Stops[I + 2].When > B.When ? Leaves(I + 1) : Kind{};
				return A.*What * (2 * UUU - 3 * UU + 1) + Leaves(I) * (Long * (UUU - 2 * UU + U)) + B.*What * (3 * UU - 2 * UUU) + Comes * (Long * (UUU - UU));
			};
			return {T, Flows(&Stop::At), Flows(&Stop::Along), Flows(&Stop::Curls)};
		}
	}

	/// What the own hands do for the own eyes. The movements that others see happen at the belt, behind the knees or over the
	/// shoulder, where nobody sees their own hands; these happen before the eyes and take the same time.
	void PersonPose::WorkSeen(float Time)
	{
		if (!W.bOwn) { return; }
		// The blow of an axe or a pick lands where the clip has it, for the chips and the sound.
		static constexpr Stop Chops[] = {{0.00f, {-0.09f, -0.17f, 0.43f}, {-0.20f, 0.74f, 0.64f}}, {0.34f, {-0.24f, -0.06f, 0.37f}, {-0.72f, 0.68f, -0.12f}},
			{0.55f, {-0.17f, -0.03f, 0.47f}, {-0.42f, 0.70f, 0.58f}}, {0.66f, {-0.03f, -0.10f, 0.54f}, {0.34f, 0.24f, 0.91f}, 0.9f, true},
			{0.84f, {-0.03f, -0.105f, 0.535f}, {0.34f, 0.22f, 0.91f}, 0.9f, true}, {1.10f, {-0.08f, -0.18f, 0.42f}, {0.05f, 0.55f, 0.83f}},
			{1.50f, {-0.09f, -0.17f, 0.43f}, {-0.20f, 0.74f, 0.64f}}, {}};
		static constexpr Stop Mines[] = {{0.00f, {-0.08f, -0.17f, 0.42f}, {-0.05f, 0.74f, 0.67f}}, {0.42f, {-0.12f, 0.00f, 0.36f}, {-0.14f, 0.92f, -0.36f}},
			{0.66f, {-0.09f, 0.02f, 0.47f}, {-0.05f, 0.86f, 0.50f}}, {0.78f, {-0.04f, -0.14f, 0.53f}, {0.10f, 0.10f, 0.99f}, 0.9f, true},
			{0.98f, {-0.04f, -0.145f, 0.525f}, {0.10f, 0.08f, 0.99f}, 0.9f, true}, {1.28f, {-0.07f, -0.19f, 0.41f}, {0.02f, 0.50f, 0.86f}},
			{1.70f, {-0.08f, -0.17f, 0.42f}, {-0.05f, 0.74f, 0.67f}}, {}};
		// One hand after the other goes out open, closes, pulls off and drops it into the bag at the hip.
		static constexpr Stop Picks[] = {{0.00f, {-0.17f, -0.19f, 0.40f}, {0, 1, 0}, 0.3f}, {0.40f, {-0.06f, -0.10f, 0.55f}, {0.3f, 1, 0}, 0.f},
			{0.55f, {-0.05f, -0.105f, 0.56f}, {0.35f, 1, 0}, 0.9f}, {0.85f, {-0.12f, -0.11f, 0.38f}, {-0.1f, 1, 0}, 0.95f},
			{1.20f, {-0.27f, -0.29f, 0.30f}, {0, 1, 0}, 0.8f}, {1.45f, {-0.24f, -0.27f, 0.32f}, {0, 1, 0}, 0.2f}, {1.80f, {-0.17f, -0.19f, 0.40f}, {0, 1, 0}, 0.3f}, {}};
		// Down to the ground, what is there comes up before the eyes, and into the bag.
		static constexpr Stop Stoops[] = {{0.00f, {-0.22f, -0.21f, 0.40f}, {0, 1, 0}, 0.4f}, {0.40f, {-0.05f, -0.15f, 0.54f}, {0.45f, 1, 0}, 0.f},
			{0.56f, {-0.04f, -0.165f, 0.55f}, {0.45f, 1, 0}, 0.8f}, {0.90f, {-0.08f, -0.10f, 0.40f}, {-0.35f, 1, 0}, 0.8f},
			{1.06f, {-0.10f, -0.11f, 0.39f}, {-0.35f, 1, 0}, 0.8f}, {1.34f, {-0.27f, -0.32f, 0.28f}, {0, 1, 0}, 0.8f}, {1.50f, {-0.25f, -0.30f, 0.32f}, {0, 1, 0}, 0.4f}, {}};
		// The left hand holds the piece from below; the right one works on it, presses, wipes and turns it.
		static constexpr Stop Crafts[] = {{0.00f, {-0.06f, -0.08f, 0.43f}, {0.3f, 1, 0}, 0.25f}, {0.24f, {-0.015f, -0.095f, 0.45f}, {0.4f, 1, 0}, 0.45f},
			{0.46f, {-0.065f, -0.08f, 0.43f}, {0.3f, 1, 0}, 0.25f}, {0.70f, {-0.015f, -0.095f, 0.45f}, {0.4f, 1, 0}, 0.45f},
			{1.00f, {-0.08f, -0.06f, 0.42f}, {0.2f, 1, 0}, 0.1f}, {1.35f, {-0.065f, -0.11f, 0.45f}, {-0.2f, 1, 0}, 0.4f},
			{1.70f, {-0.05f, -0.10f, 0.44f}, {0.2f, 1, 0}, 0.45f}, {2.00f, {-0.06f, -0.08f, 0.43f}, {0.3f, 1, 0}, 0.25f}, {}};
		// The spade goes in at the same part of its round as in the clip, is levered back and throws what it took to the side.
		static constexpr Stop Digs[] = {{0.00f, {-0.06f, -0.16f, 0.40f}, {0.00f, -0.40f, 0.92f}}, {0.40f, {-0.06f, -0.08f, 0.36f}, {0.00f, -0.30f, 0.95f}},
			{0.75f, {-0.04f, -0.26f, 0.48f}, {0.05f, -0.80f, 0.60f}, 0.9f, true}, {1.10f, {-0.05f, -0.22f, 0.36f}, {0.05f, -0.60f, 0.80f}},
			{1.45f, {-0.08f, -0.14f, 0.42f}, {-0.10f, -0.15f, 0.98f}}, {1.70f, {-0.18f, -0.15f, 0.40f}, {-0.70f, 0.00f, 0.71f}},
			{2.00f, {-0.06f, -0.16f, 0.40f}, {0.00f, -0.40f, 0.92f}}, {}};
		// The right hand draws the sickle low from the right to the left; the left one holds the stalks and lays them aside.
		static constexpr Stop Reaps[] = {{0.00f, {-0.28f, -0.24f, 0.38f}, {0.20f, -0.10f, 0.97f}}, {0.50f, {-0.14f, -0.28f, 0.52f}, {0.55f, -0.20f, 0.81f}, 0.9f, true},
			{0.75f, {0.00f, -0.27f, 0.45f}, {0.80f, -0.10f, 0.59f}}, {1.15f, {-0.14f, -0.20f, 0.40f}, {0.30f, 0.00f, 0.95f}},
			{1.60f, {-0.28f, -0.24f, 0.38f}, {0.20f, -0.10f, 0.97f}}, {}};
		static constexpr Stop Holds_[] = {{0.00f, {-0.10f, -0.27f, 0.50f}, {0, 1, 0}, 0.2f}, {0.35f, {-0.10f, -0.29f, 0.52f}, {0, 1, 0}, 0.95f},
			{0.80f, {-0.12f, -0.24f, 0.46f}, {0, 1, 0}, 0.95f}, {1.15f, {-0.30f, -0.26f, 0.38f}, {0, 1, 0}, 0.4f}, {1.60f, {-0.10f, -0.27f, 0.50f}, {0, 1, 0}, 0.2f}, {}};
		const Does Is = W.Fight.bHeld || Mode.bRides || Mode.bSwims || Mode.bCarries || !SeenAtWork(W.What) ? Does::Nothing : W.What;
		const Vec Eyes = Now[M.KeyBone[Head]].P + EyesAt;
		const auto Keep = [&](std::vector<Place> (&In)[2])
		{
			for (int Side = 0; Side < 2; ++Side)
			{
				In[Side].clear();
				for (const int B : M.OnArm[Side]) { In[Side].push_back({Now[B].R, Now[B].P - Eyes}); }
			}
		};
		if (Is != Seen_ || (Is != Does::Nothing && float(W.For) < SeenFor))
		{
			std::swap(ArmsWere, ArmsAre);
			Seen_ = Is;
			SinceSeen = 0;
		}
		SeenFor = float(W.For);
		SinceSeen += Time;
		if (Is != Does::Nothing)
		{
			const auto Mine = [](int Side, Vec V) { return Vec{Side == 0 ? -V.X : V.X, V.Y, V.Z}; };
			const auto Empty = [&](int Side, const Stop& At) { LooseHand(Side, Eyes + Mine(Side, At.At), Inwards - At.Along.X * Inwards, At.Curls); };
			// Once round in the same time as the clip, however long that is.
			const float Long = Is == Does::Chopping ? 1.5f : Is == Does::Mining ? 1.7f : Is == Does::Gathering ? 1.8f : Is == Does::Reaping ? 1.6f : 2.f;
			const float T = Is == Does::Stooping ? float(W.For) : Long * Part(float(std::fmod(W.For / M.Clips[M.ClipOf(Is)].Seconds(), 1.0)));
			if (Is == Does::Chopping || Is == Does::Mining || Is == Does::Digging)
			{
				const Stop At = Between(Is == Does::Chopping ? Chops : Is == Does::Mining ? Mines : Digs, T);
				const Vec Along = At.Along.Unit();
				for (int Side = 0; Side < 2; ++Side)
				{
					CloseHand(Side);
					HoldHand(Side, Eyes + At.At - Along * (Side == 0 ? 0.17f : 0.f), Along);
				}
			}
			else if (Is == Does::Reaping)
			{
				const Stop At = Between(Reaps, T);
				CloseHand(1);
				HoldHand(1, Eyes + At.At, At.Along.Unit());
				Empty(0, Between(Holds_, T));
			}
			else if (Is == Does::Gathering)
			{
				Empty(1, Between(Picks, T));
				Empty(0, Between(Picks, std::fmod(T + Long / 2, Long)));
			}
			else if (Is == Does::Stooping)
			{
				Empty(1, Between(Stoops, T));
				Empty(0, {0, {-0.21f, -0.21f, 0.39f}, {0, 1, 0}, 0.4f});
			}
			else
			{
				Empty(1, Between(Crafts, T));
				Empty(0, {0, {-0.05f, -0.155f, 0.42f + 0.008f * std::sin(Whole * T)}, {-1.5f, 1, 0}, 0.2f});
			}
		}
		if (constexpr float Over = 0.22f; SinceSeen < Over && ArmsWere[0].size() == M.OnArm[0].size())
		{
			const float Come = Smooth(0, 1, SinceSeen / Over);
			for (int Side = 0; Side < 2; ++Side)
			{
				size_t N = 0;
				for (const int B : M.OnArm[Side])
				{
					const Place& Was = ArmsWere[Side][N++];
					Now[B] = {Was.R.To(Now[B].R, Come), (Was.P + Eyes).To(Now[B].P, Come)};
				}
			}
		}
		Keep(ArmsAre);
	}

	/// A blow at nothing: the tool comes from over the right shoulder down to the left, or the fists strike in turn. Only the
	/// arms do it, whatever the rest is at, and the same for the own eyes and for everybody else.
	void PersonPose::Strike(float Time)
	{
		const float Over = Takes(Does::Swinging), T = float(W.For) / Over;
		const bool bStrikes = W.What == Does::Swinging && T < 1 && !W.Fight.bHeld && !Mode.bRides && !Mode.bClimbs && !Mode.bSwims && !Mode.bCarries;
		if (bStrikes && float(W.For) < Struck)
		{
			// A new one. After a while the right fist begins again.
			bLeftStrikes = !W.bWithTool && Struck < Over + 0.6f && !bLeftStrikes;
			Struck = 0;
		}
		Struck = bStrikes ? float(W.For) : Struck + Time;
		if (!bStrikes) { return; }
		static constexpr Stop Tooled[] = {{0.00f, {-0.22f, -0.20f, 0.38f}, {-0.05f, 0.80f, 0.60f}}, {0.30f, {-0.25f, -0.04f, 0.38f}, {-0.45f, 0.85f, -0.10f}},
			{0.42f, {-0.18f, -0.04f, 0.50f}, {-0.15f, 0.72f, 0.68f}}, {0.53f, {-0.05f, -0.12f, 0.56f}, {0.25f, 0.15f, 0.95f}},
			{0.66f, {0.03f, -0.19f, 0.50f}, {0.55f, -0.20f, 0.80f}}, {1.00f, {-0.10f, -0.22f, 0.42f}, {0.15f, 0.40f, 0.90f}}, {}};
		static constexpr Stop Fist[] = {{0.00f, {-0.22f, -0.20f, 0.38f}, {0, 1, 0}}, {0.22f, {-0.23f, -0.15f, 0.27f}, {0.1f, 1, 0}},
			{0.44f, {-0.035f, -0.085f, 0.60f}, {0.35f, 1, 0}}, {0.54f, {-0.03f, -0.095f, 0.59f}, {0.35f, 1, 0}},
			{1.00f, {-0.20f, -0.19f, 0.36f}, {0, 1, 0}}, {}};
		const Stop Now_ = Between(W.bWithTool ? Tooled : Fist, T);
		const float Much = Smooth(0, 0.16f, T) * (1 - Smooth(0.68f, 1, T));
		const Vec Eyes = Now[M.KeyBone[Head]].P + EyesAt;
		const int Hits = bLeftStrikes ? 0 : 1;
		const auto Leads = [&](int Side, Vec At, Vec Way_)
		{
			std::vector<Place> Was;
			for (const int B : M.OnArm[Side]) { Was.push_back(Now[B]); }
			if (W.bWithTool && Side == Hits)
			{
				CloseHand(Side);
				HoldHand(Side, At, Way_.Unit());
			}
			else { LooseHand(Side, At, Inwards * (1 - std::abs(Way_.X)), 0.9f); }
			size_t N = 0;
			for (const int B : M.OnArm[Side])
			{
				Now[B] = {Was[N].R.To(Now[B].R, Much), Was[N].P.To(Now[B].P, Much)};
				++N;
			}
		};
		const auto Mine = [](int Side, Vec V) { return Vec{Side == 0 ? -V.X : V.X, V.Y, V.Z}; };
		Leads(Hits, Eyes + Mine(Hits, Now_.At), Mine(Hits, Now_.Along));
		// The other arm goes against it: back beside the body from a tool, or a fist up before the chest.
		Leads(1 - Hits, Eyes + Mine(1 - Hits, W.bWithTool ? Vec{-0.20f, -0.23f, 0.40f - 0.10f * Smooth(0.3f, 0.6f, T)} : Vec{-0.16f, -0.165f, 0.38f}), Up);
	}

	/// The hands of somebody who fights go where the rules have the weapon.
	void PersonPose::Wield()
	{
		const Fighting& F = W.Fight;
		if (!F.bHeld) { return; }
		if (F.Hold)
		{
			Grapple();
			return;
		}
		Had = 0;
		if (F.bLies) { return; }
		if (F.Kick == Grips::Shoves)
		{
			// Both open hands from the chest out to where the other one stands.
			const float Out_ = Smooth(0.5f, Grips::Wind, F.Since) * (1 - Smooth(1.1f, 1.8f, F.Since));
			for (int Side = 0; Side < 2; ++Side)
			{
				const Vec At{Side == 0 ? 0.17f : -0.17f, 1.34f, 0.22f + 0.38f * Out_};
				LooseHand(Side, Now[M.Arm[Side][Wrist]].P.To(At, Smooth(0, 0.35f, F.Since)), 0, 0.15f);
			}
			return;
		}
		CloseHand(0);
		CloseHand(1);
		const Vec Way_ = F.Way.Unit();
		if (F.Weapon == 4)
		{
			// Fists: the right where the rules strike from, the left up before the chest.
			HoldHand(1, F.Hand, Way_);
			HoldHand(0, F.Hand + Vec{0.2f, 0.02f, -0.08f}, Way_);
			return;
		}
		if (F.Weapon == 5 || F.Weapon >= 7)
		{
			// A bow and a staff stand upright across the way they point.
			const Vec High = std::abs(Way_.Y) < 0.98f ? Up.Beside(Way_).Unit() : Vec{0, 0, -1}.Beside(Way_).Unit();
			HoldHand(1, F.Hand - High * RightGrip, High);
			// The other hand is at the string and pulls it to the chest, or below on the staff.
			if (F.Weapon == 5)
			{
				Vec At = F.Hand - Way_ * (StringAt + Pull * Smooth(0, 1, F.Drawn));
				if (F.bLooses)
				{
					// The fingers fly back from the string, go down to the quiver at the hip and bring the next arrow up.
					const Vec Loosed = F.Hand - Way_ * (StringAt + Pull + 0.07f), Quiver{0.24f, 0.98f, -0.08f};
					At = At.To(Loosed, 1 - Smooth(0.12f, 0.3f, F.Since)).To(Quiver, Smooth(0.15f, 0.5f, F.Since) * (1 - Smooth(0.6f, 0.95f, F.Since)));
				}
				HoldHand(0, At, High);
			}
			else { HoldHand(0, F.Hand - High * 0.35f, High); }
			return;
		}
		HoldHand(1, F.Hand - Way_ * RightGrip, Way_);
		if (F.Weapon == 6)
		{
			// The shield hangs beside the body, and comes before it to guard.
			HoldHand(0, F.bGuards ? Vec{0.06f, 1.26f, 0.46f} : Vec{0.30f, 1.06f, 0.24f}, Up);
			return;
		}
		if (F.Weapon != 3) { HoldHand(0, F.Hand - Way_ * LeftGrip, Way_); }
	}

	void PersonPose::Grapple()
	{
		const Fighting& F = W.Fight;
		// In the space of the body: x to the left, y up, z ahead, where the other one stands 0.48 m away, pinned 0.24 m.
		// Of somebody who lies on the back, ahead is up from the ground. The left hand first.
		Vec At[2];
		float Curls = 0.75f;
		switch (F.Hold)
		{
		case Grips::KnockedDown: At[0] = {0.42f, 1.02f, 0.06f}; At[1] = {-0.46f, 0.92f, 0.02f}; Curls = 0.2f; break;
		case Grips::CoversUp: At[0] = {0.07f, 1.58f, 0.24f}; At[1] = {-0.07f, 1.52f, 0.28f}; Curls = 0.9f; break;
		case Grips::RollsAway: At[0] = {0.06f, 1.18f, 0.2f}; At[1] = {-0.06f, 1.1f, 0.2f}; Curls = 0.6f; break;
		case Grips::Rises:
		{
			// One hand pushes off the ground, then both come before the chest.
			const float Up_ = Smooth(0.3f, 1.f, F.Since / Grips::Rise);
			At[0] = Vec{0.2f, 1.1f, 0.28f};
			At[1] = Vec{-0.34f, 0.35f, 0.24f}.To(Vec{-0.2f, 1.1f, 0.28f}, Up_);
			Curls = 0.4f;
			break;
		}
		case Grips::HasHold: At[0] = {0.17f, 1.38f, 0.4f}; At[1] = {-0.17f, 1.34f, 0.42f}; break;
		case Grips::IsHeld: At[0] = {0.24f, 1.22f, 0.3f}; At[1] = {-0.24f, 1.18f, 0.3f}; break;
		case Grips::Carries: At[0] = {0.17f, 0.98f, 0.4f}; At[1] = {-0.17f, 0.98f, 0.4f}; break;
		case Grips::IsCarried: At[0] = {0.2f, 1.36f, 0.24f}; At[1] = {-0.2f, 1.32f, 0.24f}; break;
		case Grips::Pins: At[0] = {0.14f, 0.62f, 0.34f}; At[1] = {-0.14f, 0.58f, 0.36f}; break;
		default: At[0] = {0.13f, 1.24f, 0.4f}; At[1] = {-0.13f, 1.18f, 0.42f}; break;
		}
		// What is begun: a short move again and again for as long as it is told.
		const float Beat = 0.5f - 0.5f * std::cos(F.Since * Pi * 4.f);
		switch (F.Begins)
		{
		case 1: At[1] = At[1].To({-0.04f, 1.46f, 0.52f}, Beat); Curls = 0.95f; break;  // a punch
		case 2: At[0].Y -= 0.12f * Beat; At[1].Y -= 0.12f * Beat; At[0].Z -= 0.08f * Beat; At[1].Z -= 0.08f * Beat; break; // pulled down onto the knee
		case 3: At[0].Y -= 0.26f * Beat; At[1].Y -= 0.26f * Beat; break;              // down they go
		case 4: At[0].X += 0.22f * Beat; At[1].X -= 0.22f * Beat; break;              // throwing the arms apart
		case 5: At[0].X -= 0.2f * Beat; At[1].X -= 0.2f * Beat; break;                // turning it round
		default: break;
		}
		for (int Side = 0; Side < 2; ++Side)
		{
			const Vec Hand = Now[M.Arm[Side][Wrist]].P;
			Gripped[Side] = Had ? Gripped[Side].To(At[Side], Ease(12, W.Seconds)) : Hand.To(At[Side], 0.35f);
			LooseHand(Side, Gripped[Side], 0, Curls);
		}
		Had = F.Hold;
	}

	/// On a ladder everything follows from the height: a hand or foot stays on its rung, then goes on by two.
	/// So they hold on when somebody stops halfway, and going down is the same backwards.
	void PersonPose::Climb()
	{
		const float High = float(W.Y - W.RungsFrom);
		MoveAll({0, 0, 0.09f}); // close to the ladder, or they would sit in the air
		// Left and right take turns; a hand goes together with the foot of the other side.
		const auto Limb = [&](float Above, int Odd)
		{
			const float Two = 2 * Rung, U = (High + Above) / Two - 0.5f * float(Odd), N = std::floor(U), Way = Clamp((U - N - 0.5f) * 2, 0, 1);
			const float Y = Two * (N + Smooth(0, 1, Way)) + Rung * float(Odd);
			return Vec{0, std::max(Y, Rung) - High, RungsAhead - 0.05f * std::sin(Pi * Way)};
		};
		for (int Side = 0; Side < 2; ++Side)
		{
			const float Out = Side == 0 ? 1.f : -1.f;
			// Fists at the rungs; to the own eyes a little further off and closer together, or they would fill the picture.
			// The fist goes on from the forearm: bending the arm a second time closes and turns it where it is.
			const Vec At = Limb(1.68f, Side) + Vec{Out * (W.bOwn ? 0.13f : 0.17f), -0.06f, W.bOwn ? 0.08f : -0.07f};
			const auto& A = M.Arm[Side];
			CloseHand(Side);
			BendArm(Side, At);
			Now[A[Wrist]].R = (Now[A[LowerArm]].R * M.Rest[A[LowerArm]].R.Back() * M.Rest[A[Wrist]].R).Unit();
			BendArm(Side, At);
			const Place &FlatFoot = M.Rest[M.Leg[Side][Foot]], &FlatBall = M.Rest[M.Leg[Side][Ball]];
			const Vec Sole = Limb(0.36f, 1 - Side) + Vec{Out * 0.11f, FlatBall.P.Y, 0};
			Goal G;
			G.Ball = Here * Sole;
			G.Ankle = Here * (Sole + FlatFoot.P - FlatBall.P);
			G.Foot = Here.R * FlatFoot.R;
			G.Toe = Here.R * FlatBall.R;
			BendLeg(Side, G, W.Seconds);
		}
	}

	/// Where a rider's hand holds the rein, `Out` to the left: low over the withers, where the reins of the model end. The own
	/// eyes would see only the horse there, so the own hands are a little higher and further on.
	Vec PersonPose::ReinAt(float Out, float Seat) const
	{
		return W.bOwn ? Vec{Out * 0.11f, Seat + 0.16f, 0.44f} : Vec{Out * 0.10f, Seat - 0.01f, 0.37f};
	}

	/// Both hands come to the reins, 1 is there.
	void PersonPose::TakeReins(Vec Sat, float Seat, float Much)
	{
		for (int Side = 0; Side < 2; ++Side)
		{
			const float Out = Side == 0 ? 1.f : -1.f;
			std::vector<Place> Was;
			for (const int B : M.OnArm[Side]) { Was.push_back(Now[B]); }
			CloseHand(Side);
			HoldHand(Side, Sat + ReinAt(Out, Seat), Vec{Out * -0.15f, 0.72f, 0.66f}.Unit());
			size_t N = 0;
			for (const int B : M.OnArm[Side])
			{
				Now[B] = {Was[N].R.To(Now[B].R, Much), Was[N].P.To(Now[B].P, Much)};
				++N;
			}
		}
	}

	/// In the saddle: hips at its height, feet hanging to its sides, the reins in both hands.
	void PersonPose::Sit(float Time)
	{
		MoveAll({0, W.Seat - Now[M.KeyBone[Pelvis]].P.Y, 0});
		for (int Side = 0; Side < 2; ++Side)
		{
			const Place &FlatFoot = M.Rest[M.Leg[Side][Foot]], &FlatBall = M.Rest[M.Leg[Side][Ball]];
			Goal G;
			G.Ankle = Here * Vec{Side == 0 ? 0.42f : -0.42f, W.Seat - 0.68f, 0.12f};
			G.Foot = Here.R * FlatFoot.R;
			G.Toe = Here.R * FlatBall.R;
			G.Ball = G.Ankle + Here.R * (FlatBall.P - FlatFoot.P);
			BendLeg(Side, G, W.Seconds);
		}
		Reined += (1 - Reined) * Ease(10, Time);
		TakeReins({}, W.Seat, Reined);
	}

	/// Getting on or off a horse, as long as that takes.
	bool PersonPose::Swings() const
	{
		const bool bGetsOn = Mode.What == Does::Mounting && Mode.bRides && !Mode.bRows;
		const bool bGetsOff = Mode.What == Does::Dismounting && !Mode.bRides && !Mode.bFlying && Saddled > 0;
		return (bGetsOn || bGetsOff) && W.For < Takes(Mode.What);
	}

	/// Up into the saddle: both hands to it, the near foot into the stirrup, the other leg over the back. Down is the same
	/// backwards. The server has put them there already, so the way there is only shown.
	void PersonPose::Swung()
	{
		const bool bGetsOn = Mode.What == Does::Mounting;
		const float Done = Clamp(float(W.For) / Takes(Mode.What), 0, 1), Up_ = bGetsOn ? Done : 1 - Done, Seat = bGetsOn ? W.Seat : Saddled;
		Vec Off = Yawed(W.Yaw).Back() * Vec{float(W.FromX), float(W.FromY), float(W.FromZ)};
		if (Off.Flat() < 0.05f || Off.Flat() > 4) { Off = {bGetsOn ? 0.6f : -0.6f, 0, 0}; }
		else { const float Long = Off.Flat(), Is = Clamp(Long, 0.45f, 1.1f) / Long; Off = {Off.X * Is, Clamp(Off.Y, -0.5f, 0.5f), Off.Z * Is}; }
		const Vec Stand = bGetsOn ? Off : Vec{}, Sat = bGetsOn ? Vec{} : Off;
		const float Side = Stand.X >= Sat.X ? 1.f : -1.f; // the side of the horse they are on, x to the left
		Vec Hips = Stand.To(Sat, Smooth(0.2f, 0.85f, Up_));
		// Knees give first, then up and a little over the saddle.
		Hips.Y = Mix(Stand.Y + M.Rest[M.KeyBone[Pelvis]].P.Y - 0.04f, Sat.Y + Seat, Smooth(0.15f, 0.75f, Up_))
			+ 0.13f * std::sin(Pi * Smooth(0.3f, 1, Up_)) - 0.10f * std::sin(Pi * Clamp(Up_ / 0.3f, 0, 1));
		MoveAll(Hips - Now[M.KeyBone[Pelvis]].P);
		for (int Leg_ = 0; Leg_ < 2; ++Leg_)
		{
			const float Out = Leg_ == 0 ? 1.f : -1.f;
			const Place &FlatFoot = M.Rest[M.Leg[Leg_][Foot]], &FlatBall = M.Rest[M.Leg[Leg_][Ball]];
			const Vec Ground_ = Stand + Vec{Out * 0.12f, FlatFoot.P.Y, 0}, Stirrup = Sat + Vec{Out * 0.42f, Seat - 0.68f, 0.12f};
			Vec Ankle;
			if (Out == Side)
			{
				const float To = Smooth(0.12f, 0.5f, Up_);
				Ankle = Ground_.To(Stirrup, To) + Vec{0, 0.10f * std::sin(Pi * To), 0};
			}
			else
			{
				// Over the back behind the saddle.
				const float To = Smooth(0.35f, 0.92f, Up_);
				const Vec Over = Sat + Vec{0, Seat + 0.40f, -0.75f};
				Ankle = Ground_.To(Over, To).To(Over.To(Stirrup, To), To);
			}
			Feet[Leg_].bLocked = false;
			Goal G;
			G.Ankle = Here * Ankle;
			G.Foot = Here.R * FlatFoot.R;
			G.Toe = Here.R * FlatBall.R;
			G.Ball = G.Ankle + Here.R * (FlatBall.P - FlatFoot.P);
			BendLeg(Leg_, G, W.Seconds);
		}
		const float Holds = Smooth(0, 0.4f, Up_);
		for (int Arm_ = 0; Arm_ < 2; ++Arm_)
		{
			const float Out = Arm_ == 0 ? 1.f : -1.f;
			BendArm(Arm_, Now[M.Arm[Arm_][Wrist]].P.To(Sat + Vec{Out * 0.10f, Seat + 0.16f, 0.28f}, Holds));
		}
		// From the saddle to the reins, or from the reins to the saddle.
		Reined = Smooth(0.65f, 1, Up_);
		TakeReins(Sat, Seat, Reined);
	}

	/// The right leg comes up to the body, shoots out and comes back: a low kick ends at the knees of the other one.
	void PersonPose::Boot()
	{
		const Fighting& F = W.Fight;
		if (F.Kick != Grips::Kicks && F.Kick != Grips::KicksLow) { return; }
		const Place &FlatFoot = M.Rest[M.Leg[1][Foot]], &FlatBall = M.Rest[M.Leg[1][Ball]];
		const float Up_ = Smooth(0, 0.5f, F.Since) * (1 - Smooth(1.4f, 2.f, F.Since));
		const float Out_ = Smooth(0.6f, Grips::Wind, F.Since) * (1 - Smooth(1.1f, 1.7f, F.Since));
		const bool bLow = F.Kick == Grips::KicksLow;
		const Vec Stands = FlatBall.P, Drawn_{Stands.X, bLow ? 0.25f : 0.45f, 0.12f}, Ends{Stands.X * 0.5f, bLow ? 0.42f : 0.95f, 0.78f};
		const Vec Sole = Stands.To(Drawn_, Up_).To(Ends, Out_);
		const Quat Turned_ = Quat::Round({1, 0, 0}, -0.9f * Out_);
		Feet[1].bLocked = false;
		Goal G;
		G.Ball = Here * Sole;
		G.Ankle = Here * (Sole + Turned_ * (FlatFoot.P - FlatBall.P));
		G.Foot = Here.R * Turned_ * FlatFoot.R;
		G.Toe = Here.R * Turned_ * FlatBall.R;
		BendLeg(1, G, W.Seconds);
	}

	/// Out of a drawn weapon's movement, the arms go on to where the rules have it.
	void PersonPose::Unsheathe()
	{
		const float Over = Takes(Does::Unsheathing);
		if (!W.Fight.bHeld || W.What != Does::Unsheathing || W.For >= Over)
		{
			Wield();
			return;
		}
		std::vector<Place> Was = Now;
		Wield();
		const float Gone = Smooth(0.4f, 1, float(W.For) / Over);
		for (int Side = 0; Side < 2; ++Side)
		{
			for (const int B : M.OnArm[Side]) { Now[B] = {Was[B].R.To(Now[B].R, Gone), Was[B].P.To(Now[B].P, Gone)}; }
		}
	}

	/// What goes to the mouth would fill the whole picture before the own eyes: there it stays a little further off and lower.
	void PersonPose::OffTheFace()
	{
		if (!W.bOwn || (Mode.What != Does::Eating && Mode.What != Does::Shrinking && Mode.What != Does::Drinking && Mode.What != Does::Whistling)) { return; }
		const Vec Eyes = Now[M.KeyBone[Head]].P + EyesAt;
		for (int Side = 0; Side < 2; ++Side)
		{
			const Vec Hand = Now[M.Arm[Side][Wrist]].P;
			const float Near = 1 - Smooth(0.2f, 0.55f, (Hand - Eyes).Length());
			if (Near <= 0.001f) { continue; }
			BendArm(Side, Hand + Vec{-0.02f, -0.06f, 0.17f} * Near);
		}
	}

	/// A place on an oar of the skiff, so far out from its pin on the rail, along the oar. The oar goes round a slanted axis,
	/// so its blade goes back through the water and forward over it. The numbers are those of `skiff` in
	/// Make/factory_parts/standin.py.
	Vec OarAt(float Out, float Stroke, float Far)
	{
		constexpr float Slant = 0.40f, Opens = 0.21f; // of the axis below level, and of the oar from the axis
		const Vec Axis{Out * std::cos(Slant), -std::sin(Slant), 0}, Low{Out * -std::sin(Slant), -std::cos(Slant), 0};
		const Vec Round = Low * std::cos(2 * Pi * Stroke) - Vec{0, 0, 1} * std::sin(2 * Pi * Stroke);
		return Vec{Out * 0.76f, 0.97f, 0.45f} + (Axis * std::cos(Opens) + Round * std::sin(Opens)) * Far;
	}

	/// On the bench of the skiff, looking to its bow: feet on the boards ahead, a hand on each oar, which they push.
	void PersonPose::Row()
	{
		constexpr float Bench = 0.62f, Back = -0.15f, Hips = 0.10f; // top and middle of the bench, and the hips above it
		const Vec Pelvic = Now[M.KeyBone[Pelvis]].P;
		MoveAll({-Pelvic.X, Bench + Hips - Pelvic.Y, Back - Pelvic.Z});
		for (int Side = 0; Side < 2; ++Side)
		{
			const float Out = Side == 0 ? 1.f : -1.f;
			const Place &FlatFoot = M.Rest[M.Leg[Side][Foot]], &FlatBall = M.Rest[M.Leg[Side][Ball]];
			const Vec Sole = Vec{Out * 0.13f, 0.29f + FlatBall.P.Y, 0.47f};
			Goal G;
			G.Ball = Here * Sole;
			G.Ankle = Here * (Sole + FlatFoot.P - FlatBall.P);
			G.Foot = Here.R * FlatFoot.R;
			G.Toe = Here.R * FlatBall.R;
			BendLeg(Side, G, W.Seconds);
			const Vec Handle = OarAt(Out, W.Oars, -0.52f);
			HoldHand(Side, Handle, (Handle - OarAt(Out, W.Oars, 0)).Unit());
		}
	}

	/// How far somebody lies in the water, and where in the stroke they are.
	void PersonPose::Swum(const Ground& Floor, float Time)
	{
		const float Fade = std::exp(-7 * Time);
		if (!Mode.bSwims)
		{
			Afloat *= Fade;
			Tipped *= Fade;
			Lies = Lies * Fade;
			Prone = Stroke = 0;
			return;
		}
		const float Speed = Velocity.Flat(), Deep = Floor ? float(W.Y) - Floor(W.X, W.Z) : 1.f;
		// Backwards, sideways and where the feet soon touch ground nobody lies down.
		const float Flat = Smooth(0.3f, 1.2f, Speed * std::cos(Way())) * Smooth(0.05f, 0.6f, Deep);
		Afloat += (1 - Afloat) * (bStarted ? Ease(6, Time) : 1);
		Prone += (Flat - Prone) * (bStarted ? Ease(3, Time) : 1);
		Stroke = Part(Stroke + Time * Tempo * Mix(0.5f, Clamp(0.32f + 0.17f * Speed, 0.5f, 0.85f), Prone));
		// The chest comes up with the pull and goes down with the glide.
		Tipped = Afloat * Mix(0.12f, 1.22f - 0.16f * std::sin(2 * Pi * (Stroke - 0.12f)), Prone);
	}

	/// The hand goes as far to a place as the strokes have taken over, and points on as the arm does.
	void PersonPose::PullArm(int Side, Vec To)
	{
		const auto& A = M.Arm[Side];
		const Quat Bent = Now[A[LowerArm]].R.Back() * Now[A[Wrist]].R;
		BendArm(Side, Now[A[Wrist]].P.To(To, Afloat));
		Now[A[Wrist]].R = (Now[A[LowerArm]].R * Bent).Unit();
		for (const int B : M.OnArm[Side])
		{
			if (B != A[UpperArm] && B != A[LowerArm] && B != A[Wrist]) { Now[B] = Now[M.Bones[B].Parent] * Place{Pose[B], M.Bones[B].Rest.P}; }
		}
	}

	/// Breaststroke, and treading water for who stays where they are. Thought of upright, then the whole body is laid down.
	void PersonPose::Swim()
	{
		struct Beat { float When; Vec At; };
		// Wrists and ankles of the left side in one stroke: glide, pull, the hands come in, and the kick as they go out again.
		static constexpr Beat Arms[] = {{0, {0.12f, 2.00f, 0.18f}}, {0.22f, {0.50f, 1.70f, 0.20f}}, {0.38f, {0.38f, 1.38f, 0.28f}},
			{0.50f, {0.12f, 1.36f, 0.30f}}, {0.66f, {0.11f, 1.72f, 0.24f}}, {0.84f, {0.12f, 2.00f, 0.18f}}};
		static constexpr Beat Legs[] = {{0, {0.09f, 0.13f, -0.06f}}, {0.34f, {0.10f, 0.14f, -0.07f}}, {0.54f, {0.19f, 0.54f, -0.28f}},
			{0.67f, {0.40f, 0.36f, -0.12f}}, {0.80f, {0.13f, 0.13f, -0.05f}}};
		const auto In = [this](const auto& Whole_)
		{
			const int Count = int(std::size(Whole_));
			const auto One = [&](int I) { Beat K = Whole_[(I + Count) % Count]; K.When += I < 0 ? -1.f : I >= Count ? 1.f : 0.f; return K; };
			int I = Count - 1;
			while (Whole_[I].When > Stroke) { --I; }
			const Beat A = One(I - 1), B = One(I), C = One(I + 1), D = One(I + 2);
			const float Long = C.When - B.When, U = (Stroke - B.When) / Long;
			// Through every place without a stop.
			const Vec From = (C.At - A.At) * (Long / (C.When - A.When)), Into = (D.At - B.At) * (Long / (D.When - B.When));
			return B.At * ((1 + 2 * U) * (1 - U) * (1 - U)) + From * (U * (1 - U) * (1 - U)) + C.At * (U * U * (3 - 2 * U)) + Into * (U * U * (U - 1));
		};
		const Vec Hand = In(Arms), Ankle = In(Legs);
		const float Round = 2 * Pi * Stroke, Flexed = Smooth(0.36f, 0.54f, Stroke) * (1 - Smooth(0.64f, 0.80f, Stroke));
		for (int Side = 0; Side < 2; ++Side)
		{
			const float Out = Side == 0 ? 1.f : -1.f, Turns = Round + float(Side) * Pi;
			const auto Mine = [Out](Vec V) { return Vec{Out * V.X, V.Y, V.Z}; };
			const Vec Sculls{0.44f + 0.13f * std::sin(Round), 1.17f + 0.03f * std::cos(Round), 0.27f};
			PullArm(Side, Mine(Sculls.To(Hand, Prone)));

			const auto& L = M.Leg[Side];
			const Place &FlatFoot = M.Rest[L[Foot]], &FlatBall = M.Rest[L[Ball]];
			const Vec Treads{0.20f + 0.09f * std::cos(Turns), 0.30f + 0.06f * std::sin(Turns), -0.10f + 0.13f * std::sin(Turns)};
			// Toes point back but in the kick, where the soles push.
			const Quat Points = Yawed(Out * 0.6f * Flexed * Prone) * Quat::Round({1, 0, 0}, Mix(0.45f, 1.0f - 0.9f * Flexed, Prone));
			Feet[Side].bLocked = false;
			Goal G;
			const Quat Turned = Quat{}.To(Points, Afloat);
			const Vec To = Now[L[Foot]].P.To(Mine(Treads.To(Ankle, Prone)), Afloat);
			G.Ankle = Here * To;
			G.Ball = Here * (To + Turned * (FlatBall.P - FlatFoot.P));
			G.Foot = Here.R * Turned * FlatFoot.R;
			G.Toe = Here.R * Turned * FlatBall.R;
			BendLeg(Side, G, W.Seconds);
		}
		// Laid down round the eyes, which stay above the water.
		const Vec Eyes{0, 1.62f, 0.05f}, Was = Now[M.KeyBone[Pelvis]].P;
		const Quat Down = Quat::Round({1, 0, 0}, Tipped);
		const float Sinks = Afloat * (0.13f * Prone + 0.02f * std::sin(Round));
		for (size_t B = 1; B < Now.size(); ++B)
		{
			Now[B] = {(Down * Now[B].R).Unit(), Eyes + Down * (Now[B].P - Eyes) - Vec{0, Sinks, 0}};
		}
		Lies = Now[M.KeyBone[Pelvis]].P - Was;
		for (int Side = 0; Side < 2; ++Side) { Held[Side] = Now[M.Arm[Side][Wrist]].P; }
	}

	/// The apron lies on the thighs: each side goes forward with its own, a little before it, and hangs again below.
	void PersonPose::Aprons()
	{
		const Quat Hips = Now[M.KeyBone[Pelvis]].R * M.Rest[M.KeyBone[Pelvis]].R.Back();
		for (int Side = 0; Side < 2; ++Side)
		{
			const auto [First, Second] = M.Apron[Side];
			if (First < 0) { continue; }
			const int A = M.Leg[Side][Thigh], B = M.Leg[Side][Calf];
			const Vec Was = M.Rest[B].P - M.Rest[A].P, Is = Hips.Back() * (Now[B].P - Now[A].P);
			const auto Ahead = [](Vec V) { return std::atan2(V.Z, -V.Y); };
			const auto Aside = [](Vec V) { return std::atan2(V.X, std::hypot(V.Y, V.Z)); };
			const float Forward = Wrap(Ahead(Is) - Ahead(Was)), Out = Aside(Is) - Aside(Was);
			const float Soft = (Forward + std::sqrt(Forward * Forward + 0.006f)) / 2, Lift = 1.06f * Soft + 0.10f * (Forward - Soft) + 0.02f;
			const Quat Turn = Hips * Quat::Round({0, 0, 1}, Out) * Quat::Round({1, 0, 0}, -Lift);
			Now[First] = {(Turn * M.Rest[First].R).Unit(), Now[M.KeyBone[Pelvis]] * M.Bones[First].Rest.P};
			Now[Second] = {(Turn * Quat::Round({1, 0, 0}, 0.55f * std::max(Lift, 0.f)) * M.Rest[Second].R).Unit(), Now[First] * M.Bones[Second].Rest.P};
		}
	}
}
