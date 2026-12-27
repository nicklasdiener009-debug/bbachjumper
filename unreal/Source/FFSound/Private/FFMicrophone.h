#pragma once
#include "Async/Future.h"
#include "AudioCaptureCore.h"
#include "CoreMinimal.h"

/// The microphone that was chosen, or else the usual one of the computer. It is opened the first time somebody talks,
/// never before, and stops a moment after they are done, so that the computer's own sign for it goes out.
class FFFMicrophone
{
public:
	~FFFMicrophone();

	/// The names of the microphones that are there. Takes a moment: not on the thread of the game.
	static TArray<FString> Names();

	/// Once a picture. Opening and closing take a while and happen beside the game. `Device` is one of
	/// `Names`, or empty for the usual one.
	void Want(bool bTalking, const FString& Device);
	/// What came since the last time. Says how many channels and moments a second.
	void Take(TArray<float>& Samples, uint32& OutChannels, uint32& OutRate);
	/// It could not be opened. Tried again the next time somebody talks.
	bool IsMissing() const { return bMissing; }

private:
	struct FHeard
	{
		FCriticalSection Using;
		TArray<float> Samples;
		uint32 Channels = 0;
		uint32 Rate = 0;
	};

	/// Shared with the thread of the microphone, which may still be telling something when this is gone.
	TSharedRef<FHeard> Heard = MakeShared<FHeard>();
	Audio::FAudioCapture Capture;
	TFuture<bool> Working;
	bool bRunning = false;
	bool bMissing = false;
	bool bTalked = false;
	/// The device that was asked for when it was opened last.
	FString Opened;
	double Until = 0.0;
};
