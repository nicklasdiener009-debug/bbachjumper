#include "FFBeast.h"

namespace FFBeast
{
	using namespace FFPerson;

	const char* const Names[int(Kind::Many)] = {"stag", "hind", "boar", "hare", "sheep", "dog", "goose", "ride_horse", "cart_horse", "wolf", "clockhound", "goat", "wildgoose"};

	namespace
	{
		const char* const TrunkNames[Trunks] = {"root", "body", "chest", "neck_1", "neck_2", "head", "tail_1", "tail_2", "ear_l", "ear_r", "key", "wing_l", "wing_r", "tip_l", "tip_r"};

		struct Nature
		{
			float Stride;       // of what an animal of its size takes
			float Flex;         // how far the back bends in a gallop, radians
			float Lift;         // of a foot in a walk, in heights of the hip
			float Feed[3];      // neck, upper neck and head while it feeds: radians downwards
			float Wake;         // how far the neck comes up when it listens
			float Lies;         // height of the middle of the body when it lies on its side, in heights of the hip
			bool bHops;
		};
		Nature Of(Kind What)
		{
			switch (What)
			{
			case Kind::Stag: case Kind::Hind: return {1.f, 0.10f, 0.10f, {1.78f, 0.42f, -1.10f}, 0.20f, 0.17f, false};
			case Kind::Boar: return {0.95f, 0.07f, 0.09f, {0.62f, 0.45f, -0.25f}, 0.10f, 0.30f, false};
			case Kind::Hare: return {1.35f, 0.32f, 0.30f, {1.50f, 0.60f, -0.70f}, 0.45f, 0.32f, true};
			case Kind::Goat: return {1.f, 0.09f, 0.10f, {1.50f, 0.45f, -0.85f}, 0.18f, 0.24f, false};
			case Kind::Sheep: return {0.95f, 0.06f, 0.08f, {1.55f, 0.45f, -0.85f}, 0.15f, 0.40f, false};
			case Kind::Dog: return {1.05f, 0.18f, 0.12f, {1.35f, 0.50f, -0.80f}, 0.15f, 0.24f, false};
			case Kind::Wolf: return {1.10f, 0.20f, 0.11f, {1.35f, 0.50f, -0.80f}, 0.10f, 0.22f, false};
			case Kind::Clockhound: return {1.10f, 0.10f, 0.12f, {1.35f, 0.50f, -0.80f}, 0.12f, 0.22f, false};
			case Kind::RidingHorse: case Kind::CartHorse: return {What == Kind::CartHorse ? 0.92f : 1.f, 0.05f, 0.11f, {1.30f, 0.30f, -0.75f}, 0.14f, 0.27f, false};
			default: return {0.95f, 0.f, 0.16f, {1.20f, 1.10f, -0.35f}, 0.12f, 0.42f, false};
			}
		}
		/// How it lies down and gets up again: a sheep on its knees first, a dog sits first. Metres in the model.
		struct Limb { float Ahead, Up, Lower, Hoof; }; // the foot from where it stands, the way of the lowest long bone (0 down, positive forward), the hoof's own turn
		struct Lying { float Fore, Hind; Limb Front, Back; float Tail; }; // how far the tops of the legs come down
		struct Lies { Lying Half, Low; float Takes; };
		Lies LiesOf(Kind What)
		{
			switch (What)
			{
			case Kind::Dog: case Kind::Wolf: return {{0.0f, 0.36f, {0.075f, 0, 0.10f, 0}, {0.24f, 0, 1.45f, 0}, 1.45f}, {0.30f, 0.33f, {0.235f, -0.02f, 1.50f, 0}, {0.13f, 0, 1.50f, 0}, 0.95f}, 1.8f};
			case Kind::Clockhound: return {{0.0f, 0.31f, {0.075f, 0, 0.10f, 0}, {0.24f, 0, 1.45f, 0}, 1.45f}, {0.30f, 0.33f, {0.235f, -0.02f, 1.50f, 0}, {0.13f, 0, 1.50f, 0}, 0.95f}, 1.8f};
			case Kind::Goose: case Kind::WildGoose: return {{0.08f, 0.08f, {}, {0.01f, 0, 0.7f, 0}, 0}, {0.178f, 0.178f, {}, {0.02f, 0, 1.45f, 0}, 0}, 1.3f};
			default: return {{0.26f, 0.05f, {-0.065f, -0.015f, -1.50f, 1.4f}, {0, 0, 0.1f, 0}, 0}, {0.27f, 0.27f, {-0.065f, -0.015f, -1.50f, 1.4f}, {0.155f, 0, 1.45f, 0}, 0.2f}, 2.4f};
			}
		}
		constexpr float Gravity = 9.8f;
		constexpr float MoveOn = 0.10f, MoveOff = 0.05f; // hip heights a second
		constexpr float LongGap = 0.5f, JumpedSpeed = 25;

		uint32_t Mixed(uint32_t N)
		{
			N = (N ^ (N >> 16)) * 0x45d9f3bu + 0x9e3779b9u;
			N = (N ^ (N >> 16)) * 0x45d9f3bu;
			return N ^ (N >> 16);
		}
		/// The top comes forward.
		Quat Nod(float Angle) { return Quat::Round({1, 0, 0}, Angle); }
		/// The way of something that hangs, seen from the side: 0 down, positive forward.
		float Hangs(float Z, float Y) { return std::atan2(Z, -Y); }
		/// A wave with its top at `Top` of the stride.
		float Wave(float Phase, float Top) { return std::cos(Whole * (Phase - Top)); }
	}

