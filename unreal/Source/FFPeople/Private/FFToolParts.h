// What tools are put together from, for the hands: which models, and what they are of. Without Unreal, so that
// Make/test_people.py can hold it against the content. The models are made by assets/source/models/fine/tool_hands.py.
#pragma once
#include <cstdint>
#include <cstring>

namespace FFToolParts
{
	/// Colour, how rough, how much of a metal, and how it is grown or forged: what the material "tool" draws.
	struct Stuff { float Colour[3]; float Rough, Shine; int Grain; };
	enum : int { Plain, Waves, Crystals, Tempered, Wood, Thread, Smooth };

	/// In the order in which the content lists the parts of tools: the numbers of FfTool, less one.
	constexpr const char* MetalNames[] = {"metal_iron", "metal_copper", "metal_bronze", "metal_steel", "metal_brass", "metal_silver", "metal_gold", "metal_crucible", "metal_damask", "metal_sky", "metal_lead"};
	constexpr Stuff Metals[] = {
		{{0.17f, 0.165f, 0.165f}, 0.52f, 1.f, Plain},   {{0.78f, 0.33f, 0.19f}, 0.36f, 1.f, Plain}, {{0.55f, 0.30f, 0.12f}, 0.40f, 1.f, Plain},
		{{0.44f, 0.45f, 0.47f}, 0.34f, 1.f, Plain},     {{0.72f, 0.52f, 0.20f}, 0.30f, 1.f, Plain}, {{0.86f, 0.85f, 0.82f}, 0.20f, 1.f, Plain},
		{{0.98f, 0.66f, 0.20f}, 0.20f, 1.f, Plain},     {{0.40f, 0.41f, 0.44f}, 0.20f, 1.f, Tempered}, {{0.27f, 0.28f, 0.31f}, 0.32f, 1.f, Waves},
		{{0.10f, 0.13f, 0.18f}, 0.20f, 1.f, Crystals},  {{0.13f, 0.14f, 0.17f}, 0.66f, 1.f, Plain}};
	constexpr const char* HaftNames[] = {"oak", "birch", "pine", "iron", "steel", "carved", "brass"};
	constexpr Stuff Hafts[] = {
		{{0.24f, 0.125f, 0.052f}, 0.56f, 0.f, Wood}, {{0.52f, 0.38f, 0.22f}, 0.52f, 0.f, Wood}, {{0.44f, 0.25f, 0.095f}, 0.60f, 0.f, Wood},
		{{0.17f, 0.165f, 0.165f}, 0.52f, 1.f, Plain}, {{0.44f, 0.45f, 0.47f}, 0.34f, 1.f, Smooth}, {{0.10f, 0.045f, 0.020f}, 0.40f, 0.f, Wood}, {{0.72f, 0.52f, 0.20f}, 0.30f, 1.f, Smooth}};
	constexpr const char* WrapNames[] = {"", "rope", "leather", "linen", "wool", "silk", "silver", "sky"};
	constexpr Stuff Wraps[] = {
		{}, {{0.34f, 0.24f, 0.12f}, 0.92f, 0.f, Thread}, {{0.13f, 0.058f, 0.026f}, 0.52f, 0.f, Smooth}, {{0.46f, 0.40f, 0.30f}, 0.90f, 0.f, Thread},
		{{0.40f, 0.35f, 0.28f}, 0.96f, 0.f, Thread}, {{0.50f, 0.36f, 0.16f}, 0.34f, 0.f, Thread}, {{0.86f, 0.85f, 0.82f}, 0.22f, 1.f, Smooth}, {{0.42f, 0.55f, 0.70f}, 0.18f, 1.f, Smooth}};

	/// What the goods look like in the hand: the shape of haft and the heads that fit it, as the content numbers them.
	struct Kind { const char* Item; const char* Shape; const char* Heads[4]; };
	constexpr Kind Kinds[] = {
		{"felling_hatchet", "axe", {"felling", "splitting", "hewing", "notching"}},
		{"miners_pick", "pick", {"mining", "breaking", "gad", "feather"}},
		{"digging_spade", "spade", {"digging_head", "slane", "riddle", nullptr}},
		{"field_sickle", "sickle", {"reaping_head", "scythe", "herding", "gleaning"}},
		{"tuned_rod", "rod", {"forked", "needle", "pendulum", "bell"}}};

	/// One tool, each part by its place in the lists above. The head can be of wood: then the metal is a haft.
	struct Tool
	{
		const char* Head = nullptr;
		const char* Shape = nullptr;
		Stuff Metal{};
		/// Which metal: another number for each that there is.
		uint32_t Of = 0;
		uint32_t Haft = 0, Wrap = 0;
	};

	/// Rods that come from the workbench as one thing.
	struct Ready { const char* Item; const char* Head; const Stuff& Of; uint32_t Haft; };
	constexpr Ready Rods[] = {{"hazel_rod", "forked", Hafts[1], 1}, {"copper_rod", "needle", Metals[1], 0}, {"silver_rod", "pendulum", Metals[5], 0}, {"star_rod", "bell", Metals[9], 5}};

	template <class T, uint32_t N> constexpr uint32_t Many(const T (&)[N]) { return N; }

	/// The tool that these goods are in somebody's hand: `Head` and so on as in FfTool, where 0 is a plain one from the bag.
	/// False: goods that are not put together from such parts.
	inline bool Find(const char* Item, uint32_t Head, uint32_t Metal, uint32_t Haft, uint32_t Wrap, Tool& Out)
	{
		for (uint32_t I = 0; I < Many(Rods); ++I)
		{
			if (!std::strcmp(Rods[I].Item, Item))
			{
				Out = {Rods[I].Head, "rod", Rods[I].Of, Many(Metals) + I, Rods[I].Haft, 0};
				return true;
			}
		}
		for (const Kind& Is : Kinds)
		{
			if (std::strcmp(Is.Item, Item)) { continue; }
			const uint32_t At = Head ? Head - 1 : 0, Of = Metal ? Metal - 1 : 0;
			Out = {At < 4 ? Is.Heads[At] : nullptr, Is.Shape, Of < Many(Metals) ? Metals[Of] : Metals[0], Of, Haft ? Haft - 1 : 0, Wrap ? Wrap - 1 : 0};
			if (Out.Head && !std::strcmp(Out.Head, "scythe")) { Out.Shape = "scythe"; }
			return Out.Head && Out.Haft < Many(Hafts) && Out.Wrap < Many(Wraps);
		}
		return false;
	}
}
