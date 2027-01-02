#include "FFMoves.h"

#include <cstring>

namespace FFPerson
{
	const char* const ClipNames[ClipCount] = {"idle", "walk_slow", "walk", "walk_fast", "jog", "run", "air", "carry", "hold", "build",
	                                          "take", "crank", "gather", "craft", "chop", "mine", "door", "lever", "handle", "eat",
	                                          "drink", "bandage", "mount", "stoop", "dress", "draw", "stow", "whistle", "smith", "bite",
                                          "dig", "reap"};

	namespace
	{
		constexpr uint32_t MostBones = 250, MostClips = 100, MostPictures = 20000;
		/// What stands in for the clips from `Door` on.
		constexpr Clips Instead[ClipCount - Door] = {Take, Take, Take, Craft, Craft, Craft, Take, Gather, Craft, Take, Take, Craft, Build, Eat, Mine, Gather};
		const char* const KeyNames[Keys] = {"pelvis", "spine_01", "spine_02", "spine_03", "neck_01", "head", "hand_r", "hand_l"};
		const char* const LegNames[LegBones] = {"thigh", "calf", "foot", "ball"};
		const char* const ArmNames[ArmBones] = {"upperarm", "lowerarm", "hand"};
		const char* const Ends[2] = {"_l", "_r"};

		/// Reads on until something is missing or can't be, and then gives only zeros.
		struct Reader
		{
			const uint8_t* At;
			size_t Left;
			bool bGood = true;

			template <class T> T Take()
			{
				T V{};
				if (Left < sizeof(T)) { bGood = false; Left = 0; return V; }
				std::memcpy(&V, At, sizeof(T));
				At += sizeof(T);
				Left -= sizeof(T);
				return V;
			}
			float Number()
			{
				const float V = Take<float>();
				if (!(std::abs(V) < 1e6f)) { bGood = false; return 0; }
				return V;
			}
			std::string Text()
			{
				const size_t Long = Take<uint8_t>();
				if (Left < Long) { bGood = false; return {}; }
				std::string V(reinterpret_cast<const char*>(At), Long);
				At += Long;
				Left -= Long;
				return V;
			}
			Vec Spot() { const float X = Number(), Y = Number(); return {X, Y, Number()}; }
			Quat Turn()
			{
				const float X = Number(), Y = Number(), Z = Number();
				const Quat Q{X, Y, Z, Number()};
				if (std::abs(Q.Dot(Q) - 1) > 0.05f) { bGood = false; return {}; }
				return Q.Unit();
			}
		};
	}

	int Moves::Find(const std::string& Name) const
	{
		for (size_t I = 0; I < Bones.size(); ++I) { if (Bones[I].Name == Name) { return int(I); } }
		return -1;
	}

	int Moves::ClipOf(Does What)
	{
		constexpr int Of[int(Does::Many)] = {Idle, Build, Take, Crank, Hold, Gather, Craft, Build, Idle, Chop, Mine, // the pose climbs by itself
			Door, Lever, Handle, Eat, Drink, Bandage, Mount, Mount, Stoop, Dress, Draw, Stow, Whistle, Smith,
			Idle, Idle, // the arms alone strike at nothing or hold a rod, whatever the legs do
			Bite, Dig, Reap};
		return What < Does::Many ? Of[int(What)] : Idle;
	}