	bool Knows(const std::string& Name)
	{
		for (const char* const Ours : TrunkNames) { if (Name == Ours) { return true; } }
		return Name.rfind("fore_", 0) == 0 || Name.rfind("hind_", 0) == 0;
	}

	bool Frame::Read(std::vector<Bone> From)
	{
		Bones = std::move(From);
		const auto Find = [this](const std::string& Name)
		{
			for (size_t I = 0; I < Bones.size(); ++I) { if (Bones[I].Name == Name) { return int(I); } }
			return -1;
		};
		for (size_t I = 0; I < Bones.size(); ++I) { if (Bones[I].Parent >= int(I)) { return false; } }
		for (int T = 0; T < Trunks; ++T)
		{
			Is[T] = Find(TrunkNames[T]);
			if (Is[T] < 0 && T <= Head) { return false; }
		}
		for (int L = 0; L < 4; ++L)
		{
			for (int B = 0; B < 4; ++B)
			{
				Leg[L][B] = Find(std::string(L < 2 ? "fore_" : "hind_") + char('a' + B) + (L % 2 ? "_r" : "_l"));
				if (Leg[L][B] < 0 && L >= 2) { return false; }
				if (B > 0 && (Leg[L][B] < 0) != (Leg[L][0] < 0)) { return false; }
			}
		}
		Hip = Bones[Leg[2][0]].At.Y;
		return Hip > 0.01f;
	}

	Beast::Beast(const Frame& Of_, Kind What, uint32_t Seed) : F(Of_), K(What), Bits(Mixed(Seed + 77))
	{
		Now.resize(F.Bones.size());
		for (size_t I = 0; I < Now.size(); ++I) { Now[I] = {{}, F.Bones[I].At}; }
		Clock = float(Bits & 1023) / 7;
	}

	/// Between -1 and 1, one new goal every so many seconds, never the same for two animals.
	float Beast::Wander(uint32_t Salt, float Every) const
	{
		const float T = Clock / Every, Floor_ = std::floor(T);
		const auto Goal = [&](int N) { return float(Mixed(Bits + Salt * 977u + uint32_t(N) * 0x9e3779b1u) & 4095) / 2047.5f - 1; };
		return Mix(Goal(int(Floor_)), Goal(int(Floor_) + 1), Smooth(0.75f, 1, T - Floor_));
	}

	float Beast::Rested(float Standing, float Half, float Lowest) const
	{
		return Rest <= 0.5f ? Mix(Standing, Half, Smooth(0, 0.5f, Rest)) : Mix(Half, Lowest, Smooth(0.5f, 1, Rest));
	}

	/// The toe under its own leg at rest, in the space of the body.
	Vec Beast::Home(int L) const
	{
		const Vec D = F.Bones[F.Leg[L][3]].At;
		return {D.X, 0, D.Z + 0.35f * D.Y};
	}

	/// Animals of every size move alike at the same speed for their legs (Froude's number), so one rule serves a hare and a stag.
	Beast::Pace Beast::Choose(float Speed) const
	{
		const Nature N = Of(K);
		const float Froude = Speed * Speed / (Gravity * F.Hip);
		Pace P;
		P.Trot = F.Leg[0][0] < 0 ? 0 : N.bHops ? 1 : Smooth(0.35f, 0.60f, Froude);
		P.Gallop = F.Leg[0][0] < 0 ? 0 : N.bHops ? 1 : Smooth(1.7f, 2.3f, Froude);
		P.Long = F.Hip * 2.3f * std::pow(Clamp(Froude, 0.05f, 9), 0.3f) * N.Stride;
		// No foot stands longer than the leg reaches.
		P.Duty = std::min(Mix(Mix(0.64f, 0.44f, Trot), 0.30f, Gallop), (N.bHops ? 1.35f : 0.92f) * F.Hip / P.Long);
		return P;
	}

	/// When in the stride a leg comes down: left hind first.
	float Beast::Later(int L) const
	{
		if (F.Leg[0][0] < 0) { return L == 2 ? 0.f : 0.5f; }
		static constexpr float Walks[] = {0.25f, 0.75f, 0, 0.5f}, Trots[] = {0.5f, 1, 0, 0.5f}, Gallops[] = {0.48f, 0.62f, 0, 0.12f}, Hops[] = {0.50f, 0.58f, 0, 0.04f};
		return Mix(Mix(Walks[L], Trots[L], Trot), Of(K).bHops ? Hops[L] : Gallops[L], Gallop);
	}

