#include "Containers/Ticker.h"
#include "CoreMinimal.h"
#include "HAL/PlatformMemory.h"
#include "HAL/PlatformTime.h"
#include "Misc/CommandLine.h"
#include "Misc/CoreDelegates.h"
#include "Misc/DelayedAutoRegister.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "RHI.h"
#include "RenderTimer.h"

/// -FFFrames=FILE writes down how long every single picture of a run took, for `make.py route`. Nothing goes to the disk
/// before the end, as that would cost time in the pictures it measures.
namespace
{
struct FPicture
{
	double Now;
	float Whole, Game, Render, Sending, Chip;
	int32 Calls;
	float Memory;
};

/// A quarter of an hour at 250 pictures a second.
constexpr int32 Most = 225000;
/// Asking the system for the memory is not free.
constexpr int32 MemoryEvery = 30;

FString File;
FDateTime Began;
double Start = 0.0;
double Last = 0.0;
float Memory = 0.f;
TArray<FPicture> Pictures;

bool Note(float)
{
	const double Now = FPlatformTime::Seconds();
	if (Pictures.Num() < Most)
	{
		if (Pictures.Num() % MemoryEvery == 0)
		{
			Memory = float(double(FPlatformMemory::GetStats().UsedPhysical) / 1048576.0);
		}
		Pictures.Add({Now - Start, float((Now - Last) * 1000.0), float(FPlatformTime::ToMilliseconds(GGameThreadTime)),
			float(FPlatformTime::ToMilliseconds(GRenderThreadTime)), float(FPlatformTime::ToMilliseconds(GRHIThreadTime)),
			float(FPlatformTime::ToMilliseconds(RHIGetGPUFrameCycles())), int32(GNumDrawCallsRHI[0]), Memory});
	}
	Last = Now;
	return true;
}

void Write()
{
	TArray<FString> Lines;
	Lines.Reserve(Pictures.Num() + 3);
	// The log has the same clock, so what it says the player does can be found again here.
	Lines.Add(FString::Printf(TEXT("# utc %s"), *Began.ToString(TEXT("%Y-%m-%d %H:%M:%S.%s"))));
	Lines.Add(FString::Printf(TEXT("# card %s"), *GRHIAdapterName));
	Lines.Add(TEXT("at,frame_ms,game_ms,render_ms,rhi_ms,gpu_ms,calls,memory_mb"));
	for (const FPicture& P : Pictures)
	{
		Lines.Add(FString::Printf(TEXT("%.4f,%.3f,%.3f,%.3f,%.3f,%.3f,%d,%.0f"), P.Now, P.Whole, P.Game, P.Render, P.Sending, P.Chip, P.Calls, P.Memory));
	}
	FFileHelper::SaveStringArrayToFile(Lines, *File, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
}

FDelayedAutoRegisterHelper Noting(EDelayedRegisterRunPhase::EndOfEngineInit, []
{
	if (!FParse::Value(FCommandLine::Get(), TEXT("FFFrames="), File))
	{
		return;
	}
	Pictures.Reserve(Most);
	Began = FDateTime::UtcNow();
	Start = Last = FPlatformTime::Seconds();
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateStatic(&Note));
	FCoreDelegates::OnEnginePreExit.AddStatic(&Write);
});
}
