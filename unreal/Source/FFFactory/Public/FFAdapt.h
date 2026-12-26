#pragma once
// What a computer that is too slow leaves away: first the detail that is seen least, step by step, then pixels. No engine in here: Tests/adapt.cpp.
#include <algorithm>

struct FFAdapt
{
	/// Milliseconds on the graphics chip. Above Slow less is drawn, below Fast more detail and below Sharp more pixels, in
	/// between nothing changes. Below Easy the place is another one, where what failed before may well do.
	static constexpr float Slow = 15.8f, Fast = 12.5f, Sharp = 13.5f, Easy = 10.f;
	/// Per cent of the width of the screen. Every change makes the engine build its pictures anew, so they are few and large.
	static constexpr float Step = 5.f;
	/// Of what the level wants, at least so much stays; on a wider screen than Usual the same number of pixels, not the same share.
	static constexpr float Least = 0.7f, Usual = 1920.f;
	/// From this width on a screen is so fine (Retina, 4K) that a level may say how many pixels wide it draws for it.
	static constexpr float Fine = 2400.f;
	/// Seconds without a change before more is tried; after each try that failed twice as long, from Patience up to Longest.
	static constexpr int Calm = 6, Patience = 60, Longest = 960;
	/// Even seconds at the start in which the world is still loading, and how many slow ones in a row count: one alone is a hitch.
	static constexpr int Loading = 10, Sure = 2;
	/// Slow seconds in a row with nothing left to leave away, after which the whole level is too much for this computer.
	static constexpr int Hopeless = 20;

	float Wanted = 100.f, Now = 100.f;
	/// Of the screen or window, in pixels.
	float Width = Usual;
	/// How many of the level's steps of lighter detail are taken.
	int Eased = 0;

	/// OnFine: how many pixels wide the picture is drawn for a fine screen before it is scaled up; 0: Percent there too.
	/// bFixed: the player chose the number of pixels, so only detail may go.
	void Begin(float Percent, int Steps = 0, float OnFine = 0.f, bool bFixed = false)
	{
		bKept = bFixed;
		Whole = Percent;
		Drawn = OnFine;
		Wanted = Now = Share();
		Eased = 0;
		Most = Steps;
		Quiet = SlowFor = Lost = 0;
		Wait = Calm;
		Failed = Patience;
		Start = Loading;
		bRaised = false;
	}

	/// The window has this many pixels in its width. True if Now has changed.
	bool Fit(float Pixels)
	{
		Width = Pixels;
		if (Share() == Wanted)
		{
			return false;
		}
		Wanted = Now = Share();
		Quiet = SlowFor = 0;
		bRaised = false;
		return true;
	}

	/// Once a second with the middle time of that second, or 0 if it tells nothing. True if Now or Eased has changed.
	bool Second(float Chip)
	{
		++Quiet;
		if (Chip <= 0.f)
		{
			SlowFor = 0;
			return false;
		}
		if (Start > 0)
		{
			--Start;
			return false;
		}
		const float Low = bKept ? Wanted : std::min(Wanted, Whole * Least * std::min(1.f, Usual / std::max(Width, 1.f)));
		SlowFor = Chip > Slow ? SlowFor + 1 : 0;
		Lost = Chip > Slow && Eased == Most && Now <= Low ? Lost + 1 : 0;
		if (SlowFor >= Sure && (Eased < Most || Now > Low))
		{
			// What was just tried was too much: don't swing to and fro.
			if (bRaised && Quiet <= Calm)
			{
				Wait = Failed;
				Failed = std::min(Longest, Failed * 2);
			}
			else
			{
				Wait = Calm;
			}
			if (Eased < Most)
			{
				++Eased;
			}
			else
			{
				Now = std::max(Low, Now - (Chip > Slow * 1.25f ? 2 : 1) * Step);
			}
			bRaised = false;
			Quiet = SlowFor = 0;
			return true;
		}
		if (Chip < Easy)
		{
			Wait = Calm;
			Failed = Patience;
		}
		const bool bPixels = Now < Wanted;
		if (Quiet >= Wait && (bPixels ? Chip < Sharp : Eased > 0 && Chip < Fast))
		{
			if (bPixels)
			{
				Now = std::min(Wanted, Now + Step);
			}
			else
			{
				--Eased;
			}
			bRaised = true;
			Quiet = 0;
			return true;
		}
		return false;
	}

	/// Everything was left away and it was still too slow for long.
	bool TooMuch() const { return Lost >= Hopeless; }

private:
	float Share() const { return Drawn > 0.f && Width >= Fine ? std::min(Whole, 100.f * Drawn / Width) : Whole; }

	float Whole = 100.f, Drawn = 0.f;
	int Most = 0, Quiet = 0, Wait = Calm, Failed = Patience, Start = 0, SlowFor = 0, Lost = 0;
	bool bRaised = false, bKept = false;
};