	void Beast::Step(const Seen& What, const Ground& Land)
	{
		const Seen Before = W;
		W = What;
		W.Seconds = std::max(What.Seconds, 1e-4f);
		Floor = &Land;
		const float Time = W.Seconds;
		const Vec Moved{float(W.X - Before.X), 0, float(W.Z - Before.Z)};
		if (Time > LongGap || Moved.Length() > 0.5f + JumpedSpeed * Time) { bStarted = false; }
		if (!bStarted)
		{
			AnchorX = W.X;
			AnchorZ = W.Z;
			Velocity = {};
			LastYaw = W.Yaw;
			Phase = Trot = Gallop = Go = Turning = 0;
			bMoves = false;
			Down = W.bFalls ? 1.f : 0.f;
			Grazes = {W.Graze, 0};
			Rest = W.Rest;
			Shake = 0;
			Spread = W.bFlies ? 1.f : 0.f;
			Wakes = Looks = Threat = {};
		}
		Here = {float(W.X - AnchorX), float(W.Y), float(W.Z - AnchorZ)};
		Facing = Yawed(W.Yaw);
		if (bStarted) { Velocity = Velocity.To(Moved * (1 / Time), Ease(12, Time)); }
		const float Speed = Velocity.Length() / F.Hip;
		Turning = Mix(Turning, Wrap(W.Yaw - LastYaw) / Time, Ease(8, Time));
		LastYaw = W.Yaw;
		Clock += Time;
		if (!bStarted)
		{
			for (int L = 0; L < 4; ++L)
			{
				if (F.Leg[L][0] < 0) { continue; }
				Feet[L] = {};
				Feet[L].At = Feet[L].Stood = Here + Facing * Home(L);
				Feet[L].Yaw = W.Yaw;
			}
		}
		const bool bWas = bMoves;
		bMoves = Speed > (bMoves ? MoveOff : MoveOn) && !W.bFalls && !W.bFlies;
		Pace Is = Choose(Velocity.Length());
		// Whoever turns takes shorter steps, or the feet would be left behind to the side.
		if (F.Leg[0][0] >= 0) { Is.Long *= Clamp(0.45f * Velocity.Length() / (std::max(std::abs(Turning), 0.01f) * Is.Duty * Is.Long), 0.4f, 1); }
		Trot = Mix(Trot, Is.Trot, Ease(bWas ? 6.f : 60.f, Time));
		Gallop = Mix(Gallop, Is.Gallop, Ease(bWas ? 5.f : 60.f, Time));
		Go += ((bMoves ? 1.f : 0.f) - Go) * Ease(7, Time);
		if (bMoves) { Phase = Part(Phase + Time * std::max(Velocity.Length(), 0.15f * F.Hip) / Is.Long); }
		const bool bFlew = Spread > 0;
		bLifts = W.bFlies && !bFlew;
		if (bStarted && Spread > 0)
		{
			// The air carries all of it at once; nothing follows softly as over land.
			const float Rises = float(W.Y - Before.Y);
			Level.At += Rises;
			for (float& One : High) { One += Rises; }
		}
		Spread = Clamp(Spread + (W.bFlies ? Time / 0.25f : -Time / 0.35f), 0, 1);
		if (bFlew && Spread <= 0) { for (FootState& Foot : Feet) { Foot.bStands = true; } }
		Down = Clamp(Down + (W.bFalls ? Time / 0.7f : -Time / 1.6f), 0, 1);
		// Who has to go gets up faster. Up again, it shakes itself.
		const float Rests = bMoves || W.bFalls || W.bFlies ? 0 : W.Rest, Takes = Time / LiesOf(K).Takes, WasDown = Rest;
		Rest = Rests > Rest ? std::min(Rests, Rest + Takes) : std::max(Rests, Rest - Takes * (bMoves || W.bFalls ? 3 : 1));
		Shake = WasDown > 0 && Rest <= 0 && !bMoves && F.Leg[0][0] >= 0 ? 1 : std::max(0.f, Shake - Time / 0.9f);
		if (WasDown > 0 && Rest <= 0) { for (FootState& Foot : Feet) { Foot.bStands = true; } }
		for (int L = 0; L < 4; ++L) { if (F.Leg[L][0] >= 0) { MoveFoot(L, Is, Time); } }
		Trunks_(Is, Time);
		for (int L = 0; L < 4; ++L) { if (F.Leg[L][0] >= 0) { Bend(L); } }
		// From the world into the body.
		const Place Into = Place{Facing, Here}.Back();
		for (Place& One : Now) { One = Into * One; }
		bStarted = true;
	}