	bool Moves::Read(const uint8_t* Bytes, size_t Count, std::string& Why)
	{
		*this = Moves{};
		const auto No = [&](const std::string& Text) { Why = Text; *this = Moves{}; return false; };
		Reader In{Bytes, Count};
		if (Count < 16 || std::memcmp(Bytes, "FFMO", 4) != 0) { return No("not a file of movements"); }
		In.Take<uint32_t>();
		if (In.Take<uint32_t>() != 1) { return No("another version of the file"); }
		const uint32_t BoneCount = In.Take<uint32_t>(), Listed = In.Take<uint32_t>();
		if (BoneCount == 0 || BoneCount > MostBones || Listed > MostClips) { return No("too many or no bones or clips"); }
		for (uint32_t I = 0; I < BoneCount && In.bGood; ++I)
		{
			Bone One;
			One.Name = In.Text();
			One.Parent = In.Take<int32_t>();
			One.Rest.R = In.Turn();
			One.Rest.P = In.Spot();
			if (One.Parent < -1 || One.Parent >= int(I) || (One.Parent < 0 && I > 0) || Find(One.Name) >= 0) { return No("bone " + One.Name + " is out of order"); }
			Bones.push_back(One);
		}
		for (uint32_t N = 0; N < Listed && In.bGood; ++N)
		{
			const std::string Name = In.Text();
			Clip One;
			const uint32_t Pictures = In.Take<uint32_t>();
			One.Rate = In.Number();
			One.bLoop = In.Take<uint32_t>() != 0;
			One.Forward = In.Number();
			One.Left = In.Number();
			One.Mark = In.Number();
			In.Take<uint32_t>(); // which part it is meant for; the pose decides that by what the legs do
			const size_t Size = size_t(Pictures) * (BoneCount * 16 + 13);
			if (!In.bGood || Pictures == 0 || Pictures > MostPictures || One.Rate < 1 || In.Left < Size) { return No("clip " + Name + " is cut off or wrong"); }
			for (size_t I = 0; I < size_t(Pictures) * BoneCount; ++I) { One.Turns.push_back(In.Turn()); }
			for (uint32_t I = 0; I < Pictures; ++I) { One.Hips.push_back(In.Spot()); }
			for (uint32_t I = 0; I < Pictures; ++I) { One.Feet.push_back(In.Take<uint8_t>()); }
			One.Pictures = int(Pictures);
			if (One.bLoop && Pictures > 1)
			{
				// Some programs write the first picture again at the end. Shown twice, it would stop for a moment.
				bool bAgain = (One.Hips.front() - One.Hips.back()).Length() < 1e-5f;
				for (uint32_t B = 0; B < BoneCount && bAgain; ++B)
				{
					bAgain = std::abs(One.Turns[B].Dot(One.Turns[(Pictures - 1) * BoneCount + B])) > 1 - 1e-7f;
				}
				One.Pictures -= bAgain;
			}
			for (int K = 0; K < ClipCount; ++K) { if (Name == ClipNames[K]) { Clips[K] = std::move(One); break; } }
		}
		if (!In.bGood || In.Left) { return No("the file is cut off or too long"); }

		for (int K = Door; K < ClipCount; ++K)
		{
			if (Clips[K].Pictures == 0) { Clips[K] = Clips[Instead[K - Door]]; }
		}
		for (int K = 0; K < ClipCount; ++K)
		{
			if (Clips[K].Pictures == 0) { return No(std::string("clip ") + ClipNames[K] + " is missing"); }
			if (K > WalkSlow && K <= Run && Clips[K].Forward <= Clips[K - 1].Forward) { return No(std::string(ClipNames[K]) + " is not faster than the walk before it"); }
		}
		if (Clips[WalkSlow].Forward <= 0) { return No("walk_slow has no speed"); }

		KeyOf.assign(Bones.size(), -1);
		Above.assign(Bones.size(), 0);
		for (int K = 0; K < Keys; ++K)
		{
			KeyBone[K] = Find(KeyNames[K]);
			if (KeyBone[K] < 0) { return No(std::string("bone ") + KeyNames[K] + " is missing"); }
			KeyOf[KeyBone[K]] = int8_t(K);
		}
		if (Bones[KeyBone[Pelvis]].Parent < 0) { return No("the pelvis stands on nothing"); }
		std::vector<uint8_t> OnLeg(Bones.size(), 0);
		for (int Side = 0; Side < 2; ++Side)
		{
			for (int K = 0; K < LegBones; ++K)
			{
				const int B = Leg[Side][K] = Find(std::string(LegNames[K]) + Ends[Side]);
				if (B < 0 || Bones[B].Parent != (K == 0 ? KeyBone[Pelvis] : Leg[Side][K - 1])) { return No("a leg is not as it should be"); }
				OnLeg[B] = 2;
			}
			for (int K = 0; K < ArmBones; ++K)
			{
				const int B = Arm[Side][K] = Find(std::string(ArmNames[K]) + Ends[Side]);
				if (B < 0 || (K > 0 && Bones[B].Parent != Arm[Side][K - 1])) { return No("an arm is not as it should be"); }
			}
			for (int K = 0; K < 2; ++K) { Apron[Side][K] = Find("apron_0" + std::to_string(K + 1) + Ends[Side]); }
			if (Apron[Side][0] >= 0 && (Bones[Apron[Side][0]].Parent != KeyBone[Pelvis] || Apron[Side][1] < 0 || Bones[Apron[Side][1]].Parent != Apron[Side][0]))
			{
				return No("the apron is not as it should be");
			}
		}
		for (size_t B = 0; B < Bones.size(); ++B)
		{
			const int P = Bones[B].Parent;
			Rest.push_back(P < 0 ? Bones[B].Rest : Rest[P] * Bones[B].Rest);
			Above[B] = int(B) == KeyBone[Spine1] || (P >= 0 && Above[P]);
			for (int Side = 0; Side < 2; ++Side)
			{
				if (int(B) == Arm[Side][UpperArm] || std::find(OnArm[Side].begin(), OnArm[Side].end(), P) != OnArm[Side].end()) { OnArm[Side].push_back(int(B)); }
			}
			if (P >= 0 && OnLeg[P] && !OnLeg[B]) { OnLeg[B] = 1; OnLegs.push_back(int(B)); }
		}

		for (int K = 0; K < ClipCount; ++K) { HandsAt[K] = Mean(Clips[K], KeyBone[HandL]).To(Mean(Clips[K], KeyBone[HandR]), 0.5f); }

		const Place& Palm = Rest[KeyBone[HandR]];
		const int Index = Find("index_01_r"), Middle = Find("middle_01_r"), Little = Find("pinky_01_r");
		if (Index < 0 || Middle < 0 || Little < 0) { return No("the right hand has no fingers"); }
		const Vec Along = (Rest[Middle].P - Palm.P).Unit(), Across = (Rest[Index].P - Rest[Little].P).Beside(Along).Unit();
		const Vec Out = Across.Cross(Along);
		Grip = Palm.Back() * Place{Quat::Of(Across, Along, Out), Palm.P + Along * 0.088f + Out * 0.030f};
		return true;
	}

