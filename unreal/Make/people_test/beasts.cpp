// Animals at every gait, on level land and slopes, turning, stopping, falling: do feet stand, do legs reach, does nothing jump?
//   beasts BONES           one line of numbers for each animal, as json
//   beasts BONES rest [KIND] lying down and getting up: numbers, or the poses of one kind
//   beasts BONES film KIND the poses of a short scene, for pictures: per picture and bone turn and place in the world
// BONES: for each kind "name count" and lines "bone parent x y z".
#include <cstdio>
#include <cstring>
#include <fstream>

#include "FFBeast.h"

using namespace FFBeast;
using FFPerson::Pi;

namespace
{
	/// A path with everything in it: stands, walks, trots, gallops, a curve, stands and looks, walks back.
	struct Walker
	{
		double X = 5000, Z = -3000;
		float Yaw = 0.4f, Speed = 0, Clock = 0, Hip = 1;
		void Go(float Time)
		{
			static constexpr float Until[] = {1, 5, 6, 10, 12, 16, 19, 23, 26, 30}, Fast[] = {0, 0.9f, 0.9f, 2.6f, 2.6f, 6.0f, 6.0f, 0, 0.7f, 0}, Turns[] = {0, 0, 0.8f, 0, 0.7f, 0, 0.5f, 0, -0.9f, 0};
			int I = 0;
			while (I < 9 && Clock > Until[I]) { ++I; }
			const float To = Fast[I] * std::sqrt(Hip);
			Speed += FFPerson::Clamp(To - Speed, -7 * Time, 4 * Time);
			Yaw += Turns[I] * Time * (Clock > 21 && Clock < 22 ? 0 : 1);
			X += std::sin(Yaw) * Speed * Time;
			Z += std::cos(Yaw) * Speed * Time;
			Clock += Time;
		}
	};
}

namespace
{
	/// Stands, lies down, gets up halfway, lies down, gets up and walks off. As film: the poses. Else one line of numbers.
	void Rest(const Frame& F, Kind What, bool bFilm, bool bFirst)
	{
		Beast B(F, What, 5);
		const auto Land = [](double, double) { return 0.f; };
		const float Time = 1 / (bFilm ? 30.f : 60.f);
		float Off = 0, Sinks = 0, Jumps = 0, Lowest = 9, After = 0, Mouth = 9;
		double Z = 0;
		std::vector<Place> Before;
		for (float Clock = 0; Clock < 15; Clock += Time)
		{
			Seen S;
			Z += Clock > 13.5f ? 0.5 * Time : 0;
			S.Z = Z;
			S.Seconds = Time;
			S.Rest = Clock < 1 ? 0.f : Clock < 6 ? 1.f : Clock < 8 ? 0.5f : Clock < 10 ? 1.f : 0.f;
			S.bAlert = Clock > 6 && Clock < 8;
			S.LookAt = 0.7f;
			S.Graze = (What == Kind::Dog || What == Kind::Clockhound) && Clock > 3 && Clock < 6 ? 0.75f : 0.f; // it sleeps with its head down
			B.Step(S, Land);
			if (bFilm)
			{
				for (const Place& O : B.Now) { std::printf("%.4f %.4f %.4f %.4f %.4f %.4f %.4f ", O.R.X, O.R.Y, O.R.Z, O.R.W, O.P.X, O.P.Y, O.P.Z + Z); }
				std::printf("\n");
				continue;
			}
			for (size_t K = 0; K < B.Now.size(); ++K)
			{
				Sinks = std::max(Sinks, -B.Now[K].P.Y / F.Hip);
				if (!Before.empty()) { Jumps = std::max(Jumps, (B.Now[K].P - Before[K].P).Length() / Time / F.Hip); }
			}
			for (size_t L = 0; L < 4; ++L)
			{
				if (F.Leg[L][0] < 0 || Clock > 13) { continue; }
				const Vec At = F.Bones[size_t(F.Leg[L][3])].At, Is = B.Now[size_t(F.Leg[L][3])].P;
				Off = std::max(Off, (Is - (B.Soles[L] + Vec{0, At.Y, -0.35f * At.Y})).Length() / F.Hip);
			}
			const float High = B.Now[size_t(F.Is[Body])].P.Y / F.Bones[size_t(F.Is[Body])].At.Y;
			Mouth = std::min(Mouth, (B.Now[size_t(F.Is[Head])] * Vec{0, -0.06f, 0.20f}).Y / F.Hip);
			if (Clock > 9.8f && Clock < 10) { Lowest = High; }
			if (Clock > 13 && Clock < 13.4f) { After = High; }
			Before = B.Now;
		}
		if (!bFilm) { std::printf("%s{\"name\": \"%s\", \"off\": %.4f, \"sinks\": %.4f, \"jumps\": %.2f, \"lies\": %.3f, \"after\": %.3f, \"mouth\": %.3f}", bFirst ? "" : ", ", Names[int(What)], Off, Sinks, Jumps, Lowest, After, Mouth); }
	}
}

