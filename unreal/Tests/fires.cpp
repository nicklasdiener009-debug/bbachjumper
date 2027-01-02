// Lights stay at their fires, and only a fixed number of them throws shadows.
#include "FFFires.h"

#include <cstdio>

using namespace FFFires;

#define CHECK(What) if (!(What)) return std::printf("line %d: %s\n", __LINE__, #What), 1

/// A row of fires, 3 m from each other, seen from a place beside it.
static std::vector<Lights::Fire> Row(int Count, float Eye)
{
	std::vector<Lights::Fire> Out;
	for (int i = 0; i < Count; ++i) Out.push_back({uint64_t(i) + 100, std::abs(float(i) * 300.f - Eye) + 50.f});
	std::sort(Out.begin(), Out.end(), [](const auto& A, const auto& B) { return A.Far < B.Far; });
	return Out;
}

int main()
{
	constexpr size_t Most = 16, Shadows = 6;
	constexpr float Within = 6000.f;
	Lights All;
	CHECK(All.Give({}, Most, Shadows, Within).empty());
	std::vector<uint64_t> Before;
	std::vector<Lit> Last;
	int Moved = 0;
	for (int Step = 0; Step <= 900; ++Step)
	{
		const auto Fires = Row(40, float(Step) * 10.f);
		const std::vector<Lit>& Now = All.Give(Fires, Most, Shadows, Within);
		CHECK(Now.size() == Most);
		size_t Sharp = 0;
		std::vector<uint64_t> Ids;
		for (size_t i = 0; i < Now.size(); ++i)
		{
			CHECK(Now[i].Fire >= 0 && Now[i].Fire < int(Most));
			const uint64_t Id = Fires[size_t(Now[i].Fire)].Id;
			CHECK(std::find(Ids.begin(), Ids.end(), Id) == Ids.end());
			Ids.push_back(Id);
			Sharp += Now[i].bShadows;
			CHECK(Now[i].bShadows || Now[i].Within == Close);
			CHECK(Now[i].Within >= Close && Now[i].Within <= Reach);
			if (Before.empty()) continue;
			if (Before[i] != Id)
			{
				// Dark when it leaves and dark when it arrives.
				CHECK(Now[i].Strength < 0.05f && Last[i].Strength < 0.05f);
				++Moved;
			}
			else CHECK(std::abs(Now[i].Within - Last[i].Within) < 60.f && std::abs(Now[i].Strength - Last[i].Strength) < 0.05f);
		}
		CHECK(Sharp <= Shadows && Sharp > 0);
		Before = Ids;
		Last = Now;
	}
	// 90 m along the row: each light moves only when its fire is no longer among the nearest.
	CHECK(Moved > 0 && Moved <= 30);
	// Without shadows all stay close; a fire that goes out frees its light; two in one place are one.
	for (const Lit& One : All.Give(Row(8, 0), Most, 0, Within)) CHECK(!One.bShadows && One.Within == Close);
	int On = 0;
	for (const Lit& One : All.Give({{7, 10.f}, {7, 10.f}, {8, 20.f}}, Most, Shadows, Within)) On += One.Fire >= 0;
	CHECK(On == 2);
	for (const Lit& One : All.Give({}, Most, Shadows, Within)) CHECK(One.Fire < 0 && One.Strength == 0.f);
	CHECK(All.Give(Row(3, 0), 0, 0, Within).front().Fire < 0);
	return 0;
}
