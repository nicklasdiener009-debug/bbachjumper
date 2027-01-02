#pragma once
// Ways that a made-up player goes before the camera, always the same, to film how bodies move: -FFRoutes=NAME, see
// AFFPeople::AddWalkers. Speeds change at once, as in the rules. Plain C++, tested without the engine.
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <vector>

#include "FFMoves.h"

namespace FFPerson
{
	struct Leg
	{
		float Seconds, Forward = 0, Left = 0, Turning = 0; // the body's own metres a second, radians a second to the left
		float Size = 1;                                    // what the body comes to in the course of this part
		bool bEats = false;                                // a Millcap Bite, at the beginning of it
	};

	/// An eight round one post, every speed, and stops and turns back out of each step.
	inline const std::vector<Leg> Eight = {{0.8f}, {7.18f, 1.4f, 0, 0.875f}, {7.18f, 1.4f, 0, -0.875f}, {0.8f},
		{2, 0.7f}, {2, 1.4f}, {1.5f, 2.2f}, {1, 4}, {1}, {0.25f, 0, 0, 12.566f}, {0.5f}, {1.4f, 7}, {1}, {0.25f, 0, 0, 12.566f}, {0.5f},
		{1, 4}, {1, -4}, {1.15f, 4}, {1.15f, -4}, {1}};
	/// The short touches of a key or a stick, sidesteps, and turns in one place and on the way.
	inline const std::vector<Leg> Taps = {{0.8f}, {0.034f, 4}, {0.7f}, {0.034f, 0, 4}, {0.7f}, {0.034f, -4}, {0.7f}, {0.034f, 0, -4}, {0.7f},
		{0.1f, 4}, {0.7f}, {0.1f, 0, 4}, {0.7f}, {0.1f, -4}, {0.7f}, {0.1f, 0, -4}, {0.7f}, {2.5f, 0.35f}, {0.5f}, {1, 2.83f, 2.83f}, {1, 2.83f, -2.83f}, {0.6f},
		{0.9f, 0, 4}, {0.9f, 0, -4}, {0.8f}, {0.15f, 0, 0, 10.472f}, {1}, {0.25f, 0, 0, 12.566f}, {1}, {0.15f, 0, 0, 10.472f}, {0.8f}, {0.7f, 4}, {0.1f, 4, 0, 15.708f}, {0.7f, 4}, {0.2f, 4, 0, 15.708f}, {0.7f, 4}, {1}};
	/// Eats a bite, goes about small, and grows again; then the same on the way.
	inline const std::vector<Leg> Sizes = {{1}, {0.8f, 0, 0, 0, 1, true}, {1.7f, 0, 0, 0, 1.f / 12}, {4, 2.2f, 0, 0, 1.f / 12}, {1, 0, 0, 0, 1.f / 12}, {1.5f}, {1, 2.2f},
		{0.8f, 2.2f, 0, 0, 1, true}, {1.5f, 2.2f, 0, 0, 1.f / 12}, {1.2f, 2.2f}, {1}};

	/// Somebody on such a way: x north and z east, in metres of the world, from where they began.
	struct Walker
	{
		double X = 0, Z = 0, Size = 1;
		float Yaw = 0;          // 0 looks along z
		double Ate = -1;        // when the last bite began, seconds since the beginning
		bool bMoves = false;

		/// Where they are after so many seconds. Goes on from the last time, in steps that never change.
		void Go(const std::vector<Leg>& Way, double Until)
		{
			for (; (Count + 1) * Step_ <= Until; ++Count)
			{
				while (At < Way.size() && In >= Way[At].Seconds - 1e-4)
				{
					In -= Way[At].Seconds;
					From = Way[At].Size;
					++At;
					bMoves = false;
				}
				if (At >= Way.size()) { return; }
				const Leg& Is = Way[At];
				if (Is.bEats && In < Step_) { Ate = Count * Step_; }
				In += Step_;
				const double Done = std::min(1.0, In / 0.45);
				Size = From * std::pow(Is.Size / From, Done * Done * (3 - 2 * Done));
				const Vec V = Yawed(Yaw) * Vec{Is.Left, 0, Is.Forward};
				bMoves = V.Flat() > 0;
				X += V.X * Size * Step_;
				Z += V.Z * Size * Step_;
				Yaw = Wrap(Yaw + Is.Turning * float(Step_));
			}
		}

	private:
		static constexpr double Step_ = 1.0 / 240;
		int Count = 0;
		size_t At = 0;
		double In = 0, From = 1;
	};
}