	void Beast::MoveFoot(int L, const Pace& Is, float Time)
	{
		FootState& Foot = Feet[L];
		const Vec Aim = Here + Facing * Home(L), Ahead = Velocity.Unit();
		const float Half = Is.Duty * Is.Long / 2, When = Part(Phase - Later(L) + 1);
		// How far the body turns while a foot stands: it comes down half of that ahead.
		const auto Lands = [&](float Seconds)
		{
			const float Turn = Turning * Seconds;
			return Here + Velocity * Seconds + Yawed(W.Yaw + Turn) * Home(L) + (Yawed(Turn) * Ahead) * Half;
		};
		if (Down > 0.05f) { Foot.At = Aim; Foot.Yaw = W.Yaw; Foot.bStands = false; Foot.Step = -1; Foot.Up = 0; }
		else if (Spread > 0)
		{
			// Tucked away under the tail, from wherever the foot left the ground; it comes down under the body.
			const float Tucks = Smooth(0, 1, Spread);
			if (bLifts) { Foot.From = Facing.Back() * (Foot.At - Aim); Foot.HeelFrom = Foot.Up; }
			if (Spread >= 1) { Foot.From = {}; Foot.HeelFrom = 0; }
			Foot.At = Aim + Facing * (Foot.From * (1 - Tucks) + Vec{0, 0, -0.95f * F.Hip * Tucks});
			Foot.Yaw = W.Yaw;
			Foot.Up = Mix(Foot.HeelFrom, 0.62f * F.Hip, Tucks);
			Foot.Heel = 0.9f * Tucks;
			Foot.Step = -1;
			Foot.bStands = false;
		}
		else if (Rest > 0 && !bMoves)
		{
			const Lies To = LiesOf(K);
			const auto Ahead_ = [&](const Lying& One) { return Aim + Facing * Vec{0, 0, (L < 2 ? One.Front : One.Back).Ahead}; };
			Foot.At = Rest <= 0.5f ? Foot.Stood.To(Ahead_(To.Half), Smooth(0, 0.5f, Rest)) : Ahead_(To.Half).To(Ahead_(To.Low), Smooth(0.5f, 1, Rest));
			Foot.Yaw += Wrap(W.Yaw - Foot.Yaw) * Ease(4, Time);
			Foot.Step = -1;
			Foot.Up = Mix(Foot.Up, 0, Ease(12, Time));
			Foot.Heel = Mix(Foot.Heel, 0, Ease(12, Time));
			Foot.bStands = false;
		}
		else if (bMoves)
		{
			const float Off = (Foot.At - Aim).Length();
			const bool bOnTime = When < Is.Duty;
			const bool bStood = Foot.bStands;
			Foot.Step = -1;
			const float U = bOnTime ? 0.f : Clamp((When - Is.Duty) / (1 - Is.Duty), 0, 1);
			// It leaves the ground when it is due, or when the leg would not reach. Whoever starts late in its turn waits for the next.
			const bool bFar = Off > Half * 1.35f + 0.10f * F.Hip;
			if (Foot.bStands && (bFar || (!bOnTime && U < 0.5f)) && !(bOnTime && When < 0.3f * Is.Duty)) { Foot.bStands = false; }
			else if (!Foot.bStands && bOnTime && When < 0.5f * Is.Duty) { Foot.bStands = true; }
			if (!Foot.bStands)
			{
				if (bStood)
				{
					Foot.From = Foot.At;
					Foot.FromYaw = Foot.Yaw;
					Foot.HeelFrom = Foot.Heel;
					Foot.Since = std::min(U, 0.8f);
				}
				const float V = Clamp((U - Foot.Since) / (1 - Foot.Since), 0, 1); // of its own way through the air
				const float Left = (1 - U) * (1 - Is.Duty) * Is.Long / std::max(Velocity.Length(), 0.05f);
				const float S = Smooth(0, 1, V);
				Foot.At = Foot.From.To(Lands(std::min(Left, 1.f)), S);
				Foot.Yaw = Foot.FromYaw + Wrap(W.Yaw + Turning * std::min(Left, 1.f) - Foot.FromYaw) * S;
				const float Tall = F.Hip * Mix(Mix(Of(K).Lift, 0.17f, Trot), 0.24f, Gallop);
				Foot.Up = std::sin(Pi * std::pow(V, 0.85f)) * Tall;
				Foot.Heel = Mix(Foot.HeelFrom, 0, Smooth(0.45f, 0.95f, V)) + 0.75f * std::sin(Pi * std::pow(V, 0.8f)) * (1 - V);
			}
			else
			{
				Foot.Up = Mix(Foot.Up, 0, Ease(40, Time));
				Foot.Heel = 0.55f * Smooth(0.62f, 1, When / Is.Duty);
			}
		}
		else
		{
			// Standing: one foot after the other goes to where it belongs.
			const float Wrong = (Foot.At - Aim).Length() / (0.13f * F.Hip) + std::abs(Wrap(Foot.Yaw - W.Yaw)) / 0.5f;
			bool bOther = false;
			for (int O = 0; O < 4; ++O) { bOther |= O != L && F.Leg[O][0] >= 0 && Feet[O].Step >= 0; }
			if (Foot.Step < 0 && (!Foot.bStands || (Wrong > 1 && !bOther)))
			{
				Foot.Step = 0;
				Foot.From = Foot.At;
				Foot.FromYaw = Foot.Yaw;
				Foot.bStands = false;
			}
			if (Foot.Step >= 0)
			{
				const float Was = 1 - Smooth(0, 1, Foot.Step);
				Foot.Step = std::min(1.f, Foot.Step + Time / (0.16f + 0.24f * std::sqrt(F.Hip)));
				const float S = Smooth(0, 1, Foot.Step), Goes = Was > 1e-4f ? Clamp(1 - (1 - S) / Was, 0, 1) : 1;
				Foot.At = Foot.At.To(Aim, Goes);
				Foot.Yaw += Wrap(W.Yaw - Foot.Yaw) * Goes;
				Foot.Up = Mix(Foot.Up, std::sin(Pi * Foot.Step) * 0.07f * F.Hip, Ease(18, Time));
				if (Foot.Step >= 1) { Foot.Step = -1; Foot.bStands = true; Foot.Up = 0; }
			}
			Foot.Heel = Mix(Foot.Heel, 0, Ease(12, Time));
		}
		if (Rest <= 0) { Foot.Stood = Foot.At; }
		const float Under = *Floor ? (*Floor)(AnchorX + Foot.At.X, AnchorZ + Foot.At.Z) : Here.Y;
		High[L] = bStarted && !Foot.bStands ? std::max(Mix(High[L], Under, Ease(25, Time)), Under) : Under;
		Stands[L] = Foot.bStands;
		Soles[L] = {Foot.At.X, High[L] + Foot.Up, Foot.At.Z};
	}