/// A wolf that stops before somebody shows within a third of a second that it will bite: body and head go down, all four
/// feet stay where they stand, and it gets up again.
static int Leaps(const Frame& F, bool bFilm)
{
	Beast B(F, Kind::Wolf, 5);
	float Stood = 0, Stooped = 0, Slips = 0, Head_ = 0, HeadLow = 0;
	for (float Clock = 0; Clock < 4; Clock += 1 / 60.f)
	{
		Seen S;
		S.Seconds = 1 / 60.f;
		S.Growls = Clock > 1 && Clock < 2 ? 1.f : 0.f;
		B.Step(S, {});
		const float High = B.Now[size_t(F.Is[Body])].P.Y / F.Hip, Skull = B.Now[size_t(F.Is[Head])].P.Y / F.Hip;
		if (Clock < 1) { Stood = High; Head_ = Skull; }
		if (Clock > 1.33f && Stooped == 0) { Stooped = High; HeadLow = Skull; }
		Slips = std::max(Slips, B.Slipped / F.Hip);
		if (bFilm && (std::abs(Clock - 0.9f) < 1 / 120.f || std::abs(Clock - 1.35f) < 1 / 120.f || std::abs(Clock - 1.6f) < 1 / 120.f))
		{
			for (const Place& O : B.Now) { std::printf("%.4f %.4f %.4f %.4f %.4f %.4f %.4f ", O.R.X, O.R.Y, O.R.Z, O.R.W, O.P.X, O.P.Y, O.P.Z); }
			std::printf("\n");
		}
		if (Clock > 3.9f && std::abs(High - Stood) > 0.03f) { std::fprintf(stderr, "the wolf stays down\n"); return 1; }
	}
	if (Stood - Stooped < 0.10f || Head_ - HeadLow < 0.25f || Slips > 0.02f)
	{
		std::fprintf(stderr, "the wolf doesn't crouch: body %f lower, head %f, feet off by %f of its height\n", Stood - Stooped, Head_ - HeadLow, Slips);
		return 1;
	}
	return 0;
}

