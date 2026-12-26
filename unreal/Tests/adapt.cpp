// A computer that is too slow, that cools down, and one that would swing to and fro.
#include "FFAdapt.h"

#include <cmath>
#include <cstdio>

#define CHECK(What) if (!(What)) return std::printf("line %d: %s\n", __LINE__, #What), 1

/// A chip whose time follows the number of pixels: `Fixed` ms and `Each` ms for a full picture.
static float Time(const FFAdapt& A, float Fixed, float Each) { return Fixed + Each * A.Now * A.Now / 10000.f; }

int main()
{
	FFAdapt A;
	A.Begin(65);
	for (int i = 0; i < 100; ++i) CHECK(!A.Second(14.f));
	// Far too slow: down to the least, and no further.
	for (int i = 0; i < 30; ++i) A.Second(40.f);
	CHECK(A.Now == 65 * FFAdapt::Least);
	CHECK(!A.Second(40.f));
	// Cool again: back to what the level wants.
	for (int i = 0; i < 60; ++i) A.Second(9.f);
	CHECK(A.Now == 65);
	// It settles below the limit, and in ten minutes tries more pixels only now and then.
	A.Begin(65);
	int Changes = 0;
	for (int i = 0; i < 600; ++i) Changes += A.Second(Time(A, 4, 30));
	CHECK(Changes <= 25);
	CHECK(Time(A, 4, 30) <= FFAdapt::Slow);
	// Detail goes first and comes back last; a place that is fast enough with it keeps all its pixels.
	A.Begin(65, 3);
	for (int i = 0; i < 30; ++i) A.Second(20.f - 2.f * A.Eased);
	CHECK(A.Eased == 3 && A.Now == 65);
	for (int i = 0; i < 20; ++i) A.Second(30.f);
	CHECK(A.Eased == 3 && A.Now == 65 * FFAdapt::Least);
	for (int i = 0; i < 12; ++i) A.Second(9.f);
	CHECK(A.Eased == 3 && A.Now > 65 * FFAdapt::Least);
	for (int i = 0; i < 60; ++i) A.Second(9.f);
	CHECK(A.Eased == 0 && A.Now == 65);
	// A step that saves so much that the one before seems possible again is tried ever more seldom.
	A.Begin(65, 3);
	Changes = 0;
	for (int i = 0; i < 1800; ++i) Changes += A.Second(A.Eased ? 12.f : 18.f);
	CHECK(Changes <= 12);
	// But in an easy place it comes back soon.
	for (int i = 0; i < 10; ++i) A.Second(8.f);
	CHECK(A.Eased == 0);
	// Loading at the start and a slow second now and then change nothing.
	A.Begin(65, 3);
	for (int i = 0; i < FFAdapt::Loading; ++i) CHECK(!A.Second(45.f));
	for (int i = 0; i < 100; ++i) CHECK(!A.Second(i % 10 ? 14.f : 30.f));
	// A wider screen may go down to as many pixels as the usual one, a smaller one no further than its share.
	A.Begin(65);
	A.Width = 2560;
	for (int i = 0; i < 40; ++i) A.Second(40.f);
	CHECK(std::abs(A.Now * 2560 - 65 * FFAdapt::Least * 1920) < 1);
	A.Begin(65);
	A.Width = 1280;
	for (int i = 0; i < 40; ++i) A.Second(40.f);
	CHECK(A.Now == 65 * FFAdapt::Least);
	A.Width = FFAdapt::Usual;
	// A fine screen gets the drawn width its level names, as soon as the window is one, and never fewer than the least.
	A.Begin(65, 0, 1056);
	CHECK(A.Now == 65);
	CHECK(A.Fit(3200) && std::abs(A.Now - 33) < .01f);
	CHECK(!A.Fit(3200));
	for (int i = 0; i < 40; ++i) A.Second(40.f);
	CHECK(std::abs(A.Now * 3200 - 65 * FFAdapt::Least * 1920) < 1);
	for (int i = 0; i < 60; ++i) A.Second(9.f);
	CHECK(std::abs(A.Now - 33) < .01f);
	CHECK(A.Fit(FFAdapt::Usual) && A.Now == 65);
	A.Begin(65);
	CHECK(!A.Fit(3200));
	A.Width = FFAdapt::Usual;
	// The number of pixels that a player chose stays, on every window.
	A.Begin(80, 2, 0, true);
	CHECK(!A.Fit(3200));
	for (int i = 0; i < 40; ++i) A.Second(40.f);
	CHECK(A.Eased == 2 && A.Now == 80);
	A.Width = FFAdapt::Usual;
	// Without a measurement nothing happens.
	for (int i = 0; i < 60; ++i) CHECK(!A.Second(0.f));
	// A computer that is too slow with everything left away needs another level; a hitch now and then or a place that is
	// only a little slow doesn't say so.
	A.Begin(100, 1);
	for (int i = 0; i < 25; ++i) A.Second(40.f);
	CHECK(!A.TooMuch());
	for (int i = 0; i < 40; ++i) A.Second(40.f);
	CHECK(A.TooMuch());
	A.Begin(100, 1);
	CHECK(!A.TooMuch());
	for (int i = 0; i < 300; ++i)
	{
		A.Second(i % 10 ? 40.f : 0.f);
		CHECK(A.TooMuch() || i < 60);
	}
	A.Begin(100, 1);
	for (int i = 0; i < 300; ++i)
	{
		A.Second(i % 10 ? 40.f : 14.f);
		CHECK(!A.TooMuch());
	}
	return 0;
}
