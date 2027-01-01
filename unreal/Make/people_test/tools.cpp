// What FFToolParts.h knows of tools, as test_people.py reads it.
#include "FFToolParts.h"
#include <cstdio>
#include <cstring>

using namespace FFToolParts;

namespace
{
	template <uint32_t N> void List(const char* Name, const char* const (&Of)[N])
	{
		std::printf("\"%s\": [", Name);
		for (uint32_t I = 0; I < N; ++I) { std::printf("%s\"%s\"", I ? ", " : "", Of[I]); }
		std::printf("], ");
	}
	int Wrong(const char* What) { std::fprintf(stderr, "%s\n", What); return 1; }
}

int main()
{
	static_assert(Many(MetalNames) == Many(Metals) && Many(HaftNames) == Many(Hafts) && Many(WrapNames) == Many(Wraps));
	Tool Is;
	// A plain one from the bag has the first of everything, and one that is newer than this list is left alone.
	if (!Find("felling_hatchet", 0, 0, 0, 0, Is) || std::strcmp(Is.Head, "felling") || Is.Of || Is.Haft || Is.Wrap) { return Wrong("a plain hatchet"); }
	if (!Find("field_sickle", 2, 4, 5, 8, Is) || std::strcmp(Is.Shape, "scythe") || Is.Of != 3 || Is.Haft != 4 || Is.Wrap != 7) { return Wrong("a scythe"); }
	if (!Find("star_rod", 0, 0, 0, 0, Is) || Is.Of < Many(Metals)) { return Wrong("a rod from the bench"); }
	if (Find("digging_spade", 4, 1, 1, 1, Is) || Find("miners_pick", 1, 1, 9, 1, Is) || Find("plank", 0, 0, 0, 0, Is)) { return Wrong("what is not there"); }
	std::printf("{");
	List("metals", MetalNames);
	List("hafts", HaftNames);
	List("wraps", WrapNames);
	std::printf("\"items\": [");
	for (const Kind& One : Kinds) { std::printf("\"%s\", ", One.Item); }
	for (uint32_t I = 0; I < Many(Rods); ++I) { std::printf("%s\"%s\"", I ? ", " : "", Rods[I].Item); }
	std::printf("], \"heads\": [");
	for (const Kind& One : Kinds)
	{
		std::printf("%s[", &One == Kinds ? "" : ", ");
		for (int I = 0; I < 4 && One.Heads[I]; ++I) { std::printf("%s\"%s\"", I ? ", " : "", One.Heads[I]); }
		std::printf("]");
	}
	std::printf("]}\n");
	return 0;
}