/// The goose stands, rises, flies ten metres a second over land that falls away, comes down and stands again.
int Flies(const Frame& F, bool bFilm)
{
	Beast B(F, Kind::WildGoose, 5);
	std::vector<Place> Before;
	float Spins = 0, High = 0, Low = 9, Out = 0, Way = 0;
	const auto Land = [](double, double) { return 0.f; };
	for (int P = 0; P < 8 * 60; ++P)
	{
		const float Clock = float(P) / 60, Up = std::clamp(std::min(Clock - 1, 6 - Clock) * 2, 0.f, 3.f);
		Seen S;
		S.Seconds = 1 / 60.f;
		S.bFlies = Up > 0.05f;
		Way += Up > 0 ? 10 / 60.f : 0.f;
		S.Z = Way;
		S.Y = Up;
		B.Step(S, S.bFlies ? Ground() : Ground(Land));
		const auto At = [&](Trunk T) { return B.Now[size_t(F.Is[T])].P; };
		if (P > 0)
		{
			for (size_t K = 1; K < B.Now.size(); ++K)
			{
				const size_t Of = size_t(F.Bones[K].Parent);
				Spins = std::max(Spins, ((B.Now[Of].R.Back() * B.Now[K].R) * (Before[Of].R.Back() * Before[K].R).Back()).Turned().Length() / S.Seconds);
				if (!(std::abs(B.Now[K].P.Z - At(Body).Z) < 1)) { std::fprintf(stderr, "%s stays behind\n", F.Bones[K].Name.c_str()); return 1; }
			}
		}
		Before = B.Now;
		if (Clock > 3 && Clock < 5)
		{
			High = std::max(High, At(TipL).Y - At(WingL).Y);
			Low = std::min(Low, At(TipL).Y - At(WingL).Y);
			Out = std::max(Out, At(TipL).X - At(TipR).X);
			if (B.Spread < 1 || At(Head).Z - At(Body).Z < 0.4f || At(Head).Y - At(Body).Y > 0.2f) { std::fprintf(stderr, "it doesn't stretch out\n"); return 1; }
			for (const auto& Leg : F.Leg)
			{
				if (Leg[0] >= 0 && B.Now[size_t(Leg[3])].P.Z > At(Body).Z) { std::fprintf(stderr, "its legs hang\n"); return 1; }
			}
		}
		if (bFilm && P % 4 == 0)
		{
			for (const Place& O : B.Now) { std::printf("%.4f %.4f %.4f %.4f %.4f %.4f %.4f ", O.R.X, O.R.Y, O.R.Z, O.R.W, O.P.X, O.P.Y, O.P.Z); }
			std::printf("%.4f\n", B.Spread);
		}
	}
	if (Spins > 90 || High < 0.1f || Low > -0.1f || Out < 0.7f || B.Spread > 0 || B.Slipped > 0.02f * F.Hip)
	{
		std::fprintf(stderr, "joints %.1f a second, wings %.2f to %.2f, %.2f across, %.2f left open, feet off by %.3f\n", double(Spins), double(Low), double(High), double(Out), double(B.Spread), double(B.Slipped));
		return 1;
	}
	return 0;
}

