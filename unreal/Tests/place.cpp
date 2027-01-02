// Tests FFPlace.h without the engine. Run by Make/test_make.py.
#include "FFPlace.h"

#include <cstdio>
#include <initializer_list>

using namespace FFPlace;

static int Wrong = 0;
static void Check(bool Good, const char* What)
{
	if (!Good)
	{
		std::printf("wrong: %s\n", What);
		++Wrong;
	}
}

int main()
{
	const Cm Middle = Yard();
	Check(Middle.X == 204000 && Middle.Y == 176960 && Middle.Z == 11400, "the yard's middle");
	for (uint32_t I = 0; I < 65536; ++I)
	{
		Check(Turn(Yaw(I)) == I, "a turn there and back");
	}
	Check(Turn(-90) == 49152 && Turn(450) == 16384, "turns beyond one round");

	// In a world with a scale what is built comes closer together, and the land stays as it is.
	WorldScale = 12.0;
	const Cm Small = FromMillimetres(12000, 2400, 24000), Same = FromMetres(12, 2.4, 24), Ground = FromLand(1, 0.2, 2);
	Check(Small.X == 200 && Small.Y == 100 && Small.Z == 20, "millimetres in a world with a scale");
	Check(std::abs(Same.X - Ground.X) + std::abs(Same.Y - Ground.Y) + std::abs(Same.Z - Ground.Z) < 1e-9, "metres in such a world");
	Check(Steps(Small.X) == 24000 && Steps(-100.0) == -12000, "and back to steps");
	Check(Yard().X == 204000 && std::abs(Built() * 12.0 - 1.0) < 1e-12, "the land and the size of what is built");
	WorldScale = 1.0;
	Check(Steps(20.0) == 200 && Built() == 1.0, "a world without one");

	// Turning a model and then placing it is the same as placing it and then turning it.
	for (const char Axis : {'x', 'y', 'z'})
	{
		for (double T = -3.0; T < 3.0; T += 0.7)
		{
			const int A = Axis - 'x', B = (A + 1) % 3, C = (A + 2) % 3;
			const double P[3] = {1, 2, 3};
			double Q[3];
			Q[A] = P[A];
			Q[B] = std::cos(T) * P[B] - std::sin(T) * P[C];
			Q[C] = std::sin(T) * P[B] + std::cos(T) * P[C];
			const Cm Want = FromModel(Q[0], Q[1], Q[2]), From = FromModel(P[0], P[1], P[2]);
			const Spin S = FromModelAxis(Axis);
			const double U = T * S.Sign, K[3] = {S.Axis.X, S.Axis.Y, S.Axis.Z};
			const double V[3] = {From.X, From.Y, From.Z}, W[3] = {Want.X, Want.Y, Want.Z};
			const double Dot = K[0] * V[0] + K[1] * V[1] + K[2] * V[2];
			for (int I = 0; I < 3; ++I)
			{
				const int J = (I + 1) % 3, L = (I + 2) % 3;
				const double Got = V[I] * std::cos(U) + (K[J] * V[L] - K[L] * V[J]) * std::sin(U) + K[I] * Dot * (1 - std::cos(U));
				Check(std::fabs(Got - W[I]) < 1e-6, "turning a model");
			}
		}
	}
	return Wrong == 0 ? 0 : 1;
}