	void Beast::Trunks_(const Pace& Is, float Time)
	{
		const Nature N = Of(K);
		const bool bTwo = F.Leg[0][0] < 0;
		const auto At = [&](int T) { return F.Bones[F.Is[T]].At; };
		// The land lifts the front or the back, and the body follows softly.
		const float Fore = bTwo ? 0 : (High[0] + High[1]) / 2, Hind = (High[2] + High[3]) / 2;
		const float Apart = bTwo ? 1 : F.Bones[F.Leg[0][3]].At.Z - F.Bones[F.Leg[2][3]].At.Z;
		const float Climbs = bTwo ? 0 : Clamp(std::atan2(Fore - Hind, Apart), -0.6f, 0.6f), Mean = bTwo ? Hind : (Fore + Hind) / 2;
		if (!bStarted) { Slope = {Climbs, 0}; Level = {Mean, 0}; }
		Slope.Go(Climbs, 9, Time);
		Level.Go(Mean, W.bFlies ? 40.f : 14.f, Time);

		const float Walks = 1 - Trot, Beat = Is.Duty / 2, Runs = Trot * (1 - Gallop);
		float Bob = Go * F.Hip * (0.012f * Walks * Wave(2 * Phase, 2 * Beat) - 0.028f * Runs * Wave(2 * Phase, 2 * Beat) + Gallop * (N.bHops ? 0.28f + 0.16f * Wave(Phase, 0.95f) : 0.07f * Wave(Phase, 0.95f)));
		const float Rock = Go * Gallop * (N.bHops ? 0.20f : 0.10f) * Wave(Phase, 0.14f), Arch = Go * Gallop * N.Flex * Wave(Phase, 0.95f);
		const float Waddle = bTwo ? Go * 0.12f * std::sin(Whole * (Phase + 0.12f)) : Go * Walks * 0.025f * std::sin(Whole * Phase);
		const float Bank = Clamp(Turning * Velocity.Length() * 0.05f, -0.22f, 0.22f);
		Bob -= bTwo ? Spread * 0.05f * F.Hip * std::sin(Clock * Whole * 3.3f + 0.6f) : 0;
		Grazes.Go(bMoves || W.bFlies || W.bAlert || Down > 0 ? 0.f : W.Graze, 3.2f, Time);
		Wakes.Go((W.bAlert && !bMoves && !W.bFlies) || Gallop > 0.5f ? 1.f : 0.f, 6, Time);
		const float Glance = Wander(1, 3.1f) * 0.55f * (1 - Go) * (1 - Grazes.At);
		Threat.Go(Down > 0 || Rest > 0 ? 0.f : W.Growls, K == Kind::Wolf ? 11.f : 5.f, Time); // a wolf bites soon after
		const bool bWorks = K == Kind::Clockhound;
		// A clockwork looks about from tooth to tooth.
		const auto Teeth = [bWorks](float Angle) { return bWorks ? std::round(Angle / 0.14f) * 0.14f : Angle; };
		const float Aim = Down > 0 ? 0 : W.bAlert ? Clamp(Wrap(W.LookAt), -1.9f, 1.9f) : Glance + Clamp(Turning * 0.25f, -0.4f, 0.4f);
		Looks.Go(Teeth(Aim), bWorks ? 11.f : 5.f, Time);
		const float Breath = std::sin(Clock * (1.6f + 2.5f * Gallop) / std::sqrt(std::max(F.Hip, 0.15f)));
		const float Crouch = N.bHops ? (1 - Go) * 0.02f * F.Hip : K == Kind::Wolf ? 0.20f * F.Hip * Threat.At : 0;

		// How far short the legs that stand would be; the body sinks by that, or they would slide.
		const Lies Rests = LiesOf(K);
		const float Fore_ = Rested(0, Rests.Half.Fore, Rests.Low.Fore), Hind_ = Rested(0, Rests.Half.Hind, Rests.Low.Hind);
		const Vec Front = bTwo ? At(Trunk::Body) : F.Bones[F.Leg[0][0]].At * 0.5f + F.Bones[F.Leg[1][0]].At * 0.5f;
		const float Tips = bTwo ? 0 : std::asin(Clamp((Fore_ - Hind_) / (Front.Z - F.Bones[F.Leg[2][0]].At.Z), -0.95f, 0.95f));
		const float Shakes = 0.16f * std::sin(Pi * Shake) * std::sin(Clock * 44);
		const Quat Turned = Facing * Nod(-Slope.At - Rock + Arch * 0.5f + (bTwo ? 0.f : 0.11f * Grazes.At)) * Quat::Round({0, 0, 1}, Waddle - Bank + Shakes);
		const Vec Middle = At(Trunk::Body);
		const auto Put = [&](float Sinks)
		{
			// About the middle between the legs at the height of the body.
			const Vec Pivot{0, Middle.Y, 0};
			Place Is_{Turned, Here + Vec{0, Level.At - Here.Y + Pivot.Y + Bob - Sinks - Crouch, 0} + Turned * (Middle - Pivot)};
			if (Rest > 0)
			{
				// The tops of the front legs stay over their feet, and the rest turns about them.
				const Vec Away = Front - Middle;
				const Quat Tipped = Is_.R * Nod(Tips);
				Is_.P = Is_.P + Is_.R * Away - Tipped * Away - Vec{0, Fore_, 0};
				Is_.R = Tipped;
			}
			if (Down > 0)
			{
				// Over onto its side, legs giving way first.
				const float S = Smooth(0, 1, Down * Down);
				const float Side = Bits & 1 ? 1.f : -1.f;
				Is_.R = Facing * Nod(-Slope.At) * Quat::Round({0, 0, 1}, Side * 1.45f * S);
				Is_.P.Y = Mix(Is_.P.Y, Level.At + N.Lies * F.Hip, S);
			}
			Now[F.Is[Trunk::Root]] = {Facing, Here};
			Now[F.Is[Trunk::Body]] = Is_;
			Now[F.Is[Trunk::Chest]] = Is_ * Place{Nod(Arch * -1.f + 0.004f * Breath), At(Trunk::Chest) - Middle};
		};
		Put(Low);
		if (Down <= 0)
		{
			float Lacks = 0;
			for (int L = 0; L < 4; ++L)
			{
				FootState& Foot = Feet[L];
				const float Is_ = F.Leg[L][0] >= 0 && Foot.bStands ? Reach(L) : 0;
				if (Is_ > 0 && Go > 0.5f && (Gallop > 0.5f || Low + Is_ > 0.14f * F.Hip))
				{
					// Whoever gallops pushes off and does not crouch, and nobody kneels for a foot that was left behind.
					Foot.bStands = Stands[L] = false;
					Foot.From = Foot.At;
					Foot.FromYaw = Foot.Yaw;
					Foot.HeelFrom = Foot.Heel;
					Foot.Since = 0;
				}
				else { Lacks = std::max(Lacks, Is_); }
			}
			Low = std::max(0.f, Low + Lacks - (Lacks > 0 ? 0 : Mix(0.25f, 2.f, Gallop) * F.Hip * Time));
			Put(Low);
		}

		// Neck and head. In a gallop they reach forward, and they hold still while the body rocks.
		const float Nods = Go * (0.045f * Walks * Wave(2 * Phase, 0.3f) + (bTwo ? 0.10f * Wave(2 * Phase, 0.1f) : 0));
		const float Limp = Smooth(0.3f, 1, Down), Chews = std::max(Grazes.At, K == Kind::Sheep ? Rest : 0.f) * (0.035f * std::sin(Clock * 6) * Smooth(-0.2f, 0.4f, Wander(5, 1.7f)));
		const float Steady = (Rock + Slope.At * 0.7f + Arch * 0.5f) * (1 - Limp);
		const float Pitch[3] = {
			N.Feed[0] * Grazes.At - N.Wake * Wakes.At * (1 - Gallop) + 0.45f * Gallop * (N.bHops ? 0.4f : 1.f) + 0.012f * Breath + Nods + Steady * 0.6f + 0.25f * Limp - 0.45f * Tips + 0.62f * Threat.At,
			N.Feed[1] * Grazes.At + 0.06f * Wander(2, 4.3f) * (1 - Go) + Steady * 0.4f + 0.15f * Limp + 0.10f * Threat.At,
			N.Feed[2] * Grazes.At + N.Wake * 0.8f * Wakes.At * (1 - Gallop) - 0.40f * Gallop * (N.bHops ? 0.4f : 1.f) - Nods * 0.6f + Chews + 0.2f * Limp - 0.45f * Tips - 0.62f * Threat.At + 0.012f * Threat.At * std::sin(Clock * 47) - (K == Kind::Dog || bWorks ? 0.75f * Rest * Grazes.At : 0.f)}; // chin on its paws
		// In flight the neck lies straight ahead.
		const float Ahead[3] = {0.80f, 0.42f, -1.12f}, Out_ = Smooth(0, 1, Spread) * (1 - Limp);
		const float Turns[3] = {0.30f, 0.30f, 0.40f};
		int Above = F.Is[Trunk::Chest];
		for (int I = 0; I < 3; ++I)
		{
			const int B = F.Is[Trunk::Neck1 + I];
			const float Side = Looks.At * Turns[I] - Shakes * 1.6f + 0.10f * Grazes.At * Wander(6, 2.4f);
			Now[B] = Now[Above] * Place{Yawed(Side) * Nod(Pitch[I] + Ahead[I] * Out_), F.Bones[B].At - F.Bones[Above].At};
			Above = B;
		}
		for (int S = 0; S < 2; ++S)
		{
			const int B = F.Is[Trunk::EarL + S];
			if (B < 0) { continue; }
			// Now and then an ear turns; both stand up when it listens and lie back when it runs.
			const float Flick = std::pow(std::max(0.f, Wander(10 + uint32_t(S), 0.9f)), 6.f) * std::sin(Clock * 38);
			const float Out = S ? -1.f : 1.f;
			Now[B] = Now[Above] * Place{Quat::Round({0, 0, 1}, Out * (0.22f * Wakes.At * (1 - Gallop) + 0.25f * Flick)) * Nod(-0.55f * std::max(Gallop, Threat.At) + 0.20f * Wakes.At * (1 - Gallop) + 0.15f * Wander(12 + uint32_t(S), 2.2f)),
			                            F.Bones[B].At - F.Bones[Above].At};
		}
		if (const int B = F.Is[Trunk::Tail1]; B >= 0)
		{
			const bool bDog = K == Kind::Dog, bDeer = K == Kind::Stag || K == Kind::Hind;
			// The tail of a clockwork beats like a pendulum, two beats a second.
			const float Wag = bWorks ? 0.20f * (1 - Rest) * float(W.bWound) * Clamp(2.2f * std::sin(Clock * Whole), -1, 1) : bDog ? (W.bAlert ? 0.55f : 0.16f) * std::sin(Clock * 13) : 0.45f * std::pow(std::max(0.f, Wander(20, 1.6f)), 3.f) * std::sin(Clock * 17);
			const float Lifts = bDeer ? 1.2f * std::max(Gallop, Wakes.At * 0.6f) : bDog ? 0.55f * std::max(Go, Wakes.At) : K == Kind::Wolf || bWorks ? 0.35f * Go + 0.35f * Gallop + 0.5f * Threat.At : K == Kind::Boar ? 1.3f * Gallop : K == Kind::RidingHorse || K == Kind::CartHorse ? 0.10f * Go + 0.55f * Gallop : 0.15f * Gallop;
			const Quat Swings = Yawed(Wag * (1 - Limp)) * Nod(Lifts * (1 - Limp) * (1 - 0.6f * std::min(1.f, Rest * 2)) + Rested(0, Rests.Half.Tail, Rests.Low.Tail));
			const int P = F.Bones[B].Parent;
			Now[B] = Now[P] * Place{Swings, F.Bones[B].At - F.Bones[P].At};
			if (const int C = F.Is[Trunk::Tail2]; C >= 0) { Now[C] = Now[B] * Place{Yawed(Wag * 0.8f * (1 - Limp)) * Nod(0.5f * Lifts * (1 - Limp)), F.Bones[C].At - F.Bones[B].At}; }
		}
		for (int S = 0; S < 2; ++S)
		{
			const int B = F.Is[Trunk::WingL + S], C = F.Is[Trunk::TipL + S];
			if (B < 0 || C < 0) { continue; }
			// The hand comes after the arm, and folds a little on the way up.
			const float Side = S ? -1.f : 1.f, Flap = Clock * Whole * 3.3f, Folded = 1 - Smooth(0, 1, Spread);
			const float Arm = (0.12f + 0.62f * std::sin(Flap)) * (1 - Folded) * (1 - Limp), Hand = (-0.10f + 0.50f * std::sin(Flap - 1.1f)) * (1 - Folded) * (1 - Limp);
			const float Bends = 0.22f * std::max(0.f, std::cos(Flap));
			const int P = F.Bones[B].Parent;
			Now[B] = Now[P] * Place{Yawed(Side * (1.35f * Folded + 0.5f * Limp)) * Quat::Round({0, 0, 1}, Side * Arm) * Nod(-0.16f * std::cos(Flap) * (1 - Folded)), F.Bones[B].At - F.Bones[P].At};
			Now[C] = Now[B] * Place{Yawed(Side * (0.15f * Folded + Bends)) * Quat::Round({0, 0, 1}, Side * Hand), (F.Bones[C].At - F.Bones[B].At) * std::max(Spread, 0.02f)};
		}
		if (const int B = F.Is[Trunk::Key]; B >= 0)
		{
			// It runs down slowly while the hound stands and faster while it runs, a tooth at a time.
			Wound += W.bWound && Down <= 0 ? Time * (0.5f + 0.35f * Velocity.Length()) : 0.f;
			const float Tooth = Wound / 0.26f, Full = std::floor(Tooth);
			const int P = F.Bones[B].Parent;
			Now[B] = Now[P] * Place{Yawed(-0.26f * (Full + Smooth(0.55f, 1, Tooth - Full))), F.Bones[B].At - F.Bones[P].At};
		}
	}