int main(int Count, char** Args)
{
	std::ifstream File(Args[1]);
	Frame Frames[int(Kind::Many)];
	for (int I = 0; I < int(Kind::Many); ++I)
	{
		std::string Name;
		int Many = 0;
		File >> Name >> Many;
		std::vector<Bone> Bones(static_cast<size_t>(Many));
		for (Bone& One : Bones) { File >> One.Name >> One.Parent >> One.At.X >> One.At.Y >> One.At.Z; }
		if (Name != Names[I] || !Frames[I].Read(Bones)) { std::fprintf(stderr, "%s: no skeleton of ours\n", Name.c_str()); return 2; }
	}
	if (Count > 2 && !std::strcmp(Args[2], "leaps")) { return Leaps(Frames[int(Kind::Wolf)], Count > 3); }
	if (Count > 2 && !std::strcmp(Args[2], "flies")) { return Flies(Frames[int(Kind::WildGoose)], Count > 3); }
	if (Count > 2 && !std::strcmp(Args[2], "rest"))
	{
		if (Count < 4) { std::printf("["); }
		for (const Kind One : {Kind::Sheep, Kind::Dog, Kind::Goose, Kind::Clockhound})
		{
			if (Count < 4 || !std::strcmp(Args[3], Names[int(One)])) { Rest(Frames[int(One)], One, Count > 3, One == Kind::Sheep); }
		}
		if (Count < 4) { std::printf("]\n"); }
		return 0;
	}
	const bool bFilm = Count > 3 && !std::strcmp(Args[2], "film");
	if (!bFilm) { std::printf("["); }
	for (int I = 0; I < int(Kind::Many); ++I)
	{
		if (bFilm && std::strcmp(Args[3], Names[I])) { continue; }
		const Frame& F = Frames[I];
		float Slides = 0, Slips = 0, Spins = 0, Sinks = 0, Airborne = 0, Stands = 0, Mouth = 9, Lies = 0;
		int Pictures = 0;
		for (const float Tilt : {0.f, 0.25f})
		{
			if (bFilm && Tilt > 0) { break; }
			const auto Land = [Tilt](double X, double Z) { return float(Tilt * 0.5 * (std::sin(X * 0.4) + std::cos(Z * 0.37)) / 0.4); };
			Beast B(F, Kind(I), 5);
			Walker W;
			W.Hip = F.Hip;
			std::vector<Place> Before;
			std::array<Vec, 4> Soles{};
			std::array<bool, 4> Stood{};
			const float Time = 1 / (bFilm ? 30.f : 60.f);
			for (int P = 0; W.Clock < (bFilm ? 33.f : 40.f); ++P, ++Pictures)
			{
				W.Go(Time);
				Seen S;
				S.X = W.X;
				S.Z = W.Z;
				S.Y = Land(W.X, W.Z);
				S.Yaw = W.Yaw;
				S.Seconds = Time;
				S.Graze = W.Clock > 28 ? 1.f : 0.f;
				S.bAlert = W.Clock > 20 && W.Clock < 23;
				S.LookAt = 0.9f;
				S.bFalls = W.Clock > (bFilm ? 31 : 36);
				B.Step(S, Land);
				if (bFilm)
				{
					const Place Me{FFPerson::Yawed(W.Yaw), {float(W.X - 5000), float(S.Y), float(W.Z + 3000)}};
					for (const Place& One : B.Now)
					{
						const Place O = Me * One;
						std::printf("%.4f %.4f %.4f %.4f %.4f %.4f %.4f ", O.R.X, O.R.Y, O.R.Z, O.R.W, O.P.X, O.P.Y, O.P.Z);
					}
					std::printf("\n");
					continue;
				}
				if (P > 0)
				{
					for (size_t K = 0; K < B.Now.size(); ++K)
					{
						// Beside the parent, or a turn of the whole body would count for every bone.
						const int Up = F.Bones[K].Parent;
						if (Up < 0 || F.Bones[K].Name.rfind("ear", 0) == 0) { continue; }
						const Quat A = B.Now[size_t(Up)].R.Back() * B.Now[K].R, O = Before[size_t(Up)].R.Back() * Before[K].R;
						Spins = std::max(Spins, (A * O.Back()).Turned().Length() / Time);
						if (!(B.Now[K].P.Length() < 50)) { std::fprintf(stderr, "%s: %s is nowhere\n", Names[I], F.Bones[K].Name.c_str()); return 3; }
					}
					int Up = 0;
					for (size_t L = 0; L < 4; ++L)
					{
						if (F.Leg[L][0] < 0) { continue; }
						if (B.Stands[L] && Stood[L]) { Slides = std::max(Slides, (B.Soles[L] - Soles[L]).Flat()); }
						Up += !B.Stands[L];
					}
					Airborne += W.Speed > 5 * std::sqrt(F.Hip) && Up == (F.Leg[0][0] < 0 ? 2 : 4);
					Slips = std::max(Slips, B.Slipped / F.Hip);
					if (W.Clock > 33 && W.Clock < 36) { Mouth = std::min(Mouth, B.Now[size_t(F.Is[Head])].P.Y / F.Hip); }
					if (W.Clock > 38) { Lies = std::max(Lies, B.Now[size_t(F.Is[Body])].P.Y / F.Hip); }
					for (const Place& One : B.Now) { Sinks = std::max(Sinks, Tilt > 0 ? 0 : -One.P.Y / F.Hip); }
					Stands += Up == 0;
				}
				Before = B.Now;
				Soles = B.Soles;
				Stood = B.Stands;
			}
		}
		if (!bFilm)
		{
			std::printf("%s{\"name\": \"%s\", \"slides\": %.4f, \"slips\": %.4f, \"spins\": %.1f, \"sinks\": %.3f, \"airborne\": %.0f, \"stands\": %.2f, \"head\": %.2f, \"lies\": %.2f}", I ? ",\n" : "", Names[I], double(Slides), double(Slips),
			            double(Spins), double(Sinks), double(Airborne), double(Stands / float(Pictures)), double(Mouth), double(Lies));
		}
	}
	if (!bFilm) { std::printf("]\n"); }
}
