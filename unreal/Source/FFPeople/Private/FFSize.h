#pragma once
// How large a body is drawn, and the space that its pose is worked out in. A pose knows only the body's own metres: somebody
// who ate a Millcap Bite walks with the same steps as before, in a world that is so many times larger.
// Plain C++, tested without the engine (unreal/Make/test_people.py).
#include <cmath>
#include <cstdint>

#include "FFPlace.h"

namespace FFPerson
{
	/// 1 for a tall body, less for a small one and on the way between them. Older libraries know only tall ones.
	template <class Body> double SizeOf(const Body& Is)
	{
		if constexpr (requires { Is.body; }) { return Is.body > 0 ? double(Is.body) : 1.0; }
		else { return 1.0; }
	}

	template <class Body> void SetSize(Body& Is, double Size)
	{
		if constexpr (requires { Is.body; }) { Is.body = float(Size); }
	}

	/// Unreal's metres in 1000 steps of the simulation. Only FFPlace.h knows the scale of the world.
	inline double Metre() { return FFPlace::FromMetres(1, 0, 0).Y / 100.0; }
	/// Steps of the simulation in so many of Unreal's metres.
	inline int32_t Steps(double Metres) { return int32_t(std::llround(Metres / Metre() * 1000.0)); }

	/// Unreal's metres (x north, y up, z east) to the body's own and back. Far from the middle of the map a body that changes
	/// its size would seem to run for miles there, so the point of its feet stays what it is.
	struct BodySpace
	{
		double From[3] = {}, Size[3] = {1, 1, 1};

		/// From now on so wide and so tall, about these feet.
		void Be(const double (&Feet)[3], double Wide, double Tall)
		{
			const double New[3] = {Wide, Tall, Wide};
			for (int K = 0; K < 3; ++K)
			{
				if (New[K] != Size[K]) { From[K] = Feet[K] - To(K, Feet[K]) * New[K]; }
				Size[K] = New[K];
			}
		}
		double To(int K, double At) const { return (At - From[K]) / Size[K]; }
		double Back(int K, double At) const { return From[K] + At * Size[K]; }
	};
}