	void Moves::At(const Clip& From, double Seconds, std::vector<Quat>& Turns, Vec& Hip) const
	{
		const int Last = From.Pictures - 1, Row = int(Bones.size());
		double Spot = std::max(0.0, Seconds * From.Rate);
		if (From.bLoop) { Spot = std::fmod(Spot, double(From.Pictures)); }
		else { Spot = std::min(Spot, double(Last)); }
		const int A = std::min(int(Spot), Last), B = From.bLoop ? (A + 1) % From.Pictures : std::min(A + 1, Last);
		const float T = float(Spot - A);
		for (int I = 0; I < Row; ++I) { Turns[I] = From.Turns[size_t(A) * Row + I].To(From.Turns[size_t(B) * Row + I], T); }
		Hip = From.Hips[A].To(From.Hips[B], T);
	}

	int Moves::Blows(Does What, double Seconds) const
	{
		const Clip& Is = Clips[ClipOf(What)];
		if (Is.Mark < 0 || Seconds < Is.Mark) { return 0; }
		return Is.bLoop ? 1 + int((Seconds - Is.Mark) / Is.Seconds()) : 1;
	}

	Vec Moves::Mean(const Clip& Is, int Of) const
	{
		std::vector<Quat> Turns(Bones.size());
		Vec Sum, Hip;
		for (int I = 0; I < Is.Pictures; ++I)
		{
			At(Is, I / Is.Rate, Turns, Hip);
			Place Now;
			for (int B = Of; B >= 0; B = Bones[B].Parent) { Now = Place{Turns[B], B == KeyBone[Pelvis] ? Hip : Bones[B].Rest.P} * Now; }
			Sum += Now.P;
		}
		return Sum * (1.f / Is.Pictures);
	}

	Place Moves::GripOf(int Side) const
	{
		if (Side == 1) { return Grip; }
		const Quat Right = Rest[Arm[1][Wrist]].R, Left = Rest[Arm[0][Wrist]].R.Back();
		const auto Mirrored = [&](Vec V) { const Vec In = Right * V; return Left * Vec{-In.X, In.Y, In.Z}; };
		const Vec X = Mirrored(Grip.R * Vec{1, 0, 0}), Y = Mirrored(Grip.R * Vec{0, 1, 0});
		return {Quat::Of(X, Y, X.Cross(Y)), Mirrored(Grip.P)};
	}

	Place Moves::Strapped(const std::vector<Place>& Now) const
	{
		const Place Is = Now[KeyBone[HandL]] * GripOf(0);
		const Vec Along = Is.R * Vec{1, 0, 0}, Out = Is.R * Vec{0, 1, 0};
		return {Quat::Of(Along.Cross(Out), Along, Out), Is.P};
	}

	Place Moves::Nocked(const std::vector<Place>& Now) const
	{
		const Vec From = (Now[KeyBone[HandL]] * GripOf(0)).P, Ahead = Held(Now).P - From;
		const Vec Along = Ahead.Length() > 0.01f ? Ahead.Unit() : Vec{0, 0, 1};
		const Vec Level = std::abs(Along.Y) < 0.95f ? Up.Beside(Along).Unit() : Vec{1, 0, 0}.Beside(Along).Unit();
		return {Quat::Of(Along.Cross(Level), Along, Level), From};
	}

	Place Moves::HeldInBoth(const std::vector<Place>& Now) const
	{
		const Place &Left = Now[KeyBone[HandL]], &Right = Now[KeyBone[HandR]];
		const Vec Across = (Left.P - Right.P).Beside(Up).Unit();
		if (Across.Length() < 0.5f) { return {{}, Left.P.To(Right.P, 0.5f)}; }
		return {Quat::Of(Across, Up, Across.Cross(Up)), Left.P.To(Right.P, 0.5f)};
	}

	float Moves::Below(Does What) const
	{
		const Clip& Is = Clips[ClipOf(What)];
		const Vec Off = Mean(Is, KeyBone[HandR]) - Mean(Is, KeyBone[Head]) - EyesAt;
		return std::atan2(-Off.Y, std::max(Off.Z, 0.05f));
	}
}