	/// How far the body has to come down for this foot to stay where it is.
	float Beast::Reach(int L) const
	{
		const auto& B = F.Leg[L];
		const auto At = [&](int I) { return F.Bones[B[I]].At; };
		const Vec Top = Now[F.Bones[B[0]].Parent] * (At(0) - F.Bones[F.Bones[B[0]].Parent].At);
		const Vec Toe = Home(L), Foot = Soles[L] + Yawed(Feet[L].Yaw) * (Nod(Feet[L].Heel) * (At(3) - Toe));
		const float Long = ((At(1) - At(0)).Length() + (At(2) - At(1)).Length() + (At(3) - At(2)).Length()) * 0.975f, Off = (Top - Foot).Flat();
		return Top.Y - Foot.Y - std::sqrt(std::max(0.f, Long * Long - Off * Off));
	}

	/// Four pieces from the top joint to the hoof. The lowest long bone goes along with the leg; the two above it bend.
	void Beast::Bend(int L)
	{
		const auto& B = F.Leg[L];
		const auto At = [&](int I) { return F.Bones[B[I]].At; };
		const int Above = F.Bones[B[0]].Parent;
		const Place Joint{Now[Above].R, Now[Above] * (At(0) - F.Bones[Above].At)};
		const bool bFore = L < 2;
		const Vec Toe = Home(L), Foot = Soles[L] + Yawed(Feet[L].Yaw) * (Nod(Feet[L].Heel) * (At(3) - Toe));
		Vec To = Joint.Back() * (Foot + Vec{0, Rested(0, (bFore ? LiesOf(K).Half.Front : LiesOf(K).Half.Back).Up, (bFore ? LiesOf(K).Low.Front : LiesOf(K).Low.Back).Up), 0});
		const Vec Still = At(3) - At(0);
		const float Out = std::atan2(To.X, -To.Y) - std::atan2(Still.X, -Still.Y);
		const Quat Sideways = Quat::Round({0, 0, 1}, Clamp(Out, -0.6f, 0.6f));
		To = Sideways.Back() * To;

		struct Flat { float Z, Y; };
		const auto Of_ = [&](int I) { const Vec V = At(I + 1) - At(I); return Flat{V.Z, V.Y}; };
		const Flat Bone[3] = {Of_(0), Of_(1), Of_(2)};
		float Long[3], Hung[3];
		for (int I = 0; I < 3; ++I) { Long[I] = std::hypot(Bone[I].Z, Bone[I].Y); Hung[I] = Hangs(Bone[I].Z, Bone[I].Y); }
		const float Line = Hangs(To.Z, To.Y);
		const float Swings = Line - Hangs(Still.Z, Still.Y);
		// In the air a front foot folds back under the knee, a hind one trails a little.
		const float Folds = Clamp(Feet[L].Up / (0.24f * F.Hip), 0, 1.2f) * (bFore ? 1.25f : 0.35f);
		const Lies Lying_ = LiesOf(K);
		const Limb Half_ = bFore ? Lying_.Half.Front : Lying_.Half.Back, Low_ = bFore ? Lying_.Low.Front : Lying_.Low.Back;
		const float Wanted = Rested(Hung[2] + Swings * (bFore ? 0.8f : 0.95f) - Folds, Half_.Lower, Low_.Lower);
		const auto Upper = [&](float Lower) { return Flat{To.Z - Long[2] * std::sin(Lower), To.Y + Long[2] * std::cos(Lower)}; };
		const auto Far = [&](float Lower) { const Flat C = Upper(Lower); return std::hypot(C.Z, C.Y); };
		const float Most = (Long[0] + Long[1]) * 0.995f, Least = std::abs(Long[0] - Long[1]) + 0.12f * (Long[0] + Long[1]);
		float Lower = Wanted;
		if (Far(Lower) > Most)
		{
			// The straighter, the farther it reaches.
			float A = 0, C = 1;
			for (int I = 0; I < 9; ++I)
			{
				const float Half = (A + C) / 2;
				(Far(Mix(Wanted, Line, Half)) > Most ? A : C) = Half;
			}
			Lower = Mix(Wanted, Line, C);
		}
		const Flat C = Upper(Lower);
		const float Reach_ = Clamp(std::hypot(C.Z, C.Y), Least, Most);
		// An elbow points back, a knee of the hind leg forward.
		const float Corner = std::acos(Clamp((Long[0] * Long[0] + Reach_ * Reach_ - Long[1] * Long[1]) / (2 * Long[0] * Reach_), -1, 1));
		const float First = Hangs(C.Z, C.Y) + (bFore ? -Corner : Corner);
		const Flat Knee{Long[0] * std::sin(First), -Long[0] * std::cos(First)}, End{Reach_ * std::sin(Hangs(C.Z, C.Y)), -Reach_ * std::cos(Hangs(C.Z, C.Y))};
		const float Second = Hangs(End.Z - Knee.Z, End.Y - Knee.Y);
		const float Turn[3] = {First - Hung[0], Second - Hung[1], Lower - Hung[2]};
		Place Is = Joint;
		for (int I = 0; I < 4; ++I)
		{
			if (I > 0) { Is.P = Is * (At(I) - At(I - 1)); }
			// A limp leg hangs as it is, a little bent.
			const float Limp = Smooth(0, 0.5f, Down), Slack = (bFore ? (I == 0 ? 0.25f : -0.35f) : (I == 0 ? 0.30f : -0.25f)) * (L % 2 ? 1.f : 0.6f);
			if (I < 3) { Is.R = Joint.R * Quat{}.To(Sideways * Nod(-Turn[I]), 1 - Limp) * Nod(-Slack * Limp); }
			else { Is.R = Yawed(Feet[L].Yaw) * Nod(Feet[L].Heel + Rested(0, Half_.Hoof, Low_.Hoof)); if (Limp > 0) { Is.R = Is.R.To(Now[B[2]].R * Nod(0.4f), Limp); } }
			Now[B[I]] = Is;
		}
		if (L == 0 || F.Leg[0][0] < 0) { Slipped = L == 3 ? Slipped : 0; }
		if (Feet[L].bStands && Down <= 0) { Slipped = std::max(Slipped, (Is.P - Foot).Length()); }
	}
}
