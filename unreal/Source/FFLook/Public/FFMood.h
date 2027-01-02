#pragma once
// The light of one moment as plain numbers, and how one goes over into another. No engine in here: Tests/mood.cpp.
#include <algorithm>
#include <cmath>
#include <vector>

struct FFMood
{
	/// The names of these in Data/light.json are in FFSky.cpp, in this order. Colours are three numbers.
	struct FThree
	{
		float R = 1.f, G = 1.f, B = 1.f;
	};
	FThree Sun, Sky, Fog, Glow, Shadows, Lights;
	float Lux = 0.f, Light = 1.f, Air = 1.f, Exposure = 0.f, Contrast = 1.f, Colour = 1.f;

	static float Between(float A, float B, float T) { return A + (B - A) * T; }
	static FThree Between(const FThree& A, const FThree& B, float T) { return {Between(A.R, B.R, T), Between(A.G, B.G, T), Between(A.B, B.B, T)}; }
	static float Smooth(float Low, float High, float X)
	{
		const float T = std::clamp((X - Low) / (High - Low), 0.f, 1.f);
		return T * T * (3.f - 2.f * T);
	}

	static FThree Times(const FThree& A, const FThree& B) { return {A.R * B.R, A.G * B.G, A.B * B.B}; }

	/// The year on the light, `Turned` and `Snow` as in FfWeather: warm haze while the leaves turn, a pale cold sun,
	/// less colour and thicker air while snow lies. Spring and summer are the light as it is.
	static FFMood Season(FFMood Now, float Turned, float Snow)
	{
		const float Autumn = Turned * (1.f - Snow);
		Now.Sun = Times(Now.Sun, Between(FThree{}, {1.03f, 0.98f, 0.92f}, Autumn));
		Now.Air *= 1.f + 0.2f * Autumn + 0.3f * Snow;
		Now.Sun = Times(Now.Sun, Between(FThree{}, {0.93f, 0.98f, 1.09f}, Snow));
		Now.Sky = Times(Now.Sky, Between(FThree{}, {0.94f, 0.99f, 1.08f}, Snow));
		Now.Lux *= 1.f - 0.15f * Snow;
		Now.Colour *= 1.f - 0.14f * Snow;
		return Now;
	}

	static FFMood Between(const FFMood& A, const FFMood& B, float T)
	{
		return {Between(A.Sun, B.Sun, T), Between(A.Sky, B.Sky, T), Between(A.Fog, B.Fog, T), Between(A.Glow, B.Glow, T),
			Between(A.Shadows, B.Shadows, T), Between(A.Lights, B.Lights, T), Between(A.Lux, B.Lux, T), Between(A.Light, B.Light, T),
			Between(A.Air, B.Air, T), Between(A.Exposure, B.Exposure, T), Between(A.Contrast, B.Contrast, T), Between(A.Colour, B.Colour, T)};
	}
};

/// What the light needs to know of who looks: `Body` is FfMe.body, 1 as tall as people are, 1/12 for a small builder.
struct FFEye
{
	/// A roof is looked for in squares this wide, in millimetres of the land: a metre of the own body, as fine as ff_cover goes.
	static int Cell(float Body) { return std::max(100, int(std::lround(1000.f * Body))); }
	/// A roof begins so many centimetres above the eye.
	static float Headroom(float Body) { return 30.f * Body; }
	/// Lumen leaves out what is small in the landscape, and with it every wall a small builder stands behind. Four is the most it takes.
	static float Detail(float Body) { return std::clamp(1.f / std::max(Body, 0.01f), 1.f, 4.f); }
};

struct FFDay
{
	struct FHour
	{
		float Hour;
		FFMood Mood;
	};
	/// In the order of the clock.
	std::vector<FHour> Hours;
	FFMood Overcast;

	bool Good() const
	{
		for (size_t i = 0; i < Hours.size(); ++i)
		{
			if (Hours[i].Hour < 0.f || Hours[i].Hour >= 24.f || (i > 0 && Hours[i].Hour <= Hours[i - 1].Hour))
			{
				return false;
			}
		}
		return Hours.size() > 1;
	}

	/// How much of the light is that of a closed sky: scattered clouds change nothing, rain all of it.
	static float Closed(float Cloud, float Rain) { return std::max(0.8f * FFMood::Smooth(0.5f, 1.f, Cloud), FFMood::Smooth(0.f, 0.6f, Rain)); }

	/// All shares are 0 to 1. At night clouds and rain only take light away.
	FFMood At(float Hour, float Night, float Cloud, float Rain, float Mist) const
	{
		size_t Next = 0;
		while (Next < Hours.size() && Hours[Next].Hour <= Hour)
		{
			++Next;
		}
		const FHour& A = Hours[(Next + Hours.size() - 1) % Hours.size()];
		const FHour& B = Hours[Next % Hours.size()];
		const float Wide = std::fmod(B.Hour - A.Hour + 24.f, 24.f), Gone = std::fmod(Hour - A.Hour + 24.f, 24.f);
		FFMood Now = FFMood::Between(A.Mood, B.Mood, FFMood::Smooth(0.f, 1.f, Gone / Wide));
		const float Shut = Closed(Cloud, Rain), Lux = Now.Lux;
		Now = FFMood::Between(Now, Overcast, Shut * (1.f - Night));
		// Never more light under clouds than without them.
		Now.Lux = std::min(Now.Lux, Lux) * (1.f - 0.35f * Shut * Night);
		Now.Air *= 1.f + 5.f * Mist + 0.8f * Rain;
		return Now;
	}
};
